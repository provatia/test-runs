# Candidate endpoints

The requests a candidate's player makes during an attempt, which `specs/kernel/candidate-session` requires.

## An attempt from start to end

A client starts the attempt and hands its candidate session token to the player, whose requests follow in the order a player makes them:

```mermaid
sequenceDiagram
  participant client as Client, with an API credential
  participant player as Player, with a candidate session token
  participant kernel as Kernel
  client->>kernel: POST /v1/deliveries/{delivery}/attempts
  kernel-->>client: the attempt and a candidate session token
  client-->>player: the candidate session token
  player->>kernel: GET /v1/candidate-session
  player->>kernel: GET /v1/attempts/{attempt}/state?seen={version}&wait=55, kept open
  player->>kernel: GET /v1/attempts/{attempt}/item
  player->>kernel: POST /v1/attempts/{attempt}/items/I1/responses
  player->>kernel: POST /v1/attempts/{attempt}/moves
  player->>kernel: POST /v1/attempts/{attempt}/items/I1/submission
  player->>kernel: POST /v1/attempts/{attempt}/end
  kernel-->>player: the attempt, completed
  player->>kernel: GET /v1/attempts/{attempt}/review
```

The shell blocks of this page continue those of the [start page](README.md#an-attempt-from-import-to-result), with a second candidate of its delivery:

```sh
started=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-2b9e"}')
attempt=$(jq --raw-output '.attempt.id' <<<"$started")
token=$(jq --raw-output '.candidate_session_token.token' <<<"$started")
```

## Authentication and origin

A candidate endpoint is authenticated by a [candidate session token](conventions.md#secrets-and-scopes), sent as `Authorization: Bearer <candidate session token>`. A candidate session token is for one attempt: a request for any other attempt is answered as not found, and the management endpoints do not accept it. The endpoints set and read no cookie, and any origin may call them: a CORS preflight is answered with `Access-Control-Allow-Origin: *` and the methods and headers a candidate request uses, and every response carries `Access-Control-Allow-Origin: *` and `Access-Control-Expose-Headers: Retry-After`, so that a page reads when to repeat a request the kernel answered with 503.

### Safe Exam Browser

While an attempt of a delivery that states `safe_exam_browser` is open, each candidate request carries the hashes of the delivery's keys, each the SHA-256, in lower-case hexadecimal, of an address without its fragment followed by the key, as Safe Exam Browser's developer pages [Config Key](https://safeexambrowser.org/developer/seb-config-key.html) and [Browser Exam Key](https://safeexambrowser.org/developer/documents/SEB-Specification-BrowserExamKey.pdf) define them:

| Headers | Sent by | Address hashed |
|---|---|---|
| `X-SafeExamBrowser-ConfigKeyHash`, the Config Key's; `X-SafeExamBrowser-RequestHash`, one Browser Exam Key's | The browser, to the host of its page alone | The request's, with `http` or `https` |
| `Safe-Exam-Browser-Config-Key-Hash` and `Safe-Exam-Browser-Request-Hash`, the values of `SafeExamBrowser.security.configKey` and `.browserExamKey` | The page, from the browser's JavaScript API, as the kernel is of another origin and the browser for macOS sends no header | The page's, which `Safe-Exam-Browser-Page` gives |

A request that carries neither pair, or hashes that do not match, is refused with `403` and `safe_exam_browser_required`, recording nothing of it, and an attempt in progress is suspended by the kernel until a client resumes it, the `reason` `safe_exam_browser_required` in its trail and its `attempt.suspended` event. A completed attempt's requests, such as its review, are not checked. The hashes are fixed for each address, so they keep out a browser that is not Safe Exam Browser, and not a person who records the browser's requests and sends them again ([Threat model](../threat-model.md#safe-exam-browser)).

## The attempt in every response

Every JSON response to the candidate carries the attempt as the candidate follows it, beside the members of the operation:

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 2, "position": "I2", "position_change": "moved", "awaiting_stage": false, "remaining_times": [ { "unit": "test", "identifier": "planets", "title": "Planets", "seconds": 1185.4, "running": true }, { "unit": "section", "identifier": "S1", "title": "Planets", "seconds": 585.4, "running": true } ], "time_warning_minutes": 5 }
```

| Member | Holds |
|---|---|
| `attempt` | The attempt the candidate session token is for |
| `state` | `in_progress`, `suspended` while a client has suspended the attempt or the candidate is on a [break](#taking-a-break), or `completed` |
| `version` | The version [Following the attempt](#following-the-attempt) waits on |
| `position` | The key of the item the candidate is at, while the attempt is open and awaits neither a stage nor the opening of a test part |
| `position_change` | Why the position last changed: `started`, the attempt's first item; `moved`, a move of the candidate's; `time_limit_elapsed`, the end of a timed unit, which moved the candidate past it or, where nothing followed, ended the attempt; `ended`, the candidate ending the attempt, by a move out of its last test part too; `terminated`, a client terminating it; `delivery_ended`, the end of the delivery; `test_part_opened`, the opening of the scheduled test part the attempt awaited; `section_ended`, the CAT engine ending the adaptive section that the attempt awaited a stage of; or `section_cut_short`, that engine failing for [10 minutes](../kernel.md#cat-engines). The arrival of a stage leaves it that of the start or the move that asked for the stage |
| `awaiting_stage` | Whether the attempt awaits the next stage of an adaptive section from its CAT engine, suspended or not: the next item is not yet available, a request for the item is refused with `awaiting_stage`, and the arrival of the stage changes the version, which ends a wait. While the engine fails, the kernel sends its call again and the attempt keeps waiting, its time standing still but for that of a scheduled test part, which closes at its hour all the same |
| `awaiting_test_part` | While the attempt awaits the opening of a scheduled test part, suspended or not, the part's QTI `identifier`, its `title` where it declares one, its `number`, which is its place among the parts of the test counted from 1, and when it `opens_at`: a request for the item is refused with `awaiting_opening`, and the opening changes the version, which ends a wait |
| `seconds_until_opening` | While the attempt awaits the opening of a test part, the seconds left, to the millisecond, before it opens, by the kernel's clock |
| `test_parts_closed_before_start` | The scheduled test parts that closed before the attempt started, each with its `identifier`, `title`, and `number`, which the attempt never enters and for which no time is added; absent when none did |
| `remaining_times` | The time left in each active timed unit, in this order: the test, the current test part, the sections holding the current item, outermost first, and its item reference, where a maximum time applies, or a scheduled test part closes. Each gives what the `unit` is, `test`, `test_part`, `section`, or `item`; its QTI `identifier`; its `title`, the test's, the test part's where it declares one, or the section's, and for an item none, since its title may tell the answer; of a test part its `number`; the `seconds` left, to the millisecond, before its maximum time elapses; and whether that time is `running`: it stands still while the attempt is suspended or awaits the opening of a test part; while it awaits a stage, but for that of a scheduled test part; and in an item that is not open. A section whose `visible` is false is left out, though its time limits apply and the kernel ends it when they elapse. The kernel counts the times by its own clock, which runs while the candidate is disconnected and stands still in an [outage](../kernel.md#outages) of the kernel; the player counts them down between responses |
| `time_warning_minutes` | The minutes before the end of a time limit at which the delivery has its candidates warned, so that a player warns then and shows a time the candidate hid |
| `breaks` | While the attempt is open and its candidate is granted [breaks](#taking-a-break): the `seconds_left` of them, to the millisecond, where the delivery limits them, and on a break its `current` identifier; absent for every other candidate |
| `seconds_until_delivery_end` | While the attempt is open and its delivery states an end, the seconds left, to the millisecond, before its `ends_at`, by the kernel's clock, which no suspension stops. A change of the end reaches the candidate with the next response and ends no wait |
| `delivery_end_comes_first` | With `seconds_until_delivery_end`, whether that end comes before the time limits of the test and its test parts can have ended the attempt, were it to run on without a stop: once the test's has elapsed, or that of the current test part and of every one after it. A player that shows the time until an end that comes later shows a time that nobody can use. It is true where neither the test nor each of those parts has a limit that ends it |

A timed unit's maximum time is applied by the kernel's clock: once it has elapsed, the next request finds the unit ended, its items closed, and the candidate moved past it, but for a section or an item of a test part navigated in nonlinear mode, at whose closed item they stay. Where nothing follows the unit, as after the test, the attempt is completed. In a linear test part, the end of an item's time moves the candidate on as their own move to the next item would, the end of the test part or the test included, and a move they send from the closed item after it is refused with `stale_position`; where a minimum time holds that move back, the closed item stays the candidate's position, offering the move on, or the end at the last item, without an answer, once that time has passed. A response to an item of a unit whose maximum time has elapsed is refused with `item_not_open`, or with `attempt_not_in_progress` once the attempt is completed, unless the unit's time limits set `allow-late-submission`, which keeps the unit open until the item's next submission.

## The candidate session

A player given only the kernel's base URL and a candidate session token learns which attempt it is for:

```sh
api "$PROVATIA_URL/v1/candidate-session" --header "Authorization: Bearer $token"
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 0, "position": "I1", "position_change": "started", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "supports": { "active": [], "offered": [], "prohibited": [] } }
```

It also carries the attempt's PNP document, and the supports the document activates, offers, and prohibits, all three empty for an attempt without one. [Supports](../player.md#supports) says what the player does with each.

## The current item

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/item" --header "Authorization: Bearer $token"
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 0, "position": "I1", "position_change": "started", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "item": "I1", "number": 1, "test_part_last_number": 3, "markup": "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<qti-assessment-item ...", "stimuli": [], "rubric_blocks": [], "revision": 0, "responses": { "RESPONSE": { "base": null } }, "moves": { "next": true, "previous": false, "items": ["I1", "I2", "I3"], "first_number": 1, "answered": [], "chosen_labels": {}, "without_interaction": [], "closed_unanswered": [], "end_test_part": false, "end_test": true, "next_submits": false, "next_needs_response": false, "next_ends_test": false }, "portable_custom_interactions": [], "validate_responses": false, "submission_mode": "individual", "item_state": "interacting", "submission_shows": false, "comments_allowed": false, "end_waits_for_answers": false, "test_feedback": [], "asset_urls_valid_seconds": 5400 }
```

| Member | Holds |
|---|---|
| `item` | The item's key: the identifier of its reference in the test, followed, in a section that selects with replacement, by the number of its instance in brackets, as `I1[2]`. The paths of the item endpoints, `moves`, a move, the attempt's `position`, the review, and the attempt's result name an item by its key. In a path, the brackets are percent-encoded, as `I1%5B2%5D`, since a path segment holds no `[` or `]` unencoded (RFC 3986, section 3.3) |
| `number`, `last_number` | The number of the item's first question, and of its last where the item stands for several, as its `data-questions` states; both absent for an item that stands for none, which `moves` gives the title of. The questions the attempt gives its candidate are counted from 1 in the order it gives them ([interpretation INT-124](../../conformance/interpretations.md#int-124-how-many-questions-an-item-stands-for)): what a pre-condition or a branch rule passes over is not counted, and a number once stated does not change |
| `test_part_last_number` | The number of the last question of the item's test part or, where the part asks none, of the last before it, 0 where there is none; absent while something ahead may change it: an adaptive section that may present another item, or, in a test part navigated in linear mode, a pre-condition or a branch rule |
| `markup` | The item as QTI XML, as the candidate is shown it: its `candidate` view, which holds nothing that `specs/qti/content-inspection` "Content the candidate view omits" lists, such as a correct response or a declaration whose default can be one, nor what authors and their tools write for themselves, which may tell the answer: the title of the item, which is left empty, and labels; its choices in the order of the candidate's session and its template values; the feedback [Feedback](#feedback) lets the candidate see; no catalog; and each asset reference replaced by a path-absolute asset URL, which the player resolves against the kernel's origin |
| `stimuli` | The shared stimuli the item presents, in the order of its stimulus references, in the versions the delivered test version pins or, where a rescoring with a version of the test came before the attempt started, in those the last such version pins: each as the `identifier` of the item's stimulus reference and its `markup`, QTI XML with an empty title and without labels or catalogs, whose asset references are replaced as the item's are |
| `rubric_blocks` | The rubric blocks shown to candidates that apply at the item's position: the test's, its test part's, and those of each section holding the item, outermost first, each as the XML of its `qti-rubric-block` without catalogs, whose asset references are replaced as the item's are, whose printed variables, in its content and after it, are replaced by the text of the test's outcomes, and which holds of the feedback inside it what those outcomes show; an outcome that rests on a score still awaited prints and shows nothing |
| `revision` | The revision of the item session, which a change to the item states |
| `responses` | The responses recorded so far, by response identifier, in the JSON binding of QTI values |
| `moves` | The moves available, as [Moving](#moving) describes them: to the next or previous item, directly to one of the `items`, which stand in the order of their numbers, out of the test part to the one that follows, and ending the test; `first_number`, the number of the first question of the `items`, which the rest follow, absent where they hold none; `titles`, where any of the `items`, or the item itself, stands for no question, the title of each of those by key, such as `{ "I1": "Instructions" }`; `questions`, where any of the `items` stands for several, each of those by key, with the `count` its `data-questions` states and how many are `answered`: none until the item is, and then as many as the values its interactions hold, the plays of a recording left out, such as `{ "I2": { "count": 10, "answered": 3 } }`; `answered`, those of the `items`, and the item itself, that hold a response the candidate gave: one that still holds its default is none until the candidate saves it; `chosen_labels`, for each of those whose only interaction is a choice interaction of the class `qti-labels-decimal`, `qti-labels-lower-alpha`, or `qti-labels-upper-alpha`, by key, the labels of the choices chosen, as the item shows them without their suffix, in the order it presents its choices, such as `{ "I2": ["B"] }`; `without_interaction`, those of the `items` that hold no interaction, such as a page of instructions, and so ask for no answer; `closed_unanswered`, where `end_waits_for_answers` is true, those of the `items` that ask for an answer, hold none, and are closed, so that the end does not wait for them; `next_submits`, whether the move to the next item submits the item, as it does in a test part navigated in linear mode whose items are submitted individually; `next_needs_response`, whether that move waits until the item has a response, as its effective `allow-skipping` is false, or its responses are validated and none breaks a constraint, or as `end_waits_for_answers` is true and it ends the test part, or leaves the last item of an adaptive section's stage, after which the CAT engine may end it; and `next_ends_test`, whether it ends the test, as no item is left in a test part navigated in linear mode, so that a player asks first. A branch rule, a pre-condition, or a CAT engine can end a test sooner |
| `catalog_cards` | The cards that the attempt's PNP document selects in the catalogs of the item, its stimuli, rubric blocks, and test feedback, each naming its document, absent for an attempt without one |
| `portable_custom_interactions` | The item's [portable custom interactions](#portable-custom-interactions), in document order |
| `validate_responses` | Whether the effective `validate-responses` of the item's session control has the item's responses checked against the constraints of their interactions before it is submitted, which it does not where no test part, section, or item reference declares it |
| `submission_mode` | The `submission-mode` of the item's test part: `individual`, where the candidate submits each item ([Submitting an item](#submitting-an-item)), or `simultaneous`, where the part's responses are processed together when it ends and a submission is refused |
| `item_state` | The item session's state: `interacting` while it accepts responses, and `closed` once its attempts or its time are over, as after a submission ([Submitting an item](#submitting-an-item)), so that a player opened again on a closed item shows it closed. Where its effective `allow-review` is false, a closed item comes without `markup`, and with `stimuli`, `responses`, and `portable_custom_interactions` empty ([Feedback](#feedback)) |
| `submission_shows` | Whether a submission of the item now, or its last where it is closed, can show the candidate something: the item is adaptive, test feedback with access `during` stands over it, or it holds [feedback](#feedback) that stays in sight after the submission. False in a test part whose `submission_mode` is `simultaneous` |
| `submissions_left` | How many more submissions of the item count under the effective `max-attempts` of its session control, 0 once it is closed; absent where `submission_shows` is false, and where nothing limits them: at an adaptive item, whose response processing ends it, and under a `max-attempts` of 0 |
| `comments_allowed` | Whether the effective `allow-comment` of the item's session control lets the candidate comment on it, which it does not where no test part, section, or item reference declares it |
| `end_waits_for_answers` | Whether the delivery has the candidate's end of the test, or of a test part, wait until every question they can still answer is answered ([Ending the attempt](#ending-the-attempt)) |
| `comment` | The candidate's comment on the item, once one is saved |
| `test_feedback` | The test feedback that the test's outcomes make visible ([Feedback](#feedback)), each as the XML of its `qti-test-feedback` without catalogs, whose asset references are replaced as the item's are, whose printed variables are replaced by the text of the test's outcomes, and which holds of the feedback inside it what those outcomes show |
| `asset_urls_valid_seconds` | How many seconds after the response the asset URLs of the markup, the stimuli, the rubric blocks, the modules, and the test feedback remain valid: one hour to two ([Assets](assets.md#validity-and-caching)) |

Retrieving the current item presents it: the first time, its item session begins and is stored. Retrieving it again shows the same presentation. A suspended attempt shows no item, and a completed one has none: the request is refused with `attempt_suspended` or `attempt_not_in_progress`.

### Portable custom interactions

Each portable custom interaction is given as the player constructs it, as section 3.7.12.7.1 of the QTI 3 Best Practices and Implementation Guide lists what `getInstance` receives:

```json
{ "response_identifier": "RESPONSE", "properties": { "maxPoints": "3" }, "template_variables": { "range": { "base": { "integer": 4 } } }, "context_variables": { "REGION": { "base": { "string": "EU" } } }, "modules": { "graph": { "primary": { "url": "/v1/assets/<grant>/ast_1w730tx2qbhartbgds05exd6wt/modules/graph.js", "wait_seconds": 7 } } }, "state": "{\"points\":3}" }
```

| Member | Holds |
|---|---|
| `response_identifier` | The identifier of the response the interaction is bound to, which identifies it among the item's interactions |
| `properties` | Its `data-` attributes, each named as HTML names the members of `dataset`: without `data-`, and with each `-` before a lower-case letter removed and the letter upper-cased, so `data-max-points` is `maxPoints`; an attribute with an upper-case letter in its name is left out, as `dataset` leaves it out |
| `template_variables`, `context_variables` | The values for this attempt of the template and context variables its `qti-template-variable` and `qti-context-variable` bind, by identifier, in the JSON binding of QTI values; never the template processing that computed them |
| `modules` | Each module it names, by identifier, with the location it is loaded from first, `primary`, and when that fails, `fallback`, at least one of the two: each the path-absolute asset URL of a file, `url`, which ends in the file's path with the `.js` that a location in a module resolution file leaves out (Appendix D of the guide), and `wait_seconds`, how long the player waits for it before giving it up, 0 for no limit, which is the `waitSeconds` of the resolution file that gives it, or 7 where that file states none or the item declares the location itself (section 3.7.12.2 of the guide, as interpretation INT-073 reads it) |
| `state` | The state the interaction last reported, as reported, once it reports one |

The modules' files were resolved when the item version was stored, as `specs/qti/content-packages` "Portable custom interaction modules" states. The markup keeps the interaction's `qti-interaction-modules`, whose locations, named from the root of the item's root, are replaced by asset URLs as every other asset reference is, a module's without the `.js` that it leaves out.

## Saving responses

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/items/I1/responses" --header "Authorization: Bearer $token" \
  --json '{"save": "save-0001", "revision": 0, "responses": {"RESPONSE": {"base": {"identifier": "ChoiceB"}}}}'
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 0, "position": "I1", "position_change": "started", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "item": "I1", "revision": 1, "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } } }
```

A save records responses to a presented item that is not closed. In a nonlinear test part that need not be the current item, so a candidate with two tabs on different items has both changes recorded. The responses are recorded, in the transaction of the item session's new revision, before the save is acknowledged.

| A save | Is answered with |
|---|---|
| Based on the current revision | The new revision and the responses, and, where the item is answered and has labelled choices, its `chosen_labels`, as the item view's `moves` give them |
| Based on a revision that is no longer current | `stale_revision`, with `current_revision` |
| Sent again, as after a lost acknowledgement: the same identifier, whichever revision it states | The current revision and responses, which a later save may have changed; the save is not applied again |
| Sent within 90 seconds after a client suspended the attempt without a reason, as an answer given before that was on its way | What it would be answered with in progress; the attempt stays `suspended` |
| Sent later in a suspension, or in a [break](#taking-a-break) | `attempt_suspended`; it can be sent again once the attempt goes on |
| By which the responses of the attempt would take more than 4 MiB together, each value of a list or a record counted as 150 bytes more | `invalid_response`, without `errors`; the responses recorded before are kept, and a shorter one is accepted |
| Holding a response the item cannot accept | `invalid_response`, with an [entry](conventions.md#errors) in `errors` for each response refused, by a pointer such as `/responses/RESPONSE`, naming the constraint it goes past, such as `max_choices` for more choices than `max-choices`; the responses recorded before are kept |

The planets test's item `I1` offers no choice `ChoiceZ`, so a save choosing it is refused, naming the response without a constraint:

```sh
curl "${curl_options[@]}" "$PROVATIA_URL/v1/attempts/$attempt/items/I1/responses" --header "Authorization: Bearer $token" \
  --json '{"save": "save-0002", "revision": 1, "responses": {"RESPONSE": {"base": {"identifier": "ChoiceZ"}}}}'
```

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_response", "detail": "responses are not values the item accepts; errors lists each", "errors": [ { "pointer": "/responses/RESPONSE", "detail": "the response to RESPONSE names ChoiceZ, which its interaction does not offer" } ] }
```

The save identifier is chosen by the sender and kept with the attempt. It names one change of the item, which a save, a comment, a play, or an upload makes: a comment with the identifier of a save of the item is taken for that save sent again, and not kept. A save based on revision 0, now that the item session is at revision 1, is refused; the first save sent again is acknowledged with the revision it gave:

```sh
refused 409 stale_revision "$PROVATIA_URL/v1/attempts/$attempt/items/I1/responses" \
  --header "Authorization: Bearer $token" \
  --json '{"save": "save-0002", "revision": 0, "responses": {"RESPONSE": {"base": {"identifier": "ChoiceA"}}}}'
api "$PROVATIA_URL/v1/attempts/$attempt/items/I1/responses" --header "Authorization: Bearer $token" \
  --json '{"save": "save-0001", "revision": 0, "responses": {"RESPONSE": {"base": {"identifier": "ChoiceB"}}}}' \
  | jq --exit-status '.revision == 1' >/dev/null
```

A save also carries, in `states`, the state each portable custom interaction of the item reports, by the identifier of its response, as a string of at most 65,536 bytes of UTF-8, `MAX_STATE_BYTES` of `@provatia/kernel-client`, which the 750 kbit/s upload of the reference device of `specs/player/performance` sends in 0.7 seconds. The kernel keeps each in the place of the state the interaction reported before, without reading it, and returns it with the item. A state of a response no portable custom interaction of the item is bound to, or longer than `MAX_STATE_BYTES`, is refused with `invalid_request`, naming it by a pointer such as `/states/RESPONSE`; the save is not applied, and the states and responses recorded before are kept. A save to a portable custom interaction's response `RESPONSE` carries its state so:

```json
{ "save": "save-0002", "revision": 1, "responses": { "RESPONSE": { "base": { "integer": 3 } } }, "states": { "RESPONSE": "{\"points\":3}" } }
```

The planets test's items hold no portable custom interaction, so a state is refused:

```sh
refused 422 invalid_request "$PROVATIA_URL/v1/attempts/$attempt/items/I1/responses" \
  --header "Authorization: Bearer $token" \
  --json '{"save": "save-0003", "revision": 1, "responses": {}, "states": {"RESPONSE": "{}"}}'
```

## Uploading a file

The response of an upload or drawing interaction, and the recording of the recording interaction `urn:provatia:interaction:recording`, of the type `audio`, is a file, which the body of an upload carries in the media type its `Content-Type` declares. The query names the response, and states the save identifier and the revision as a save's body does; that of a recording may carry in `state`, of 1 to 255 characters, the state that its interaction reports, kept as one of a save is. The response of the planets test's item `I1` is a choice, so an upload to it is refused:

```sh
refused 422 invalid_response \
  "$PROVATIA_URL/v1/attempts/$attempt/items/I1/files?response=RESPONSE&save=upload-0001&revision=1&name=report.pdf" \
  --header "Authorization: Bearer $token" --header "Content-Type: application/pdf" --data-binary '%PDF-1.7'
```

An upload interaction bound to `RESPONSE` of item `I3` records the file:

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 2, "position": "I3", "position_change": "moved", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "item": "I3", "revision": 1, "responses": { "RESPONSE": { "base": { "file": { "mime": "application/pdf", "name": "report.pdf", "id": "fil_01m92qm4c5f3nsz7q8vbe7x2kd" } } } } }
```

A file is bound as the JSON binding of QTI values binds one, by its media type and name, with the `id` of the candidate file it is. An upload is answered as a save is, and is also refused with `body_too_large` above 20 MB, `MAX_FILE_BYTES` of `@provatia/kernel-client`; with `body_too_slow` when it is not whole within 27 minutes, in which 20 MB arrive at 100 kbit/s, so that only a smaller file, or another connection, helps; and with `invalid_response` when the interaction does not accept the file's media type: an upload interaction accepts the media types of its `type`, or any without one, and a drawing interaction the format of the image drawn on, and PNG. A save cannot set a file; a refused or repeated upload keeps nothing, and an upload or save that replaces or clears a file response deletes the file it named, whose download then answers `not_found`.

The kernel checks the attempt, the item, the revision, and the media type, and a `Content-Length` above `MAX_FILE_BYTES`, before it reads the body, so that a refused upload is answered without the file being stored; a body sent without a length is refused once it runs past `MAX_FILE_BYTES`. An upload that finds no room among the [files that arrive](../kernel.md#limits) waits up to 25 seconds for it, and is then refused with `temporarily_unavailable`.

The attempt's candidate downloads a file of the attempt with `GET /v1/attempts/<attempt>/files/<file>`. The answer carries the file in the media type its upload declared, with `Content-Disposition: attachment` and `X-Content-Type-Options: nosniff`, so that a browser saves it rather than showing it as a page of the kernel's origin, and `Content-Security-Policy: sandbox`, so that a browser that opens it all the same gives it no access to that origin. A file of another attempt is answered as not found; a client holding `results:read` downloads any file of its tenant with `GET /v1/files/<file>`.

## Commenting on an item

Where `comments_allowed` is true, the candidate saves a comment on the item, of at most 10,000 bytes of UTF-8, `MAX_COMMENT_BYTES` of `@provatia/kernel-client`, which every view of the item and its result return, in place of any saved before:

```json
{ "save": "comment-0001", "revision": 1, "comment": "Check units" }
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 0, "position": "I1", "position_change": "started", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "item": "I1", "revision": 2, "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } }, "comment": "Check units" }
```

A comment states a revision and carries an identifier as a save does, and is answered as a save is. A comment longer than `MAX_COMMENT_BYTES` is refused with `invalid_request`, and the comment saved before is kept. Where the item's session control allows no comment, as for the planets test's items, it is refused with `comment_not_allowed`:

```sh
refused 409 comment_not_allowed "$PROVATIA_URL/v1/attempts/$attempt/items/I1/comment" \
  --header "Authorization: Bearer $token" \
  --json '{"save": "comment-0001", "revision": 1, "comment": "Check units"}'
```

## Playing media

The response of a media interaction is the number of times its media was played, which the kernel counts; a save cannot set it:

```json
{ "save": "play-0001", "revision": 1, "response": "PLAYS" }
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 1, "position": "I2", "position_change": "moved", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "item": "I2", "revision": 2, "responses": { "PLAYS": { "base": { "integer": 1 } } } }
```

A play states a revision and carries an identifier as a save does, and is answered as the table above says, so a play sent again after a lost acknowledgement is counted once. A play of a response no media interaction is bound to, as every response of the planets test's items, or beyond the interaction's `max-plays`, is refused with `invalid_response`:

```sh
refused 422 invalid_response "$PROVATIA_URL/v1/attempts/$attempt/items/I1/plays" \
  --header "Authorization: Bearer $token" \
  --json '{"save": "play-0001", "revision": 1, "response": "RESPONSE"}'
```

## Moving

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/moves" --header "Authorization: Bearer $token" \
  --json '{"save": "move-0001", "from": "I1", "move": "next"}' | jq '{item, position_change}'
```

```json
{ "item": "I2", "position_change": "moved" }
```

| `move` | Moves the candidate |
|---|---|
| `next` | To the next item; in a test part navigated in linear mode, where the branch rule of the item left and the pre-conditions of the items ahead lead, and out of the part after its last item |
| `previous` | To the previous item of a test part navigated in nonlinear mode |
| `item` | To the item of the part, navigated in nonlinear mode, whose key `item` names |
| `end_test_part` | Out of the test part, to the first item of the next whose pre-conditions hold. The item view offers it wherever a part follows, also while a minimum time holds it back: that time passes without another view, so the refusal alone says how long. It does not while an end that waits for every answer waits for questions of the part still to come ([Ending the attempt](#ending-the-attempt)) |

In a test part navigated in linear mode whose items are submitted individually, a move to the next item first submits the item left, as [Submitting an item](#submitting-an-item) describes, and closes it, since the candidate cannot return to it; its response processing and the test's outcome processing run before the branch rule and the pre-conditions are evaluated. Such a move is refused as the submission would be: with `invalid_response`, naming each constraint a response breaks, where the item's responses are validated.

A move is available only as the test allows it, which the item view's `moves` reports, with the one exception of `end_test_part`: in a test part navigated in linear mode, a move forward waits for a response to an item whose effective `allow-skipping` is false, and for the minimum time of each timed unit it leaves. A move that is not available is refused with `move_not_available`, and one that leaves a timed unit before its minimum time has passed with `minimum_time_not_elapsed`, whose `seconds_until_allowed` gives the seconds until it has. A move states the key of the item it was made from; one made from a position that is no longer current is refused with `stale_position`, as another move from `I1` is, and the player retrieves the current item:

```sh
refused 409 stale_position "$PROVATIA_URL/v1/attempts/$attempt/moves" \
  --header "Authorization: Bearer $token" --json '{"save": "move-0002", "from": "I1", "move": "next"}'
```

A move carries an identifier as a save does. The same move sent again, as after a lost answer, is answered with the item the candidate is at by then, and moves them no further, even where they have come back to the item it was made from. Where they are at none by then, as after the move that ended the test, it is refused as any other move is, and the [attempt's state](#following-the-attempt) says what became of it:

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/moves" --header "Authorization: Bearer $token" \
  --json '{"save": "move-0001", "from": "I1", "move": "next"}' | jq --exit-status '.item == "I2"' >/dev/null
```

The answer is the item moved to, presented, as the current item endpoint returns it. A move out of the last test part ends the test, and the answer is the attempt, completed, as [Ending the attempt](#ending-the-attempt) answers. A move past the last item a CAT engine's stage presents asks the engine for the next stage, and one out of a test part before the next opens waits for the opening: the answer is the attempt's state, which names no position until the stage arrives or the part opens.

## Submitting an item

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/items/I1/submission" --header "Authorization: Bearer $token" \
  --json '{"save": "submission-0001", "revision": 1}'
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "in_progress", "version": 1, "position": "I2", "position_change": "moved", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "item": "I1", "revision": 2, "item_state": "closed", "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } }, "markup": "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<qti-assessment-item ...", "test_feedback": [], "asset_urls_valid_seconds": 5400 }
```

In a test part whose items are submitted individually, a submission ends the candidate's attempt at a presented item that is not closed: response processing computes the item's outcomes, the test's outcome processing runs, and the item session is closed once its attempts are over, or, for an adaptive item, once response processing completes it. It carries an identifier and states the item session's revision, as a save does: sent again with its identifier, it is answered with the item as it stands by then, and is not made again, until the attempt is suspended or completed, which refuses it as any other submission. A candidate who activates an end-attempt interaction submits the item with `interaction`, the identifier of the response the interaction is bound to, which the submission sets to true:

```json
{ "save": "submission-0001", "revision": 1, "interaction": "HINT" }
```

The planets test's items have no end-attempt interaction, so a submission naming one is refused:

```sh
refused 422 invalid_request "$PROVATIA_URL/v1/attempts/$attempt/items/I2/submission" \
  --header "Authorization: Bearer $token" --json '{"save": "submission-0002", "revision": 0, "interaction": "HINT"}'
```

The answer carries the item session's new state, `item_state`, its `markup` and `test_feedback` as the item view's are, after the submission, and not its outcomes, which the candidate does not see under the review policy `none`.

| A submission | Is refused with |
|---|---|
| Of a closed item, such as one whose attempts are exhausted | `item_not_open` |
| In a test part whose items are submitted together | `simultaneous_submission` |
| Whose responses break constraints of their interactions, such as `min-choices`, where the effective `validate-responses` is true | `invalid_response`, with an [entry](conventions.md#errors) in `errors` for each constraint each response breaks, such as `min_choices`; the item stays open with its responses |
| Of an item with no response whose effective `allow-skipping` is false | `invalid_response`, without `errors`, since no response breaks a constraint; the item stays open |
| Naming in `interaction` a response no end-attempt interaction is bound to | `invalid_request` |

## Taking a break

A candidate whose PNP document gives `breaks` of its `environment` as true pauses the attempt by themselves, with an identifier of the player's choice for the break, and returns from it with the same identifier:

```sh
rested=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-3d70", "pnp_document": "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\"><environment><breaks>true</breaks></environment></access-for-all-pnp>"}')
rested_attempt=$(jq --raw-output '.attempt.id' <<<"$rested")
rested_token=$(jq --raw-output '.candidate_session_token.token' <<<"$rested")
api "$PROVATIA_URL/v1/attempts/$rested_attempt/break" --header "Authorization: Bearer $rested_token" \
  --json '{"save": "break-0001"}'
```

```json
{ "attempt": "att_01m92qzc1vfgrb0k7wq3m5hx2d", "state": "suspended", "version": 1, "position": "I1", "position_change": "started", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "breaks": { "current": "break-0001" } }
```

A break is a suspension with the reason `break`: every response stays, the times in `remaining_times` stand still, and the kernel gives the candidate no item until it ends. The end of the delivery does not move, and completes an attempt on a break.

```sh
refused 409 attempt_suspended "$PROVATIA_URL/v1/attempts/$rested_attempt/item" --header "Authorization: Bearer $rested_token"
api "$PROVATIA_URL/v1/attempts/$rested_attempt/return" --header "Authorization: Bearer $rested_token" \
  --json '{"break": "break-0001"}' | jq --exit-status '.state == "in_progress"' >/dev/null
```

| A break ends | Then |
|---|---|
| When the candidate returns, in any browser with a valid candidate session token of the attempt, whose state gives the break as `breaks.current` | The attempt is in progress, at the item it was at |
| When the breaks of the attempt add up to the `break_seconds` of its delivery, whether or not the candidate is connected | The attempt is in progress and its time runs from that moment; a further break is refused with `breaks_used_up` |
| When a client resumes the attempt | The attempt is in progress |
| When a client suspends the attempt, which then says `break_held` | The attempt stays suspended, and the candidate's return is refused with `attempt_suspended`. A resumption with `keeps_break` true has them on the break again, with the `seconds_left` it had at the suspension; any other has the attempt go on |

Requests that arrive twice or late change nothing:

| Request | Answer |
|---|---|
| A break asked for with the identifier of an earlier one, or while the candidate is on one | The attempt as it stands |
| A return while the attempt is in progress | The attempt as it stands |
| A return naming an earlier break, while the candidate is on another | The attempt as it stands, on that other break |

A break is refused with `breaks_not_granted` where the PNP document grants none or the attempt has no such document.

## Feedback

The item view and the answer to a submission present an item with the feedback its outcomes make visible while a further attempt at the item is allowed, and after the last attempt only where the effective `show-feedback` of its item session control is true, which is false where no test part, section, or item reference declares it, or where the item is adaptive: QTI ignores `show-feedback` for an adaptive item whose `allow-review` is true, and shows the feedback of its final outcomes. Before the first attempt ends, the item is presented as at its start. In a test part whose items are submitted together, an item's one attempt ends with the part, which the candidate does not return to, so no answer during the attempt carries its feedback, which the review shows where `show-feedback` is true, as the explanation of each question (interpretation INT-097 of the conformance suite). Both also carry the test feedback that the test's outcomes make visible: that with access `during` of the test and of the item's test part; and, on the first item of that part the candidate comes to, until they go on from it, that with access `atEnd` of the test part that ended last. The [review](#reviewing-the-completed-attempt) shows the feedback with access `atEnd` of the test and of every test part. Test feedback that an outcome shows or hides, or that prints one, is left out of all three while that outcome rests on a score still awaited, such as that of an essay. An item shows feedback that rests on such a score as at the start of an attempt until the score comes, an adaptive item once it is closed.

Once the last attempt at an item whose effective `allow-review` is false has ended, "the candidate can not review the qti-item-body or their responses" (QTI 3.0.1 information model, section 7.19.3). The item view and the answers to its saves and submission then come without its `markup`, stimuli, portable custom interactions, and cards, and without its responses and `chosen_labels`, while `moves` still names it among the answered. A player says in its place that the question is handed in.

## Ending the attempt

Ending the attempt ends the test: every item session closes, the test's outcome processing runs, and the attempt is `completed` for good. Before the minimum time of the test or of its current part has passed, or, in a part navigated in linear mode, that of the current section or item, the end is refused with `minimum_time_not_elapsed`, whose `seconds_until_allowed` gives the seconds until it has, and the item view's `moves` offers no `end_test`. Where the delivery's `end_waits_for_answers` is true, the end, and a move that leaves the test part, to the next item included, or the last item of an adaptive section's stage, after which the CAT engine may end it, are refused with `items_unanswered` while a question the candidate can still answer holds an interaction and no answer: in a test part navigated in nonlinear mode, each of the `items` they may move to, and in one navigated in linear mode, the one they are at; a closed item takes no answer, and a page of instructions asks for none. `detail` names their questions, which `moves` holds for a client, and the attempt stays as it was. The end of the test is refused so too, naming none, and `moves` offers no `end_test`, while questions follow that they have yet to reach: in a later test part, in a stage still to come, or after the item in a part navigated in linear mode. So is the end of the test part, and `moves` offers no `end_test_part`, while any of those is in the part itself. They move on to them, and where a branch rule or a pre-condition passes them all over, that move ends the test. The end of the test's time, of the delivery, or one by a client waits for nothing. A change to a completed attempt is refused with `attempt_not_in_progress`. The answer is the attempt, completed:

```sh
api --request POST "$PROVATIA_URL/v1/attempts/$attempt/end" --header "Authorization: Bearer $token"
refused 409 attempt_not_in_progress "$PROVATIA_URL/v1/attempts/$attempt/items/I2/responses" \
  --header "Authorization: Bearer $token" \
  --json '{"save": "save-0004", "revision": 0, "responses": {"RESPONSE": {"base": {"identifier": "ChoiceB"}}}}'
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "completed", "version": 2, "position_change": "ended", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5 }
```

Every change to an attempt first locks its attempt record, so changes to one attempt are applied one at a time.

## Reviewing the completed attempt

A candidate session token of a completed attempt, issued before or after it completed, opens its review. Under the review policy `none` of the walk-through's delivery, it lists no item:

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/review" --header "Authorization: Bearer $token" \
  | jq --exit-status '.review_policy == "none" and .items == []' >/dev/null
```

Under `responses_and_solutions`, it shows each item with its solution:

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "completed", "version": 4, "position_change": "ended", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "result_status": "final", "review_policy": "responses_and_solutions", "test_feedback": [], "items": [ { "item": "I1", "number": 1, "markup": "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<qti-assessment-item ...", "stimuli": [], "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } }, "annulled": false, "correct_responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } }, "correct": true, "outcomes": { "SCORE": { "base": { "float": 1.0 } } }, "unsettled_outcomes": [], "portable_custom_interactions": [] } ], "not_presented": [2, 3], "not_reviewable": [], "asset_urls_valid_seconds": 5400 }
```

`result_status` is the `status` of the attempt's result, whatever the policy: while it is `pending_external_scoring`, what the review shows may change. `test_feedback` holds the test feedback with access `atEnd` that the test's outcomes make visible, whatever the policy, its printed variables replaced by the text of the outcomes, and `catalog_cards` the cards the attempt's PNP document selects in its catalogs. `not_presented` holds the numbers of the questions of the items the candidate could have opened and did not, where the policy and their `allow-review` would show them, and `not_reviewable` those whose `allow-review` is false; of an item that a pre-condition or a branch rule passed over, and of one that stands for no question, the review says nothing. `items` holds the items presented in the attempt, in the order of their numbers, each with its `number`, and the `last_number` of one that stands for several questions, as the review policy that holds for the attempt, `review_policy`, allows when the review is requested, each within its item session control: the one a client gave the attempt with `PUT /v1/attempts/<attempt>/review-policy`, or else its delivery's:

| Review policy | An item is shown | With |
|---|---|---|
| `none` | Never | |
| `responses` | Where its effective `allow-review` is true, the default | Its `markup` without feedback, `stimuli`, `responses`, and `portable_custom_interactions` as the item view gives them, each with the state it last reported, so that the player constructs each interaction as the candidate left it, and the `catalog_cards` of the item and its stimuli |
| `responses_and_solutions` | Where its effective `allow-review` is true | Also `annulled`, `correct_responses`, `correct`, which says whether the answer is right, `outcomes`, without an outcome that rests on an external score still awaited, which `unsettled_outcomes` names, and `maximum_score`, the greatest `SCORE` the item declares, if it declares one, where its effective `show-solution` is true, and its `markup` with the feedback its final outcomes make visible where its effective `show-feedback` is true or the item is adaptive; both are false where not declared |

An item with `annulled` true counts for everyone given it with all its points ("Annulling an item" in `specs/kernel/results`); it has no `correct_responses`, and only the feedback it shows before any answer, since what the rest names may be what it was annulled for. An adaptive item's feedback is that of its final outcomes, never that of an earlier attempt at it. A review of an attempt in progress is refused with `attempt_not_completed`.

## Following the attempt

The player keeps one request open for the attempt's state, so a change made elsewhere, such as the candidate ending the attempt in another tab, reaches the player without action on the candidate's part:

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/state?seen=0&wait=55" --header "Authorization: Bearer $token"
```

```json
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "state": "completed", "version": 2, "position_change": "ended", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5 }
```

`version` increases with every change that ends a wait, which "Attempt version" in `specs/kernel/candidate-session` lists, such as a change of the attempt's state or of the candidate's position, the end of a timed unit, and time a client grants, and not when responses are saved or time passes. A completed attempt has no position. A change the candidate did not make, such as a client's suspension, the time it grants, or the end of a section by its time limit, reaches the player this way, with the new position and `position_change` saying why where it moved the candidate. Where the version changed and the position did not, as at the end of a section of a nonlinear test part, the [current item](#the-current-item) retrieved again says whether it is closed. With `seen`, the version the player last saw, and `wait`, up to 55 seconds, the request returns at once if the version differs, and otherwise stays open until it changes or the wait elapses, when it returns the state unchanged. Without them, it returns at once.

An open request holds no database connection: a notification on a PostgreSQL channel, sent after the change commits, wakes it, as the kernel guide's [Waiting requests](../kernel.md#waiting-requests) describes.

```mermaid
sequenceDiagram
  participant player as Player
  participant waiting as Kernel instance holding the request
  participant changing as Kernel instance making the change
  participant pg as PostgreSQL
  player->>waiting: GET /v1/attempts/{attempt}/state?seen=3&wait=55
  changing->>pg: end the attempt, commit
  changing->>pg: notify the attempt's change
  pg-->>waiting: notification
  waiting->>pg: read the attempt record
  waiting-->>player: state completed, version 4
```
