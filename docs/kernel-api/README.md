# API guide

The kernel's HTTP API, for clients: launch tools, authoring tools, proctoring tools, learning platforms, and players. This page walks through an attempt from importing content to reading the result.

| Page | Covers |
|---|---|
| [Conventions](conventions.md) | Paths, secrets and scopes, identifiers, representation, pagination, idempotency, errors, and the OpenAPI description |
| [Assets](assets.md) | Asset URLs that candidates' browsers load |
| [Candidate endpoints](candidate.md) | What a candidate's player does during an attempt |
| [Adaptive tests](adaptive-tests.md) | Delivering a test whose sections a CAT engine selects, an attempt of it, and the engine's credentials given anew |
| [Scoring essays](scoring.md) | A tool that finds the results awaiting a score, shows each essay with its rubric, and supplies and corrects its score |
| [Events](events.md) | The ordered log of what changed |

The reference for every operation, its members, and its refusals is the OpenAPI description, [`openapi.json`](openapi.json), which Swagger UI shows at `http://127.0.0.1:8000` while `docker run --rm --publish 127.0.0.1:8000:8080 --env SWAGGER_JSON=/api/openapi.json --volume "$PWD/docs/kernel-api:/api:ro" swaggerapi/swagger-ui` runs at the root of the repository.

## An attempt from import to result

```mermaid
sequenceDiagram
  participant client as Client, with an API credential
  participant player as Player, with a candidate session token
  participant kernel as Kernel
  client->>kernel: POST /v1/packages
  client->>kernel: POST /v1/deliveries
  client->>kernel: POST /v1/deliveries/{delivery}/attempts
  kernel-->>client: the attempt and a candidate session token
  client-->>player: the candidate session token
  player->>kernel: GET /v1/attempts/{attempt}/item
  player->>kernel: POST /v1/attempts/{attempt}/items/I1/responses
  player->>kernel: POST /v1/attempts/{attempt}/items/I1/submission
  player->>kernel: POST /v1/attempts/{attempt}/end
  client->>kernel: GET /v1/attempts/{attempt}/result
```

Every shell block of these pages runs as written, in order, in one shell, as CI runs them: `pnpm test-with-kernel node scripts/test-kernel-api-guide.ts` does it, with the files the pages write as `/tmp/provatia-*` in a directory of its run, so that runs at once keep them apart, and it fails when a block prints other than the output shown after it, or prints where none is shown; identifiers, times, and codes stand for any of their kind, since each run makes new ones. They need `curl` 7.82 or later, `jq`, and `zip`, and what `pnpm test-with-kernel bash` opens a shell with, to try them by hand: a running kernel at `PROVATIA_URL` that holds a CAT engine credential key and may call the test CAT engine at `PROVATIA_TEST_CAT_ENGINE_URL`, and in `PROVATIA_CREDENTIAL` an API credential with every scope, for a tenant that holds no content, since the pages create content with fixed QTI identifiers.

Two helpers send requests with the options of `curl_options`, which give up on a connection after 10 seconds and on a request after 2 minutes, covering the longest wait of 55 seconds and a package import. The first stops the walk-through at the first refusal, showing the problem the kernel answered with:

```sh
curl_options=(--silent --show-error --connect-timeout 10 --max-time 120)
api() {
  curl "${curl_options[@]}" --fail-with-body "$@"
}
```

The second sends a request that the kernel is to refuse, and stops the walk-through unless the answer has the status and the problem code given first:

```sh
refused() {
  local status=$1 code=$2
  shift 2
  local answer
  answer=$(curl "${curl_options[@]}" --write-out '\n%{http_code}' "$@")
  test "${answer##*$'\n'}" = "$status" && jq --exit-status --arg code "$code" '.code == $code' <<<"${answer%$'\n'*}" >/dev/null
}
```

`tag_of` reads a resource's `ETag`, and `change` sends a merge patch with that tag as `If-Match`, read just before ([Changes](conventions.md#changes)):

```sh
tag_of() {
  api --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --dump-header - --output /dev/null "$1" \
    | tr -d '\r' | sed -n 's/^etag: //Ip'
}
change() {
  local url=$1
  shift
  api --request PATCH "$url" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
    --header "Content-Type: application/merge-patch+json" --header "If-Match: $(tag_of "$url")" "$@"
}
```

### Import a content package

The repository's planets package holds one test of three choice items, with their images and stylesheet. Packed as a ZIP archive, it is imported in one request:

