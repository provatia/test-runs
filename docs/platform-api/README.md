# API guide of the assessment platform

The assessment platform's HTTP API, for clients: the staff interface, the candidate pages, and any other client of an organisation's staff or candidates. This page holds an examination from importing its content to a candidate reading the released result.

| Page | Covers |
|---|---|
| [Conventions](conventions.md) | Paths, staff sessions and the other secrets, the requests of another origin, roles and scopes, identifiers, representation, idempotency, errors, and the OpenAPI description |
| [Audit trail](audit.md) | Reading the audit trail, limited to an actor, an action, a resource, and a range of time |
| [Events](events.md) | Reading the event log, in the order its events were recorded, after a position |
| [Marking by a program](marking.md) | Scoring the spoken answers or the essays of an examination with a program of the organisation, and leaving to a person what it cannot score |
| [Selling a tryout](selling.md) | Entering each buyer from a shop's own system, handing them their link, and taking a sale back |
| [Taking data out](data-export.md) | Everything held of one candidate, or of a whole organisation before it is removed, and how many responses each marker marked |

The reference is the OpenAPI description, [`openapi.json`](openapi.json): what each operation takes, answers, and refuses, and what each value means. Swagger UI shows it at `http://127.0.0.1:8000` while `docker run --rm --publish 127.0.0.1:8000:8080 --env SWAGGER_JSON=/api/openapi.json --volume "$PWD/docs/platform-api:/api:ro" swaggerapi/swagger-ui` runs at the root of the repository.

## An examination from import to result

```mermaid
sequenceDiagram
  participant staff as Staff client, with a staff session
  participant candidate as Candidate client, with an entry token
  participant platform as Assessment platform
  participant kernel as Kernel
  staff->>platform: POST /v1/packages
  staff->>platform: POST /v1/candidate-records
  staff->>platform: POST /v1/examinations, then /entries and /publication
  staff->>platform: GET /v1/examinations/{examination}/access-codes
  candidate->>platform: POST /v1/entry, with the access code
  staff->>platform: POST /v1/examinations/{examination}/entries/{entry}/admission
  candidate->>platform: POST /v1/entry/attempts, as the candidate presses Start
  candidate->>kernel: the attempt, through the kernel's candidate endpoints
  kernel-->>platform: attempt.completed, from the event log
  staff->>platform: POST /v1/examinations/{examination}/items/ESSAY/next-response, then POST /v1/responses/{response}/marks
  staff->>platform: POST /v1/examinations/{examination}/close, then /release
  candidate->>platform: GET /v1/entry/results
```

