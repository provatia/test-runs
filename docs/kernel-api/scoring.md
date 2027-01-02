# Scoring essays

A scoring tool finds the results that await a score, shows a scorer each essay with the rubric, and supplies the score the scorer gives, with an API credential that holds `results:read` and `results:score`.

## An essay to score

The test has one extended text item, whose `SCORE` a person gives from 0 to 5, created in a root of its own:

```sh
scoring_root=$(api --request POST "$PROVATIA_URL/v1/roots" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --raw-output '.id')
cat >/tmp/provatia-essay.xml <<'EOF'
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="essay-mars" title="Life on Mars, essay" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="5"/>
  <qti-item-body>
    <qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Award a point for each thing named, up to 5.</p></qti-content-body></qti-rubric-block>
    <qti-extended-text-interaction response-identifier="RESPONSE">
      <qti-prompt>Name five things that make Mars hard to live on.</qti-prompt>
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
  --json '{"save": "save-0001", "revision": 0, "responses": {"RESPONSE": {"base": {"string": "The cold, the thin air, dust storms, and radiation."}}}}' >/dev/null
api --request POST "$PROVATIA_URL/v1/attempts/$essay_attempt/end" \
  --header "Authorization: Bearer $essay_token" >/dev/null
```

## The score

The `scorer` view holds an item as the candidate was given it, with the rubric of the version that scores it, which after a rescoring may be another. The tool lists the delivery's results that await a score, reads each item that awaits one in the `scorer` view, and supplies the score its scorer, `rater-12`, gives:

```sh
pending=$(api "$PROVATIA_URL/v1/deliveries/$essay_delivery/results?status=pending_external_scoring" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" |
  jq --raw-output '.data[] | .attempt + " " + (.items[] | select(.awaiting_scores != []).key)')
while read -r scored key; do
  shown=$(api "$PROVATIA_URL/v1/attempts/$scored/result/items/$key?view=scorer" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL")
  grep --quiet 'Award a point for each thing named' <<<"$(jq --raw-output '.markup' <<<"$shown")"
  jq '{key, responses, awaiting_scores}' <<<"$shown"
  scores=$(jq '{ scorer: "rater-12",
    scores: [.key as $key | .awaiting_scores[] | { key: $key, outcome: ., value: { base: { float: 4 } } }] }' <<<"$shown")
  api "$PROVATIA_URL/v1/attempts/$scored/result/scores" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json "$scores" |
    jq '{status, revision, reason, change, test_outcomes}'
done <<<"$pending"
```

```json
{ "key": "I1", "responses": { "RESPONSE": { "base": { "string": "The cold, the thin air, dust storms, and radiation." } } }, "awaiting_scores": [ "SCORE" ] }
{ "status": "final", "revision": 2, "reason": "external_score", "change": { "kind": "external_score", "scorer": "rater-12", "scores": [ { "key": "I1", "outcome": "SCORE", "value": { "base": { "float": 4.0 } } } ] }, "test_outcomes": { "SCORE": { "base": { "float": 4.0 } } } }
```

The score was the only one missing, so its revision makes the result `final`.

## Its correction

A score above the declared maximum is refused. One supplied again for the same outcome corrects it in a further revision, here on the result as it was read:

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

An earlier revision stays as it was, so the second still holds the score of 4:

```sh
api "$PROVATIA_URL/v1/attempts/$essay_attempt/result/revisions/2" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" |
  jq --exit-status '.items[0].outcomes.SCORE.base.float == 4' >/dev/null
```
