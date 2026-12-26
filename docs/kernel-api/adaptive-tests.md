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

## Credentials given anew

When an engine's owner replaces the secret, or the kernel's operator has [lost the key](../operating.md#losing-a-key) that seals it, a change of the delivery, open or closed, gives the credentials of all its engines anew. What failed with the earlier ones is sent again at once, so that an attempt that waits goes on:

```sh
change "$PROVATIA_URL/v1/deliveries/$adaptive_id" \
  --data "{\"cat_engine_credentials\": [{\"engine\": \"$engine\", \"client_id\": \"test-cat-client\", \"client_secret\": \"s3cr3t+key/9\", \"token_endpoint\": \"${engine}token\"}]}" \
  | jq --exit-status --arg engine "$engine" '.cat_engines == [$engine]' >/dev/null
```

## The end of the sections

When an attempt leaves an adaptive section, or is completed or erased inside one, the kernel ends its session on the engine. It ends each section on its engine once the delivery is closed and has no open attempt left, or is deleted:

```sh
api --request POST "$PROVATIA_URL/v1/attempts/$adaptive_attempt/termination" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "completed"' >/dev/null
api --request POST "$PROVATIA_URL/v1/deliveries/$adaptive_id/close" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "closed"' >/dev/null
```
