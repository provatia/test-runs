# Results

Reading, listing, and scoring the results of completed attempts, and their revisions, which `specs/kernel/results` requires.

## The result of an attempt

The kernel writes an attempt's result in the transaction that completes it, and every later change to it as a revision, recorded by the event shown:

```mermaid
stateDiagram-v2
  [*] --> pending_external_scoring: attempt completed with an external score missing or processing stopped, result.created
  [*] --> final: attempt completed with every outcome set, result.created and result.finalized
  pending_external_scoring --> pending_external_scoring: score supplied with another still missing, or rescored, result.revised
  pending_external_scoring --> final: last missing score supplied, or last processing that stopped rescored, result.finalized
  final --> final: score corrected or rescored, result.revised
  final --> pending_external_scoring: rescored with a version whose processing stops or whose range lets an external score go, result.revised
```

`GET /v1/attempts/<attempt>/result` returns the result as of its current revision:

```json
{ "id": "res_01m92qmjeefkqam8aff9fwv862", "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29", "candidate": "candidate-7f3a", "preview": false, "status": "final", "revision": 1, "reason": "completion", "change": null, "revised_at": "2026-12-05T09:12:51.918Z", "test_outcomes": { "SCORE": { "base": { "float": 1.0 } } }, "awaiting_scores": [], "unsettled_outcomes": [], "outcome_processing_stopped": false, "items": [ { "key": "I1", "item": "itm_01m92px12tetsrnqd61a3davm3", "delivered_version": 1, "scored_version": 1, "outcomes": { "SCORE": { "base": { "float": 1.0 } } }, "awaiting_scores": [], "unsettled_outcomes": [], "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } }, "template_values": {}, "comment": null, "num_attempts": 1, "duration": 42.5 } ], "unopened_items": { "I2": { "SCORE": { "base": { "float": 0.0 } } }, "I3": { "SCORE": { "base": { "float": 0.0 } } } }, "sections_cut_short": [], "annulled_items": [], "completed_at": "2026-12-05T09:12:51.918Z" }
```

