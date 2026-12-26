# Deliveries

Creating, reading, updating, closing, rescoring, and deleting deliveries, which `specs/kernel/deliveries` requires. A delivery makes one test version, with the item versions it pins, available to candidates.

```mermaid
stateDiagram-v2
  [*] --> open: POST /v1/deliveries
  open --> open: PATCH, a new title, review policy, end, or keys, or, before the first start, schedule
  open --> closed: POST /v1/deliveries/{delivery}/close, or its end
  closed --> closed: PATCH, a new title or review policy, or, before the first start, schedule
```

## Creating a delivery

A delivery is created from a test version. A request may give it a `title`, of 1 to 255 characters, and a `review_policy`; without them it takes the title of its test version and the review policy `none`:

```sh
resit=$(api "$PROVATIA_URL/v1/deliveries" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$test_id\", \"test_version\": 1, \"title\": \"Planets, resit\", \"review_policy\": \"responses\"}")
resit_id=$(jq --raw-output '.id' <<<"$resit")
jq --exit-status '.state == "open" and .review_policy == "responses"' <<<"$resit" >/dev/null
```

The answer is `201 Created`, with `Location: /v1/deliveries/<delivery>` and the delivery:

```json
{ "id": "dlv_01m92q79rwft48nwwxbdjt2j29", "title": "Planets, resit", "test": "tst_01m92px12yf8qvgv88322cfnjs", "test_version": 1, "state": "open", "review_policy": "responses", "end_waits_for_answers": false, "answers_final_when_chosen": false, "time_warning_minutes": 5, "replacements": [], "accepted_rescorings": [], "created_at": "2026-12-05T09:05:37.052418Z", "cat_engines": [] }
```

A review policy names what a candidate may see of a completed attempt, besides the test feedback shown at its end:

| Review policy | Lets the candidate see |
|---|---|
| `none` | Nothing more |
| `responses` | The items and the candidate's responses |
| `responses_and_solutions` | The items, the candidate's responses, the correct responses, the outcomes, and the item feedback |

A completed attempt may hold a review policy of its own in the place of its delivery's ([Attempts](attempts.md#the-review-policy-of-one-attempt)).

A request may also state what the candidate's question screen does:

