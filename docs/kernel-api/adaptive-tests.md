# Adaptive tests

A test whose sections a CAT engine selects is delivered with the credentials of each engine that its adaptive sections reference. The kernel alone calls the engines, [as its guide says](../kernel.md#cat-engines); a client and a candidate see their stages arrive.

## A delivery with its engine's credentials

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

## An attempt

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

While the engine fails, the attempt waits, and its trail holds each `cat_engine_failure`, until the engine answers or the kernel ends the section with the items presented, which the result then names in `sections_cut_short`.

## What an engine receives

An engine receives the PNP document of an attempt that has one, and the results of the items its section presented. It receives no identifier of the candidate or of the attempt, and nothing of an earlier attempt, so it may choose the same items for a candidate who starts again: a second attempt needs a test with other items.

## The last report

An attempt that leaves a section before its engine has ended it, since the candidate or a client ended the attempt, a time was over, the delivery ended, or the engine failed, may hold answers that the engine has not counted. The kernel then sends them in a last report, one more Submit Results, takes the outcomes that the engine answers, and gives nobody the items. An outcome of the test declared `externalMachine` that the engine has set awaits a score until then, and with it the result of a completed attempt, which the engine's answer revises with the reason `last_report`. The result of a test that declares no such outcome is `final` at once.

| When a last report | The kernel |
|---|---|
| Fails | Sends it again after 1 second, then after twice the previous wait, up to 15 minutes, while the attempt goes on with what follows the section |
| Has failed for 7 days, or been refused by the engine for 10 minutes, with 400 or 404 and no other failure between | Gives it up; a client can still give the score |
| Holds an answer that the kernel could not read as the attempt ended | Sends none, since the engine would count that nothing was answered; a client can still give the score. One written before then is sent until a rescoring reaches the attempt |
| Is of an attempt erased, or of a delivery deleted | Sends it no more |

## A rescoring

A rescoring asks no engine for anything. Where it gives an item other outcomes than its engine counted, the outcomes of the test that the engine set stay, and the result names them in `outdated_outcomes`. Whoever runs the engine computes them again, and a client [gives each](scoring.md#the-score), the same value included. A last report that the kernel still owes tells the engine the corrected outcomes.

## Credentials given anew

When an engine's owner replaces the secret, or the kernel's operator has [lost the key](../operating.md#losing-a-key) that seals it, a change of the delivery, open or closed, gives the credentials of all its engines anew. What failed with the earlier ones is sent again at once, so that an attempt that waits goes on:

```sh
change "$PROVATIA_URL/v1/deliveries/$adaptive_id" \
  --data "{\"cat_engine_credentials\": [{\"engine\": \"$engine\", \"client_id\": \"test-cat-client\", \"client_secret\": \"s3cr3t+key/9\", \"token_endpoint\": \"${engine}token\"}]}" \
  | jq --exit-status --arg engine "$engine" '.cat_engines == [$engine]' >/dev/null
```

## The end of the sections

Once an attempt has left an adaptive section and owes no last report of it, or is erased, the kernel ends its session on the engine, unless the engine has ended it. It ends each section on its engine once the delivery is closed, has no open attempt left, and owes no last report, or is deleted:

```sh
api --request POST "$PROVATIA_URL/v1/attempts/$adaptive_attempt/termination" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "completed"' >/dev/null
api --request POST "$PROVATIA_URL/v1/deliveries/$adaptive_id/close" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "closed"' >/dev/null
```