| Member | Holds |
|---|---|
| `preview` | Whether the attempt is a [preview](attempts.md#preview-attempts) |
| `pnp_document` | The attempt's [PNP document](accommodations.md#returning-the-pnp-document), as the client sent it |
| `status` | `pending_external_scoring` while an item, or the test, awaits the score of an outcome it declares as externally scored, or its [processing stopped](#processing-that-stopped), and `final` otherwise |
| `revision` | The number of the current revision. The first is written at completion; each later change adds one, and none ever changes |
| `reason`, `revised_at` | Why the revision was made, and when: `completion` for the first, `external_score` and `external_score_corrected` for a [score](#external-scores), and `rescored` for the versions a [rescoring](deliveries.md#rescoring-a-delivery) scored it with, an item it left out, or processing that stopped |
| `change` | What the revision changed, null for the first, its `kind` naming what: `external_score`, with the `scorer`, the `explanation`, where they gave one, and the `scores`, each with the item's `key`, absent for an outcome of the test, the `outcome`, and the `value` as the outcome took it; or `rescoring`, with the `replacements` the item sessions were re-evaluated against, each an item and its version, and none for an item [annulled](deliveries.md#annulling-an-item) |
| `scored_test_version` | The version of the test whose scoring gave the test's outcomes: the delivered one, until a [rescoring](deliveries.md#rescoring-a-delivery) puts that of another in place |
| `test_outcomes` | The test's outcome variables, each in the JSON binding of QTI values |
| `awaiting_scores` | The test's outcomes declared externally scored that await their [score](#external-scores), in the order declared |
| `unsettled_outcomes` | The test's outcomes whose value rests on a score still awaited, of an item or of the test, in the order declared: those of `awaiting_scores`, and each that a rule of outcome processing reads from such a score, or from an item's outcome that counts one, or sets where one decides whether it does. An item's score is 0 until its scorer gives it, so a total that counts it is no result yet. An item whose [processing stopped](#processing-that-stopped) awaits its scores too, and where the test's outcome processing stopped, every outcome of the test does |
| `outcome_processing_stopped` | Whether the test's [outcome processing stopped](#processing-that-stopped) |
| `items` | Each item presented, in the order the test presents them: its `key`, as the [candidate endpoints](candidate.md) name it; the `item`; the `delivered_version`, which the candidate was shown, and the `scored_version`, whose processing gave the outcomes, which differ once a [rescoring](deliveries.md#rescoring-a-delivery) has replaced the item; `left_out`, only where the last rescoring of the item left it as it was, with the `version` it was rescored with and the [`reason`](deliveries.md#rescoring-a-delivery), `several_adaptive_attempts` or `other_values`; `stopped_processing`, only where its `template` or `response` [processing stopped](#processing-that-stopped); its outcome variables; `awaiting_scores`, those of them declared externally scored that await their [score](#external-scores), which tells an essay nobody has marked from one given 0; `unsettled_outcomes`, those whose value rests on such a score or on processing that stopped, as a `SCORE` that adds up what a scorer gives for content and for language; the candidate's responses; the values its template processing gave the attempt, of which a rescoring changes none the candidate was shown; the candidate's comment or null; `num_attempts`, QTI's `numAttempts`; and the time spent on it, in seconds. A file response carries the `id` of the [candidate file](#candidate-files) |
| `unopened_items` | The outcome variables of each item the attempt was given and its candidate never opened, by its `key`, as its processing leaves them without a response, so that a client can count every item given. An item that a pre-condition or a branch rule passed over is in neither, nor is one without a question that was never opened |
| `sections_cut_short` | The QTI identifier of each adaptive section a CAT engine failure cut short, in the order cut: the engine failed for the whole retry period, and the section ended with the items it had presented |
| `annulled_items` | The items [annulled](deliveries.md#annulling-an-item) whose highest score the candidate has, opened or not |
| `completed_at` | When the attempt completed: at the request that ended it, or at the end of its time or of its [delivery](deliveries.md#the-end-of-a-delivery) where that did, however late the kernel came to it |

An attempt that is not completed has no result, and the request is answered as not found.

## Processing that stopped

One run of an item's template or response processing, or of the test's outcome processing, may do a [bounded amount of work](../../crates/provatia-qti-runtime/README.md#limits), over a thousand times the most measured on the reference simulations, the conformance fixtures, and the public examples of 1EdTech. A run that would do more stops and sets nothing, so the outcomes are no score of the responses, and the result stays `pending_external_scoring`. [Annulling](deliveries.md#annulling-an-item) an item whose processing stopped scores it too:

| Stopped | The outcomes hold | What scores the attempt |
|---|---|---|
| The response processing of an item | The values they started with | A [rescoring](deliveries.md#rescoring-a-delivery) with a version of the item that does less |
| The template processing of an item, which the candidate was given with its template variables at their defaults | What response processing gave that item | The same, from the values the candidate was given |
| The test's outcome processing | The test's, the values they started with; the items', their scores | A [rescoring](deliveries.md#rescoring-a-delivery) with a version of the test that does less |

## Listing a delivery's results

`GET /v1/deliveries/<delivery>/results` lists the results of the delivery's completed attempts, oldest first, a page at a time ([pagination](conventions.md#pagination)), each as of its current revision, the results of a closed delivery included:

| Parameter | Lists |
|---|---|
| `candidate` | Only the results of this candidate's attempts |
| `attempts` | Only the results of these attempts, at most 100 identifiers separated by commas, so that a client reads those of a page of its own together, following `next_cursor` as in any list; an attempt of another delivery, or not completed, has none |
| `status` | Only results with this status, as `pending_external_scoring` for those without all their scores |

With `items=false`, each result comes without its `items` and `unopened_items`. They are nearly all of a result, so a client that needs only the test's outcomes reads its list far sooner without them.

The results of the start page's candidate in the delivery of the planets test:

```sh
api "$PROVATIA_URL/v1/deliveries/$delivery/results?candidate=candidate-7f3a" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" |
  jq '[.data[] | {attempt, candidate, status, revision, test_outcomes}]'
```

```json
[ { "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "candidate": "candidate-7f3a", "status": "final", "revision": 1, "test_outcomes": { "SCORE": { "base": { "float": 1.0 } } } } ]
```

## The answers of an attempt

`GET /v1/attempts/<attempt>/result/answers` returns each item a completed attempt was given, in the order of the numbers its candidate saw, for a client that explains a score. The answer holds the answer key of the items opened, whatever the review policy shows the candidate:

```sh
answered=$(api "$PROVATIA_URL/v1/deliveries/$delivery/results?candidate=candidate-7f3a" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --raw-output '.data[0].attempt')
api "$PROVATIA_URL/v1/attempts/$answered/result/answers" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" |
  jq '.answers[0] | {key, number, version, opened, correct, correct_responses}'
```

```json
{ "key": "I1", "number": 1, "version": 1, "opened": true, "correct": true, "correct_responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } } }
```

| Member | Holds |
|---|---|
| `number`, `last_number` | The number of the item's first question, and of its last where it holds several, as the item view states them; absent for an item without a question |
| `version` | The number of the item version that scored it or, of one not opened, would have |
| `opened` | Whether the candidate opened it: the result lists an item opened among its `items`, and any other among its `unopened_items` |
| `maximum_score` | The greatest value that version declares its `SCORE` normally takes, where it does |
| `correct` | Whether the answer is right: its `SCORE` is the greatest or, where none above 0 is declared, its responses match the correct ones; absent for an item without a correct response, for one annulled, and while its `SCORE` is awaited |
| `chosen_labels`, `correct_labels` | The labels of the choices chosen and of the right ones, as the candidate saw them, of an item opened whose only interaction is a choice with labels |
| `correct_responses` | The correct response of each response variable of an item opened, NULL where it has none |

An item that a pre-condition or a branch rule passed over is left out.

## An item in a role's view

`GET /v1/attempts/<attempt>/result/items/<item_key>?view=scorer` returns an item as the attempt presented it, with its choices in their order and the values drawn for it in their places, in the QTI view of `author`, `candidate`, `proctor`, `scorer`, `testConstructor`, or `tutor`:

| Member | Holds |
|---|---|
| `markup` | The item version the candidate was delivered, even after a rescoring replaced it, with the rubric blocks of the view, its asset URLs as in the [item view](candidate.md), and, in every view but `candidate`, its declarations, processing, and feedback |
| `responses` | The candidate's responses |
| `outcomes` | Those of the version that scored the item |
| `awaiting_scores` | The outcomes that await an external score |

## External scores

A client holding `results:score` supplies the scores one scorer gives outcomes declared externally scored, `human` or `externalMachine`, with `POST /v1/attempts/<attempt>/result/scores`:

```json
{
  "scorer": "rater-12",
  "scores": [
    { "key": "I1", "outcome": "CONTENT", "value": { "base": { "float": 4.0 } } },
    { "key": "I1", "outcome": "LANGUAGE", "value": { "base": { "float": 3.0 } } }
  ]
}
```

| Member | Holds |
|---|---|
| `scorer` | Who gave the scores: opaque to the kernel, of 1 to 255 characters |
| `explanation` | Why, in their words, of 1 to 2,000 characters; absent where they give none |
| `scores` | 1 to 100 scores, no two of one outcome. A client with more sends another request, which adds a revision |
| `key` | The key of the item, as the result names it; absent for an outcome of the test, such as a score computed over every candidate's attempt |
| `outcome` | The identifier of the outcome |
| `value` | Its score, of the outcome's cardinality and base type, finite and within its `normal-minimum` and `normal-maximum` where it is a number, from 0 for a `human` outcome with a `normal-maximum` alone; NULL only for an outcome of the test, which it settles with no value |

- The kernel takes all of them or none. A request with a score it refuses changes nothing, and is refused with `invalid_request`, naming the `key`, `outcome`, or `value` of each such score, as `/scores/1/value`.
- The responses of each item scored are processed again, unless it is adaptive, and then the test's outcomes: a rule that adds `CONTENT` and `LANGUAGE` to the score of a choice counts them, and an outcome holds its score whatever a rule sets ([INT-044](../../conformance/interpretations.md#int-044-a-response-rule-that-sets-an-externally-scored-outcome-or-reads-one), [INT-096](../../conformance/interpretations.md#int-096-a-test-outcome-scored-outside-outcome-processing)). The answer is the result as of the one revision that records the scores, whose `reason` is `external_score`, or `external_score_corrected` where one of the outcomes was scored before, and whose `change` names them.
- A request sent again with its [idempotency key](conventions.md#idempotency) adds no revision, and is answered with the result as it is.
- A request with `If-Match` is taken only on the revision its client read, and is refused with 412 and `precondition_failed` on a later one, so that it replaces no score the client has not seen. The tag is the `ETag` of a `GET` of the result, or of the answer to its last scores. Without `If-Match` the scores are taken on any revision.
- The [state diagram](#the-result-of-an-attempt) gives the event each revision records.

## A client that scores essays

A scoring tool finds the results awaiting a score, shows a scorer each essay with the scorer's rubric, and supplies the score the scorer gives. The test it scores has one extended text item, whose `SCORE` a person gives from 0 to 5, created in a root of its own:

```sh
scoring_root=$(api --request POST "$PROVATIA_URL/v1/roots" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --raw-output '.id')
cat >/tmp/provatia-essay.xml <<'EOF'
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay-red-planet" title="Red planet, essay" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="5"/>
  <qti-item-body>
    <qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Award a point for each cause named, up to 5.</p></qti-content-body></qti-rubric-block>
    <qti-extended-text-interaction response-identifier="RESPONSE">
      <qti-prompt>Why is Mars red?</qti-prompt>
    </qti-extended-text-interaction>
  </qti-item-body>
</qti-assessment-item>
EOF
cat >/tmp/provatia-essay-test.xml <<'EOF'
<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay-planets" title="Planets, essay">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="5"/>
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/essay.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>
    </qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>
EOF
api "$PROVATIA_URL/v1/content?root=$scoring_root&path=items/essay.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-essay.xml >/dev/null
essay_test=$(api "$PROVATIA_URL/v1/content?root=$scoring_root&path=test.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-essay-test.xml | jq --raw-output '.id')
essay_delivery=$(api "$PROVATIA_URL/v1/deliveries" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$essay_test\", \"test_version\": 1}" | jq --raw-output '.id')
```

A candidate answers the essay and ends the attempt, whose result then awaits its score:

```sh
started=$(api "$PROVATIA_URL/v1/deliveries/$essay_delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-7f3a"}')
essay_attempt=$(jq --raw-output '.attempt.id' <<<"$started")
essay_token=$(jq --raw-output '.candidate_session_token.token' <<<"$started")
api "$PROVATIA_URL/v1/attempts/$essay_attempt/item" --header "Authorization: Bearer $essay_token" >/dev/null
api "$PROVATIA_URL/v1/attempts/$essay_attempt/items/I1/responses" \
  --header "Authorization: Bearer $essay_token" \
  --json '{"save": "save-0001", "revision": 0, "responses": {"RESPONSE": {"base": {"string": "Iron oxide covers its surface."}}}}' >/dev/null
api --request POST "$PROVATIA_URL/v1/attempts/$essay_attempt/end" \
  --header "Authorization: Bearer $essay_token" >/dev/null
```

The tool lists the delivery's results that await a score, reads each item awaiting one in the `scorer` view, and supplies the score its scorer, `rater-12`, gives:

```sh
pending=$(api "$PROVATIA_URL/v1/deliveries/$essay_delivery/results?status=pending_external_scoring" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --raw-output '.data[] | .attempt + " " + .items[].key')
while read -r scored key; do
  shown=$(api "$PROVATIA_URL/v1/attempts/$scored/result/items/$key?view=scorer" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL")
  grep --quiet 'Award a point for each cause named' <<<"$(jq --raw-output '.markup' <<<"$shown")"
  jq '{key, responses, awaiting_scores}' <<<"$shown"
  scores=$(jq '{ scorer: "rater-12",
    scores: [.key as $key | .awaiting_scores[] | { key: $key, outcome: ., value: { base: { float: 4 } } }] }' <<<"$shown")
  api "$PROVATIA_URL/v1/attempts/$scored/result/scores" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json "$scores" |
    jq '{status, revision, reason, change, test_outcomes}'
done <<<"$pending"
```

```json
{ "key": "I1", "responses": { "RESPONSE": { "base": { "string": "Iron oxide covers its surface." } } }, "awaiting_scores": [ "SCORE" ] }
{ "status": "final", "revision": 2, "reason": "external_score", "change": { "kind": "external_score", "scorer": "rater-12", "scores": [ { "key": "I1", "outcome": "SCORE", "value": { "base": { "float": 4.0 } } } ] }, "test_outcomes": { "SCORE": { "base": { "float": 4.0 } } } }
```

The score was the only one missing, so its revision makes the result `final`. A score above the declared maximum is refused, and a score supplied again for the same outcome corrects it in a further revision, here on the result as it was read:

```sh
refused 422 invalid_request "$PROVATIA_URL/v1/attempts/$essay_attempt/result/scores" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"scorer": "rater-12", "scores": [{"key": "I1", "outcome": "SCORE", "value": {"base": {"float": 7}}}]}'
api "$PROVATIA_URL/v1/attempts/$essay_attempt/result/scores" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "If-Match: $(tag_of "$PROVATIA_URL/v1/attempts/$essay_attempt/result")" \
  --json '{"scorer": "rater-31", "scores": [{"key": "I1", "outcome": "SCORE", "value": {"base": {"float": 5}}}]}' |
  jq --exit-status '.status == "final" and .revision == 3 and .reason == "external_score_corrected"' >/dev/null
```

## Revisions

`GET /v1/attempts/<attempt>/result/revisions/<revision>` returns the result as of an earlier revision, numbered from 1 to the current `revision`, with its status and outcomes as they were then. A number the result has not reached is answered as not found. The essay's second revision still holds the score of 4 its correction replaced:

```sh
api "$PROVATIA_URL/v1/attempts/$essay_attempt/result/revisions/2" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" |
  jq --exit-status '.items[0].outcomes.SCORE.base.float == 4' >/dev/null
```

A [rescoring](deliveries.md#rescoring-a-delivery) of the delivery adds a revision with the reason `rescored` to each result that another version then scores, that has the points of an item annulled, or an item of which it leaves out, and none to the others.

## Candidate files

A client holding `results:read` downloads a file a candidate of its tenant uploaded as a response ([Candidate endpoints](candidate.md#uploading-a-file)):

```http
GET /v1/files/fil_01m92qm4c5f3nsz7q8vbe7x2kd
Authorization: Bearer pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_<64 hexadecimal digits>
```

The answer is a download, as the candidate's is: the media type the upload declared, `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff`, and `Content-Security-Policy: sandbox`.