| Member | Holds |
|---|---|
| `end_waits_for_answers` | Whether a candidate's end of the test, or of a test part, waits until every question they can still answer is answered ([Ending the attempt](candidate.md#ending-the-attempt)); `false` unless the request states otherwise |
| `answers_final_when_chosen` | Whether the first option a candidate chooses in a question of one choice is their final answer ([Saving responses](candidate.md#saving-responses)); `false` unless the request states otherwise |
| `time_warning_minutes` | The minutes before the end of a time limit at which its candidates are warned, which every answer to a candidate carries ([The attempt in every response](candidate.md#the-attempt-in-every-response)): a whole number from 1 to 60, 5 unless the request states another; one out of range is refused with `invalid_request`, naming `/time_warning_minutes` |
| `break_seconds` | The seconds the [breaks](candidate.md#taking-a-break) of one attempt may take together, a whole number from 0, which allows none, to 86,400, a day; absent without a limit. One out of range is refused with `invalid_request`, naming `/break_seconds` |
| `part_schedule` | When each test part opens and closes, as [The schedule of test parts](#the-schedule-of-test-parts) describes: an array of one entry for each test part of the test, 100 at most, in its order, each with the part's QTI identifier in `test_part` and RFC 3339 times in `opens_at` and `closes_at`. Absent without a schedule |

A delivery whose attempts are taken in [Safe Exam Browser](https://safeexambrowser.org/developer/seb-config-key.html) states `safe_exam_browser`, an object of the keys its candidates' requests carry the hashes of, which a request with `deliveries:read` reads and no candidate session token does:

| Member | Holds |
|---|---|
| `config_key` | The Config Key of the configuration the browser is opened with: 64 hexadecimal digits, returned in lower case |
| `browser_exam_keys` | The Browser Exam Keys of the versions of the browser its candidates run: from 1 to 20, each 64 hexadecimal digits |

A key that is not 64 hexadecimal digits, or no or more than 20 Browser Exam Keys, is refused with `invalid_request`, naming `/safe_exam_browser/config_key` or `/safe_exam_browser/browser_exam_keys`. While an attempt of the delivery is open, each request made with its candidate session token carries the hashes of the keys ([Safe Exam Browser](candidate.md#safe-exam-browser)).

Creation accepts an idempotency key, and is refused when:

| Condition | Code | Names |
|---|---|---|
| The tenant has no such test | `invalid_request` | `/test` |
| The test has no such version | `invalid_request` | `/test_version` |
| The test version, or a section or item version it pins, holds an element whose behaviour a vendor defines, one of its [`vendor_extensions`](content.md#descriptions) | `content_not_deliverable` | Each use in `errors`: the path of its document within the root in `file`, its place in `line` and `column`, and in `detail` the QTI identifier of the test, section, or item and the element |
| The test version holds a `pattern-mask`, or a `pattern` of `qti-pattern-match`, beyond the bounds the QTI runtime compiles: longer than 1,024 characters, of more than 1,000 characters and classes once its repetitions are unrolled, or needing an automaton of more than 1 MiB, or 4 MiB for the patterns of one item together, of which each takes at least 40 bytes for each of its characters | `content_not_deliverable` | The test, the item reference, and the pattern, in `detail` |
| The test presents no item: its sections reference none | `content_not_deliverable` | The test, in `detail` |

A delivery delivers the test version it was created with, and the item versions that version pins, whatever versions are added later.

## Adaptive sections

A test whose sections a CAT engine selects is delivered with the credentials of each engine its adaptive sections reference, in `cat_engine_credentials`, at most 16, one for each engine:

| Member | Holds |
|---|---|
| `engine` | The engine reference: the `href` of the `qti-adaptive-engine-ref` that names the engine, as the [description](content.md) of the test version lists it in `adaptive_sections`, of at most 2,048 bytes in UTF-8 |
| `client_id`, `client_secret` | The OAuth 2.0 client the engine registered the kernel as, and its secret |
| `token_endpoint` | The `http` or `https` URL of the token endpoint that grants the client access tokens, of at most 2,048 bytes in UTF-8, without a user name or password, which a log could show |

Before the delivery is created, the kernel asks for an access token with the credentials given, whatever tokens it holds from earlier deliveries, and creates each adaptive section on its engine, sending the files the section's selection names, and reads back the item pool the engine reports for it, which must hold each item the section references and no other. It refuses the delivery when one is not created or its pool differs, and then ends each section it created with the engine's End Section. A delivery names the engines of its sections in `cat_engines`, and no request returns their credentials, which the [kernel guide](../kernel.md#cat-engines) says how the kernel stores. Creation is also refused when:

| Condition | Code | Names |
|---|---|---|
| `cat_engine_credentials` lacks an engine an adaptive section references, or names one none references, as any engine of a test without adaptive sections is | `invalid_request` | `/cat_engine_credentials`, with the engine in `detail`, or the entry's `engine` |
| The kernel holds no key to seal credentials with | `content_not_deliverable` | Nothing more |
| An engine or token endpoint does not use `https`, or is at an internal address, which the kernel's operator may allow | `cat_engine_refused` | The engine and the section, in `detail` |
| An engine or its token endpoint cannot be reached, or does not create or report its section | `cat_engine_failed`, with the status `502` | The engine and the section, in `detail`; the request may be repeated |
| The files of the adaptive sections find no room beside those the instance is sending for other deliveries, within 10 seconds | `temporarily_unavailable`, with the status `503` | Nothing; the request may be repeated after the seconds `Retry-After` gives |
| The item pool an engine reports for a section differs from the items the section references | `item_pool_mismatch` | Each item one holds and the other lacks, in `errors` |

The repository's adaptive package, `content/adaptive/`, holds one adaptive section whose items the [test CAT engine](../../tools/provatia-test-cat-engine/README.md) selects, holding each stage until a request to the engine's `operations/<operation>/release` endpoint, which is not part of CAT 1.0, lets it go. The section names the engine at its default address, `http://127.0.0.1:7310/`; an engine elsewhere, at the base URL `PROVATIA_TEST_CAT_ENGINE_URL` names, takes its place in a copy of the package. With that engine running, and a kernel that holds a credential key and may call it over `http` on a local address ([Configuration](../installing.md#configuration)), the package is delivered with the engine's credentials:

```sh
engine=$PROVATIA_TEST_CAT_ENGINE_URL
rm -rf /tmp/provatia-adaptive /tmp/provatia-adaptive.zip && cp -R content/adaptive /tmp/provatia-adaptive
sed "s|http://127.0.0.1:7310/|$engine|" content/adaptive/test.xml >/tmp/provatia-adaptive/test.xml
(cd /tmp/provatia-adaptive && zip -q -r /tmp/provatia-adaptive.zip .)
adaptive_test_id=$(api "$PROVATIA_URL/v1/packages" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-adaptive.zip | jq --raw-output '.tests[0].id')
adaptive=$(api "$PROVATIA_URL/v1/deliveries" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$adaptive_test_id\", \"test_version\": 1, \"cat_engine_credentials\": [{\"engine\": \"$engine\", \"client_id\": \"test-cat-client\", \"client_secret\": \"s3cr3t+key/9\", \"token_endpoint\": \"${engine}token\"}]}")
adaptive_id=$(jq --raw-output '.id' <<<"$adaptive")
jq --exit-status --arg engine "$engine" '.cat_engines == [$engine]' <<<"$adaptive" >/dev/null
```

An attempt that enters an adaptive section awaits the section's first stage, and each time a stage is exhausted the next: the kernel asks the engine for it in the background, and the candidate's state reports `awaiting_stage` as `true`, with no `position`, until the stage arrives and changes the attempt's version ([Candidate endpoints](candidate.md#following-the-attempt)). The candidate's waiting request returns then:

```sh
adaptive_started=$(api "$PROVATIA_URL/v1/deliveries/$adaptive_id/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-adaptive"}')
adaptive_attempt=$(jq --raw-output '.attempt.id' <<<"$adaptive_started")
adaptive_token=$(jq --raw-output '.candidate_session_token.token' <<<"$adaptive_started")
api "$PROVATIA_URL/v1/attempts/$adaptive_attempt/state" --header "Authorization: Bearer $adaptive_token" \
  | jq --exit-status '.awaiting_stage and (has("position") | not)' >/dev/null
api --request POST "${engine}operations/createSession/release"
api "$PROVATIA_URL/v1/attempts/$adaptive_attempt/state?seen=0&wait=55" --header "Authorization: Bearer $adaptive_token" \
  | jq --exit-status '(.awaiting_stage | not) and .position == "A1"' >/dev/null
```

While an engine fails, or answers with a stage the section cannot take, the attempt waits, and its time stands still but for that of a scheduled test part:

| When | The kernel | Recorded on the [trail](attempts.md#activity-trail) as |
|---|---|---|
| A call fails | Asks again after 1 second, then after twice the previous wait, up to 30 seconds | `cat_engine_failure` |
| The engine answers again | Presents the stage | `adaptive_stage_received` |
| It has failed for 10 minutes | Ends the section with the items presented, and goes on with the test or completes the attempt | In the [result](results.md), as `sections_cut_short` |

A delivery is not created while an engine of its sections fails; the request may be repeated.

When an engine's owner replaces the secret, or the kernel's operator has [lost the key](../operating.md#losing-a-key) that seals it, a [change](#updating-a-delivery) of the delivery, open or closed, gives the credentials of all its engines anew. The kernel stores them once each token endpoint has granted an access token, and refuses them otherwise as at the creation. What failed with the earlier ones is then sent again at once, so that an attempt that waits goes on:

```sh
change "$PROVATIA_URL/v1/deliveries/$adaptive_id" \
  --data "{\"cat_engine_credentials\": [{\"engine\": \"$engine\", \"client_id\": \"test-cat-client\", \"client_secret\": \"s3cr3t+key/9\", \"token_endpoint\": \"${engine}token\"}]}" \
  | jq --exit-status --arg engine "$engine" '.cat_engines == [$engine]' >/dev/null
```

When an attempt leaves an adaptive section, or is completed or erased inside one, the kernel ends its engine session on the engine, and it ends each section on its engine once the delivery is closed and has no open attempt left, or is deleted, retrying each for 10 minutes; neither changes an attempt, a result, or the delivery.

```sh
api --request POST "$PROVATIA_URL/v1/attempts/$adaptive_attempt/termination" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "completed"' >/dev/null
api --request POST "$PROVATIA_URL/v1/deliveries/$adaptive_id/close" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "closed"' >/dev/null
```

## Retrieving and listing

`GET /v1/deliveries/<delivery>` returns a delivery, and `GET /v1/deliveries` lists the tenant's deliveries, oldest first, a page at a time. Three parameters limit the list:

| Parameter | Lists only the deliveries |
|---|---|
| `state` | In this state, `open` or `closed` |
| `test` | Of a version of this test |
| `title` | Whose title contains the text, compared without regard to case or to how an accent is encoded |

`order=newest_first` has the delivery created last lead, in the place of the first.

The open deliveries of the planets test are the one the [walk-through](README.md#deliver-the-test) created and the resit:

```sh
api "$PROVATIA_URL/v1/deliveries?state=open&test=$test_id" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq '[.data[] | {title, state, review_policy}]'
```

```json
[ { "title": "Planets", "state": "open", "review_policy": "none" }, { "title": "Planets, resit", "state": "open", "review_policy": "responses" } ]
```

A list with a state or an order other than these, or a `test` that is not a test's identifier, is refused with `invalid_request`, which names each parameter.

## Updating a delivery

`PATCH /v1/deliveries/<delivery>` changes the title, the review policy, the end, the [schedule of test parts](#the-schedule-of-test-parts), the keys of Safe Exam Browser, the [credentials of the CAT engines](#adaptive-sections), or several of them, and answers `200 OK` with the delivery. Its body is a JSON merge patch, as [API conventions](conventions.md#representation) gives, so a member the body omits keeps its value, made on the delivery as it was read ([Changes](conventions.md#changes)):

```sh
change "$PROVATIA_URL/v1/deliveries/$resit_id" \
  --data '{"review_policy": "responses_and_solutions"}' | jq '{title, review_policy}'
```

```json
{ "title": "Planets, resit", "review_policy": "responses_and_solutions" }
```

The body may also give the delivery an end, `ends_at`, an RFC 3339 time in the future, as a request that creates a delivery may, or remove it with `null` ([The end of a delivery](#the-end-of-a-delivery)):

```sh
ends_at=$(jq --null-input --raw-output 'now + 3600 | floor | todate')
change "$PROVATIA_URL/v1/deliveries/$resit_id" \
  --data "{\"ends_at\": \"$ends_at\"}" | jq --exit-status --arg ends_at "$ends_at" '.ends_at == $ends_at' >/dev/null
```

`safe_exam_browser` changes the keys of an open delivery, one or both, as when the candidates run a new version of the browser, for which `{"safe_exam_browser": {"browser_exam_keys": ["…"]}}` lists the keys from then on; the keys of a closed delivery, as its end, do not change, which `delivery_closed` refuses. Nothing else of a delivery changes: a body naming any other member, such as `test_version`, is refused with `invalid_request`, which names it. Each change is recorded by a `delivery.updated` [event](events.md), credentials given anew included, which the event leaves out; a request that changes nothing records none.

## Closing a delivery

`POST /v1/deliveries/<delivery>/close` closes the delivery and answers `200 OK` with it, its `state` `closed`:

```sh
api --request POST "$PROVATIA_URL/v1/deliveries/$resit_id/close" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "closed"' >/dev/null
```

A closed delivery starts no new attempt: a start for a candidate without an open attempt is refused with `409 Conflict` and `delivery_closed`, while a candidate's open attempt is returned as in an open delivery and runs to completion or to the delivery's end.

```sh
refused 409 delivery_closed "$PROVATIA_URL/v1/deliveries/$resit_id/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-7f3a"}'
```

Closing a closed delivery changes nothing and answers with the delivery as it is. The request accepts an idempotency key, and the closing is recorded by one `delivery.closed` [event](events.md).

## The schedule of test parts

A delivery with `part_schedule` runs each test part between its times, by the kernel's clock:

| When | The attempt |
|---|---|
| It starts before a part opens, or ends the part before it, ahead of the next one's opening | Awaits the opening, with no position and its time standing still: the candidate's state names the part in `awaiting_test_part` ([The attempt in every response](candidate.md#the-attempt-in-every-response)), a request for the item is refused with `awaiting_opening`, and the opening changes the version with `position_change` `test_part_opened` |
| The part's close comes | The kernel ends the part, connected or not, keeping the responses recorded, and the attempt goes on to the next part, awaits its opening, or is completed after the last |
| It was suspended in the part, or stood still there in an [outage](../kernel.md#outages), or time was granted to the part or the test while it was in it, or its additional time names the part | The part closes for it later by that time: the additional time is the seconds the start names for the part ([Accommodations](accommodations.md)), or else the PNP document's, applied to the part's scheduled time |
| It stayed in a part past its close | The next part closes for it later by as long as it stayed after that part opened |
| It starts after a part opened | It begins in that part, with the time left until its close; a part that closed before the start is never entered, and its items are closed without a response, which `test_parts_closed_before_start` names |
| It starts after the last part closed | The start is refused with `delivery_closed`, and no attempt is recorded |

A schedule that leaves out a test part of the test or names one it does not hold, or out of the test's order, is refused with `invalid_request`, naming `/part_schedule` or the entry's `test_part`; a `closes_at` that is not after its `opens_at`, or an `opens_at` before the `closes_at` of the part before, naming that member. A `PATCH` changes the schedule under the same checks until an attempt of the delivery starts, and is refused after with `409 Conflict` and `attempt_started`. Nothing in the schedule moves the delivery's `ends_at`.

## The end of a delivery

A delivery with `ends_at` ends at that time, by the kernel's clock: the kernel closes it, unless a client closed it earlier, which a `delivery.closed` event with the kernel as its actor records, and completes every attempt of it then open, a suspended one included, with the responses recorded before the end, whether or not its candidate is connected. Each such attempt's position changes with `position_change` `delivery_ended`, and `attempt.completed` names the kernel. A request that arrives after the end finds it applied: a save is refused with `attempt_not_in_progress`, a start with `delivery_closed`, and the delivery reads as closed.

An `ends_at` that is not in the future is refused with `invalid_request`, which names it, when a delivery is created and when it is changed. The end of a closed delivery does not change, and neither does an end that has passed, which closed its delivery: either change is refused with `409 Conflict` and `delivery_closed`. An end moved later lets the attempts run on, and one removed with `null` leaves the delivery open.

The kernel moves an end by itself after an [outage](../kernel.md#outages) alone: one that falls within the outage, or less than 1 hour after it, comes later by as long as the outage lasted, where an attempt of the delivery is open, and `delivery.updated` with the kernel as its actor gives it. A later end stays, for the client to move.

## Rescoring a delivery

`POST /v1/deliveries/<delivery>/rescoring` scores the completed attempts of a delivery again:

| With | Takes | As when |
|---|---|---|
| `{ "item": "<item>", "version": 2 }` | A version of an item in the place of the one the delivery's test pins | An answer key was wrong |
| `{ "test_version": 2 }` | The scoring of a version of its test in the place of the delivered one's: the outcome declarations, the outcome processing, and the weights, variable mappings, and categories of the item references. With it, each item of which it pins a later version with another document | A conversion table, a pass mark, or a weight was wrong, or an item is worth other points |
| `{ "item": "<item>", "annulled": true }` | The highest score of an item for every candidate given it, whatever they answered, as [below](#annulling-an-item) | A question has no right answer |

The answer is `202 Accepted` with the delivery:

| Member | Holds |
|---|---|
| `replacements` | The latest version put in the place of each item's |
| `scored_test_version` | The version of the test whose scoring a rescoring put in place; absent until one did |
| `accepted_rescorings` | What every rescoring was asked for with, in order, by which a client whose request was not answered finds whether it took effect |
| `rescoring` | Until the rescoring ends, the completed attempts re-evaluated, `attempts_rescored`; skipped, `attempts_skipped`; and left, `attempts_remaining` |

In the background, the responses to the item in every completed attempt are scored again, one attempt at a time, or the test is evaluated again over the outcomes its items have:

- A [result](results.md) that another version then scores gains a revision with the reason `rescored`, also where its score stays; one that holds none of the items replaced gains none. One whose [processing stopped](results.md#processing-that-stopped) becomes final so.
- What an attempt presented stays as it was, in the review and for scorers.
- A version of the test changes no route: who took the easier stage by a weight that was wrong keeps its items.
- A templated item is scored by the values its candidate was shown, also where the version draws from another range, or draws one value more.
- A value supplied for a context variable of the delivered item stands; every other context variable takes the default of the version.
- An item that the version cannot score is left out: it keeps its score, and its result names the version and the reason in [`left_out`](results.md). The attempt's other items are scored again.
- An [external score](results.md#external-scores) outside the range that the version gives its outcome, such as 8 where it allows 5, is let go: the outcome awaits another, and the result is not final until it has one.
- An attempt whose stored state cannot be used is skipped, keeps its result, and is logged for the operator.
- A rescoring asked for while one runs starts the count again, and every attempt is scored against both.
- `delivery.rescored` records the end, with the attempts skipped.

| Reason | The item left out | What scores it |
|---|---|---|
| `several_adaptive_attempts` | The version is adaptive, and the candidate made more than one attempt, or took a hint that counts as none: the score builds on each, and only the responses of the last are kept | A version that is not adaptive, from the last responses |
| `other_values` | The version would have shown the candidate another question: another printed number, template block, or choice, such as where another rule computes a number the item prints | A version that leaves what the item shows as it was, and corrects its answer key or response processing |

An attempt open at the rescoring is still presented the version it started with, and is scored against the replacement when it completes; an attempt started afterwards is presented and scored with the replacement. With a version of the test, an open attempt likewise runs with the scoring it started with until it completes, and every candidate is shown the delivered version. Each item of a result names both: `delivered_version`, the version the candidate was shown, and `scored_version`, the version whose processing gave its outcomes. The result names as `scored_test_version` the version of the test that scored it.

An item the test version the delivery delivers does not pin is refused with `invalid_request`, naming `/item`. The kernel refuses with `invalid_request`, naming `/version`, and changes no result for a version that:

- is the one the delivery delivers;
- declares a response variable with another identifier, cardinality, or base type than the version the delivery delivers;
- declares an externally scored outcome otherwise than that version, in identifier, cardinality, base type, or `external-scored` value, since that would change whether a result awaits a score;
- binds no portable custom interaction to a response that one of the version the delivery delivers is bound to, since the states such an interaction reported would then fit no interaction of the item;
- refers to a stimulus the test version does not pin, which no candidate could then be shown;
- declares another `normal-maximum` than the version the delivery delivers, where the test declares one for an outcome of its own, which may sum it: store a version of the test that pins the item and declares the new sum, and rescore with that.

A version of the test is refused so too, naming `/test_version` once for each thing it changes beside its scoring, and where: the questions, the arrangement, a time limit, or a text of a test part or section; an outcome it no longer declares, or declares otherwise; and a further outcome scored externally.

A candidate chooses Mars in a further delivery of the planets test, where Mars is the right answer, and the answer key is then corrected to Venus, `ChoiceA`, in a new version of the item:

```sh
rescored_delivery=$(api "$PROVATIA_URL/v1/deliveries" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$test_id\", \"test_version\": 1, \"title\": \"Planets, rescored\"}" | jq --raw-output '.id')
started=$(api "$PROVATIA_URL/v1/deliveries/$rescored_delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-7f3a"}')
rescored_attempt=$(jq --raw-output '.attempt.id' <<<"$started")
rescored_token=$(jq --raw-output '.candidate_session_token.token' <<<"$started")
api "$PROVATIA_URL/v1/attempts/$rescored_attempt/item" --header "Authorization: Bearer $rescored_token" >/dev/null
api "$PROVATIA_URL/v1/attempts/$rescored_attempt/items/I1/responses" \
  --header "Authorization: Bearer $rescored_token" \
  --json '{"save": "save-0001", "revision": 0, "responses": {"RESPONSE": {"base": {"identifier": "ChoiceB"}}}}' >/dev/null
api --request POST "$PROVATIA_URL/v1/attempts/$rescored_attempt/end" \
  --header "Authorization: Bearer $rescored_token" >/dev/null
red_planet=$(jq --raw-output '.tests[0].items[] | select(.reference == "I1") | .item' <<<"$import")
sed 's|<qti-value>ChoiceB</qti-value>|<qti-value>ChoiceA</qti-value>|' content/planets/items/item-1.xml \
  >/tmp/provatia-red-planet-corrected.xml
corrected=$(api "$PROVATIA_URL/v1/content/$red_planet/versions?root=$(jq --raw-output '.root' <<<"$import")&path=items/item-1.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-red-planet-corrected.xml)
```

The rescoring answers with the delivery and the progress of its job, which `delivery.rescored` reports ended; the candidate's result then gains a revision scoring Mars 0:

```sh
api "$PROVATIA_URL/v1/deliveries/$rescored_delivery/rescoring" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"item\": \"$red_planet\", \"version\": $(jq '.version' <<<"$corrected")}" |
  jq '{title, replacements, rescoring}'
api "$PROVATIA_URL/v1/events?types=delivery.rescored&wait=30" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.data | length == 1' >/dev/null
api "$PROVATIA_URL/v1/attempts/$rescored_attempt/result" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" |
  jq --exit-status --argjson version "$(jq '.version' <<<"$corrected")" \
    '.revision == 2 and .reason == "rescored" and .test_outcomes.SCORE.base.float == 0
     and .items[0].delivered_version == 1 and .items[0].scored_version == $version' >/dev/null
```

```json
{ "title": "Planets, rescored", "replacements": [ { "item": "itm_01m92px12tetsrnqd61a3davm3", "version": 3 } ], "rescoring": { "attempts_rescored": 0, "attempts_skipped": 0, "attempts_remaining": 1 } }
```

### Annulling an item

An item annulled gives each numeric outcome that its response processing sets the `normal-maximum` that the version in force declares, in every completed attempt that was given the item, in those open once they complete, and in those started afterwards. The item is presented and answered as before. It is given to a candidate who never opened it too, but not to one whom a pre-condition or a branch rule led past it, whose score stays.

`GET /v1/deliveries/<delivery>/annulments/<item>`, with `deliveries:read`, says before how many candidates were given the item by now, how many of them have an attempt open, and the `maximum_score` each has once it is annulled. Where the kernel would refuse, it says why, as of the red planet item above, which declares no highest score:

```sh
api "$PROVATIA_URL/v1/deliveries/$rescored_delivery/annulments/$red_planet" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

```json
{ "candidates": 1, "candidates_open": 0, "refusal": "no_highest_score" }
```

| `refusal` | The item | What to do |
|---|---|---|
| `annulled` | Is annulled already | |
| `scored_externally` | Has an outcome that an external scorer gives | [Correct its score](results.md#external-scores) in each attempt |
| `no_highest_score` | Sets a numeric outcome without a `normal-maximum`, or sets none | Rescore with a version that declares it, and then annul the item |

### What was corrected since a delivery

`GET /v1/deliveries/<delivery>/corrected-content`, with `deliveries:read`, lists what a rescoring could take, the latest stored first, a page at a time ([pagination](conventions.md#pagination)): each item whose latest version is later than the one that scores it there and has another document, and the test where the scoring of its latest version, or the points of an item it pins, differ from those in force. A fragment or a response processing template that an item includes is no part of its document. Of a question whose key was corrected twice, once by the rescoring above, the later version is listed:

```sh
sed 's|<qti-value>ChoiceB</qti-value>|<qti-value>ChoiceC</qti-value>|' content/planets/items/item-1.xml \
  >/tmp/provatia-red-planet-corrected.xml
api "$PROVATIA_URL/v1/content/$red_planet/versions?root=$(jq --raw-output '.root' <<<"$import")&path=items/item-1.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-red-planet-corrected.xml >/dev/null
api "$PROVATIA_URL/v1/deliveries/$rescored_delivery/corrected-content" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq '.data[0]'
```

```json
{ "id": "itm_01m92px12tetsrnqd61a3davm3", "kind": "item", "title": "Red planet", "version": 4, "root": "rot_01m92r4e0sfd7a6c1xj2k9v8qn", "created_at": "2026-12-05T10:31:07.214Z", "differences": [] }
```

| Member | Holds |
|---|---|
| `id`, `kind`, `title`, `version`, `root`, `created_at` | The content object, its latest version, and when that was stored |
| `scoring` | Of a test, what changed: each `conversion_table`, `pass_mark`, and `weight`. It is empty where only another rule or a label did |
| `items` | Of a test, the later versions of its items that a rescoring with it puts in place too |
| `differences` | What a rescoring with the version is refused for, each its `kind`, and the test part, section, item, or outcome as its `place`; empty where it is accepted |

## Deleting a delivery

`DELETE /v1/deliveries/<delivery>` deletes a delivery with every attempt, response, candidate file, activity trail, and result of it. The answer is `202 Accepted`:

| When | What |
|---|---|
| At once | No request retrieves the delivery or its attempts, and its asset URLs are refused; `delivery.deleted` is recorded |
| In the background | A [bulk job](../kernel.md#bulk-jobs) removes the data, in a time that grows with the attempts and files; `delivery.removed` records its end |

The events stay for [their 90 days](events.md#how-long-events-are-kept). A delivery with an open attempt is refused with `delivery_in_use`: [terminate](attempts.md#terminating-an-attempt) the attempt first.