```sh
(cd content/planets && rm -f /tmp/provatia-planets.zip && zip -q -r /tmp/provatia-planets.zip .)
import=$(api "$PROVATIA_URL/v1/packages" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-planets.zip)
test_id=$(jq --raw-output '.tests[0].id' <<<"$import")
jq '{root, tests: [.tests[] | {id, title, items}], items: [.items[] | .path], assets: [.assets[] | .path]}' <<<"$import"
```

```json
{ "root": "rot_01m92px12qfcma3avvey6jgs5a", "tests": [ { "id": "tst_01m92px12tetsrnqd61a3dtst1", "title": "Planets", "items": [ { "reference": "I1", "item": "itm_01m92px12tetsrnqd61a3davm1", "version": 1 }, { "reference": "I2", "item": "itm_01m92px12tetsrnqd61a3davm2", "version": 1 }, { "reference": "I3", "item": "itm_01m92px12tetsrnqd61a3davm3", "version": 1 } ] } ], "items": ["items/item-1.xml", "items/item-2.xml", "items/item-3.xml"], "assets": ["images/mars.png", "images/starfield.png", "styles/planets.css"] }
```

The answer names the root that holds the package, the test with the item version it pins for each reference, the items, and the assets.

A later package may hold documents whose QTI identifiers the tenant has: a corrected version of this one, or one of another author, who also began with `q1`. The kernel cannot tell which, so it refuses a package with a document that differs from the content here with 409 and `qti_identifier_in_use`, lists both in `identifiers_in_use`, and stores nothing. Send it again with what you know:

| The package holds | Query |
|---|---|
| New versions of the content here | `?new_versions=true` |
| Other content | `?identifier_prefix=physics-`, which goes before each identifier in the documents stored |
| New versions of what was imported with that prefix | `?identifier_prefix=physics-&new_versions=true` |

A test that names a section document by the document's own identifier, and not by that of its reference, takes no prefix: the kernel refuses it with `invalid_content`, naming the place.

### Deliver the test

A delivery makes the test version available to candidates:

```sh
delivery=$(api "$PROVATIA_URL/v1/deliveries" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$test_id\", \"test_version\": 1}" | jq --raw-output '.id')
```

### Start an attempt

A launch tool starts an attempt for a candidate, named by an identifier of the tool's own, and hands the candidate session token to the candidate's player:

```sh
started=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-7f3a"}')
attempt=$(jq --raw-output '.attempt.id' <<<"$started")
token=$(jq --raw-output '.candidate_session_token.token' <<<"$started")
```

### Answer as the candidate

The player retrieves the current item, which presents it:

```sh
item=$(api "$PROVATIA_URL/v1/attempts/$attempt/item" --header "Authorization: Bearer $token")
jq '{item, revision, moves}' <<<"$item"
```

```json
{ "item": "I1", "revision": 0, "moves": { "next": true, "previous": false, "items": ["I1", "I2", "I3"], "first_number": 1, "answered": [], "chosen_labels": {}, "without_interaction": [], "closed_unanswered": [], "end_test_part": false, "end_test": true, "next_submits": false, "next_needs_response": false, "next_ends_test": false } }
```

The candidate chooses Mars, `ChoiceB`. The save states the revision it is based on and an identifier of the player's choosing:

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/items/I1/responses" \
  --header "Authorization: Bearer $token" \
  --json '{"save": "save-0001", "revision": 0, "responses": {"RESPONSE": {"base": {"identifier": "ChoiceB"}}}}' >/dev/null
```

The candidate submits the item, which scores it, and then ends the attempt:

```sh
api "$PROVATIA_URL/v1/attempts/$attempt/items/I1/submission" \
  --header "Authorization: Bearer $token" \
  --json '{"save": "submission-0001", "revision": 1}' >/dev/null
api --request POST "$PROVATIA_URL/v1/attempts/$attempt/end" --header "Authorization: Bearer $token" >/dev/null
```

### Read the result

The attempt's result holds the test's outcomes and each presented item's outcomes and responses:

```sh
result=$(api "$PROVATIA_URL/v1/attempts/$attempt/result" --header "Authorization: Bearer $PROVATIA_CREDENTIAL")
jq '{status, test_outcomes, items: [.items[] | {key, outcomes, responses}]}' <<<"$result"
```

```json
{ "status": "final", "test_outcomes": { "SCORE": { "base": { "float": 1.0 } } }, "items": [ { "key": "I1", "outcomes": { "SCORE": { "base": { "float": 1.0 } } }, "responses": { "RESPONSE": { "base": { "identifier": "ChoiceB" } } } } ] }
```

The result is `final`: the planets test is fully machine-scored. Its `SCORE` is 1, for the one item answered, and a client that follows the [event log](events.md) learns of it from `result.finalized`.