Every shell block of these pages runs as written, in one shell, this page first and the others in the order of their file names, each using what those before it created, as CI runs them: `pnpm test-with-kernel node scripts/test-platform-api-guide.ts` does it, the platform and its administrator included, with the files the pages write as `/tmp/provatia-*` in a directory of its run, so that runs at once keep them apart, and it fails when a block prints other than the output shown after it, or prints where none is shown; identifiers, times, codes, entry numbers, and durations stand for any of their kind, since each run makes new ones. They need `curl` 7.82 or later, `jq`, `zip`, and Node.js, which stands in for the administrator's authenticator app; the program that writes the content of [Marking by a program](marking.md), which `cargo build --package provatia-programmes` builds; a kernel at `PROVATIA_URL`; and the assessment platform at `PROVATIA_PLATFORM_URL`, bound to the kernel's tenant through an API credential, whose operator created the administrator Rina Halim, `rina@example.org`, and gave the invitation link the command printed in `PROVATIA_INVITATION_LINK` ([The first organisation](../installing.md#the-first-organisation)).

Three helpers send the requests, with the options of `curl_options`, which give up on a connection after 10 seconds and on a request after 2 minutes, covering the longest wait of 55 seconds and a package import. `api` stops the walk-through at the first refusal, showing the problem the platform answered with:

```sh
curl_options=(--silent --show-error --connect-timeout 10 --max-time 120)
api() {
  curl "${curl_options[@]}" --fail-with-body "$@"
}
```

`refused` sends a request the platform is to refuse, and stops the walk-through unless the answer has the status and the problem code given first:

```sh
refused() {
  local status=$1 code=$2
  shift 2
  local answer
  answer=$(curl "${curl_options[@]}" --write-out '\n%{http_code}' "$@")
  test "${answer##*$'\n'}" = "$status" && jq --exit-status --arg code "$code" '.code == $code' <<<"${answer%$'\n'*}" >/dev/null
}
```

`staff` sends `api`'s request with the staff session's cookie and, since a staff request that changes something must come from the platform's own origin, its `Origin` header:

```sh
staff() {
  api --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" "$@"
}
```

`at` prints the time so many seconds from now, or before now where they are negative:

```sh
at() { jq --null-input --raw-output "now + $1 | floor | todate"; }
```

### Enrol and sign in

The administrator sets a password with the invitation link, whose fragment is the secret the link's requests carry as a bearer token, enrols in two-step verification, and confirms the enrolment with the code their authenticator app shows for the key disclosed, which signs them in and sets the staff session's cookie:

```sh
link=${PROVATIA_INVITATION_LINK#*#}
api "$PROVATIA_PLATFORM_URL/v1/sign-in-link/password" --header "Authorization: Bearer $link" \
  --json '{"password": "lima belas huruf saja"}'
enrollment=$(api --request POST "$PROVATIA_PLATFORM_URL/v1/sign-in-link/enrollment" --header "Authorization: Bearer $link")
key=$(jq --raw-output '.secret' <<<"$enrollment")
session=$(api --dump-header - --output /dev/null "$PROVATIA_PLATFORM_URL/v1/sign-in-link/enrollment/confirmation" \
  --header "Authorization: Bearer $link" \
  --json "{\"code\": \"$(node scripts/lib/authenticator-code.ts "$key")\"}" \
  | tr -d '\r' | sed -n 's/^set-cookie: __Host-provatia-staff-session=\([^;]*\).*/\1/Ip')
staff "$PROVATIA_PLATFORM_URL/v1/me" | jq '{display_name, roles}'
```

```json
{ "display_name": "Rina Halim", "roles": ["administrator"] }
```

### Prepare the examination

The examination package, `content/examination`, holds a test of four items, one of them an essay a marker scores. Packed as a ZIP archive, it is imported into the organisation's item bank:

```sh
(cd content/examination && rm -f /tmp/provatia-examination.zip && zip -q -r /tmp/provatia-examination.zip .)
imported=$(staff "$PROVATIA_PLATFORM_URL/v1/packages" --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-examination.zip)
test=$(jq --raw-output '.content[] | select(.kind == "test") | .id' <<<"$imported")
test_version=$(jq '.content[] | select(.kind == "test") | .version' <<<"$imported")
```

A package with a question that differs from the one here of the same QTI identifier is refused with 409 and `qti_identifier_in_use`, until the request says that it holds new versions, with `new_versions=true`, or keeps its content apart, with `identifier_prefix`, [as the kernel takes them](../kernel-api/README.md#import-a-content-package).

The candidate is registered, and the examination created as a draft, open from now for two hours, its candidates reading their score once it is released, and the candidate entered:

```sh
record=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --json '{"name": "Ani Wulandari", "reference": "2027-0041"}' | jq --raw-output '.id')
examination=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
  \"title\": \"Mars\", \"test\": \"$test\", \"test_version\": $test_version,
  \"opens_at\": \"$(at 0)\", \"closes_at\": \"$(at 7200)\",
  \"attempt_limit\": 1, \"candidates_read\": \"score\"}" | jq --raw-output '.id')
entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/entries" \
  --json "{\"candidate_records\": [\"$record\"]}" | jq --raw-output '.added[0].id')
```

Publishing creates the examination's delivery in the kernel and gives the entry its access code, which the invigilator hands to the candidate:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/publication" | jq '{state}'
access_code=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/access-codes" \
  | jq --raw-output '.data[0].access_code')
```

```json
{ "state": "published" }
```

### Hold the examination

The candidate enters with the access code, which gives an entry token, and waits:

```sh
entered=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$access_code\"}")
entry_token=$(jq --raw-output '.entry_token' <<<"$entered")
jq '.candidate_entry | {state, name, reference, examination_title}' <<<"$entered"
```

```json
{ "state": "waiting", "name": "Ani Wulandari", "reference": "2027-0041", "examination_title": "Mars" }
```

An invigilator admits the entry, and the candidate starts the attempt, which the kernel starts then, with a candidate session token of it:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/entries/$entry/admission" | jq '{state}'
access=$(api --request POST "$PROVATIA_PLATFORM_URL/v1/entry/attempts" \
  --header "Authorization: Bearer $entry_token")
kernel=$(jq --raw-output '.kernel_url | rtrimstr("/")' <<<"$access")
attempt=$(jq --raw-output '.attempt' <<<"$access")
candidate_token=$(jq --raw-output '.candidate_session_token' <<<"$access")
```

```json
{ "state": "admitted" }
```

The candidate's player answers through the kernel's [candidate endpoints](../kernel-api/candidate.md): it moves to the essay, saves the candidate's text, and ends the attempt:

```sh
first=$(api "$kernel/v1/attempts/$attempt/item" --header "Authorization: Bearer $candidate_token" | jq --raw-output '.item')
api "$kernel/v1/attempts/$attempt/moves" --header "Authorization: Bearer $candidate_token" \
  --json "{\"save\": \"move-1\", \"from\": \"$first\", \"move\": \"item\", \"item\": \"ESSAY\"}" >/dev/null
revision=$(api "$kernel/v1/attempts/$attempt/item" --header "Authorization: Bearer $candidate_token" | jq '.revision')
api "$kernel/v1/attempts/$attempt/items/ESSAY/responses" --header "Authorization: Bearer $candidate_token" \
  --json "{\"save\": \"essay-1\", \"revision\": $revision, \"responses\": {\"RESPONSE\": {\"base\": {\"string\": \"Iron oxide in its dust\"}}}}" >/dev/null
api --request POST "$kernel/v1/attempts/$attempt/end" --header "Authorization: Bearer $candidate_token" >/dev/null
```

The assessment platform learns of the completion from the kernel's event log, and the candidate's waiting request answers once the entry is `completed`:

```sh
api "$PROVATIA_PLATFORM_URL/v1/entry?seen=admitted&wait=55" --header "Authorization: Bearer $entry_token" \
  | jq --exit-status '.state == "completed"' >/dev/null
```

### Mark, close, and release

A marker takes the essay's response, which shows no candidate, and records the mark, which settles it and supplies the score to the kernel:

```sh
taken=$(staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/items/ESSAY/next-response")
jq '{responses, outcomes}' <<<"$taken"
staff "$PROVATIA_PLATFORM_URL/v1/responses/$(jq --raw-output '.id' <<<"$taken")/marks" \
  --json '{"values": {"SCORE": 4}}' >/dev/null
```

```json
{
  "responses": { "RESPONSE": { "base": { "string": "Iron oxide in its dust" } } },
  "outcomes": [{ "identifier": "SCORE", "base_type": "float", "minimum": 0.0, "maximum": 5.0 }]
}
```

The examination is closed, and its results, final once the essay is marked, released:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/close" | jq '{state}'
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/release" \
  | jq --exit-status '(.released | length) == 1 and .not_released == []'
```

```json
{ "state": "closed" }
true
```

The candidate enters with the access code again, and reads their result:

```sh
entry_token=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$access_code\"}" | jq --raw-output '.entry_token')
api "$PROVATIA_PLATFORM_URL/v1/entry/results" --header "Authorization: Bearer $entry_token" \
  | jq --exit-status '.results[0].outcomes[0].value.base.float == 4' >/dev/null
```
