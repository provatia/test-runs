# API guide of the assessment platform

The assessment platform's HTTP API, for clients: the staff interface, the candidate pages, and any other client of an organisation's staff or candidates. This page holds an examination from importing its content to a candidate reading the released result.

| Page | Covers |
|---|---|
| [Conventions](conventions.md) | Paths, staff sessions and the other secrets, the requests of another origin, roles and scopes, identifiers, representation, idempotency, errors, and the OpenAPI description |
| [Staff](staff.md) | The sign-in link: setting a password and enrolling in two-step verification; signing in and out; one's own staff member, locale, password, and staff sessions; confirming who one is; the staff members an administrator creates, lists, changes, resets, deactivates, and activates, and whose name an administrator removes once they left |
| [Item bank](item-bank.md) | Importing content packages, listing content, reading a content version and its description, assembling a test and revising it, exchanging the questions of another, listing tests for an examination, the test templates and the tests made from them, previewing content, exporting it, and deleting it |
| [Audit trail](audit.md) | Reading the audit trail, limited to an actor, an action, a resource, and a range of time |
| [Events](events.md) | Reading the event log, in the order its events were recorded, after a position |
| [Candidates](candidates.md) | Creating, changing, reading, listing, importing, and erasing candidate records, their groups, and their photos, which an administrator turns on |
| [Examinations](examinations.md) | Creating, reading, and listing examinations, entering candidates, publishing, disclosing and replacing access codes, changing, closing, and deleting, at a request or by a retention |
| [Admission](admission.md) | Entering with an access code, the entry token, waiting for admission, admitting entries, the candidate's start of the attempt, and the candidate session token of an admitted entry |
| [Invigilation](invigilation.md) | Observing the attempts of an examination, suspending, resuming, and terminating them, granting them time, recording and listing incidents, and the record of an entry |
| [Marking](marking.md) | The examinations to mark and their progress, taking, reading, and returning a response, recording a mark, adjudicating two marks, reading the marks of a response, and correcting a score |
| [Platform credentials](platform-credentials.md) | Issuing, listing, retrieving, and revoking the credentials a client of the organisation sends to the staff endpoints, and acting with one |
| [Results](results.md) | The results of an examination, of a candidate record, and of an attempt, their export, rescoring an examination, the release, the score board, score reports and their keys, and what a candidate reads and reviews |
| [Taking data out](data-export.md) | Everything held of one candidate, or of a whole organisation before it is removed, and how many responses each marker marked |

The OpenAPI description, [`openapi.json`](openapi.json), lists every endpoint, parameter, and response.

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

Every shell block of these pages runs as written, in one shell, this page first and the others in the order of their file names, each using what those before it created, as CI runs them: `pnpm test-with-kernel node scripts/test-platform-api-guide.ts` does it, the platform and its administrator included, with the files the pages write as `/tmp/provatia-*` in a directory of its run, so that runs at once keep them apart, and it fails when a block prints other than the output shown after it, or prints where none is shown; identifiers, times, codes, entry numbers, and durations stand for any of their kind, since each run makes new ones. They need `curl`, `jq`, `zip`, and Node.js, which stands in for the administrator's authenticator app; the program that writes the content of [Marking](marking.md), which `cargo build --package provatia-programmes` builds; a kernel at `PROVATIA_URL`; and the assessment platform at `PROVATIA_PLATFORM_URL`, bound to the kernel's tenant through an API credential, whose operator created the administrator Rina Halim, `rina@example.org`, and gave the invitation link the command printed in `PROVATIA_INVITATION_LINK` ([Assessment platform](../platform.md#creating-the-first-administrator)).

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

`tag_of` reads the `ETag` of a resource, and `change` sends a change by merge patch made on the resource as it is read now, as [Changes](conventions.md#changes) asks:

```sh
tag_of() {
  staff --dump-header - --output /dev/null "$1" | tr -d '\r' | sed -n 's/^etag: //Ip'
}
change() {
  local url=$1
  shift
  staff --request PATCH "$url" --header "Content-Type: application/merge-patch+json" \
    --header "If-Match: $(tag_of "$url")" "$@"
}
```

### Enrol and sign in

The administrator sets a password with the invitation link, whose fragment is the secret the link's requests carry as a bearer token, enrols in two-step verification, and confirms the enrolment with the code their authenticator app shows for the key disclosed:

```sh
link=${PROVATIA_INVITATION_LINK#*#}
api "$PROVATIA_PLATFORM_URL/v1/sign-in-link/password" --header "Authorization: Bearer $link" \
  --json '{"password": "lima belas huruf saja"}'
enrollment=$(api --request POST "$PROVATIA_PLATFORM_URL/v1/sign-in-link/enrollment" --header "Authorization: Bearer $link")
key=$(jq --raw-output '.secret' <<<"$enrollment")
api "$PROVATIA_PLATFORM_URL/v1/sign-in-link/enrollment/confirmation" --header "Authorization: Bearer $link" \
  --json "{\"code\": \"$(node scripts/lib/authenticator-code.ts "$key")\"}"
```

The sign-in takes the code of the next time step, since a code is accepted once, and sets the staff session's cookie:

```sh
session=$(api --dump-header - --output /dev/null "$PROVATIA_PLATFORM_URL/v1/sign-in" \
  --json "{\"email_address\": \"rina@example.org\", \"password\": \"lima belas huruf saja\", \"code\": \"$(node scripts/lib/authenticator-code.ts "$key" --next)\"}" \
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

The candidate is registered, and the examination created as a draft, open from now for two hours, its candidates reading their score once it is released, and the candidate entered:

```sh
record=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --json '{"name": "Ani Wulandari", "reference": "2027-0041"}' | jq --raw-output '.id')
examination=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
  \"title\": \"Mars\", \"test\": \"$test\", \"test_version\": $test_version,
  \"opens_at\": \"$(jq --null-input --raw-output 'now | floor | todate')\",
  \"closes_at\": \"$(jq --null-input --raw-output 'now + 7200 | floor | todate')\",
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
  --json '{"values": {"SCORE": 4}}' | jq '{settled}'
```

```json
{
  "responses": { "RESPONSE": { "base": { "string": "Iron oxide in its dust" } } },
  "outcomes": [{ "identifier": "SCORE", "base_type": "float", "minimum": 0.0, "maximum": 5.0 }]
}
{ "settled": true }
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

### Other examinations

The other pages hold examinations of their own with two helpers, which make the requests above. `held` creates the examination titled by its first argument, open from now for two hours, whose candidates read their score, with 1 marker or the [marking settings](marking.md#the-marking-settings) of the variable `marking`, admitted by an invigilator or as the variable `admitted_by` says, enters the candidate records that follow, publishes it, and prints its identifier:

```sh
held() {
  local title=$1 records settings=${marking:-'{"markers": 1}'} admitted=${admitted_by:-invigilator}
  shift
  records=$(printf '%s\n' "$@" | jq --raw-input . | jq --slurp --compact-output .)
  local created
  created=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
    \"title\": \"$title\", \"test\": \"$test\", \"test_version\": $test_version,
    \"opens_at\": \"$(jq --null-input --raw-output 'now | floor | todate')\",
    \"closes_at\": \"$(jq --null-input --raw-output 'now + 7200 | floor | todate')\",
    \"attempt_limit\": 1, \"marking\": $settings, \"candidates_read\": \"score\",
    \"admitted_by\": \"$admitted\"}" | jq --raw-output '.id')
  staff "$PROVATIA_PLATFORM_URL/v1/examinations/$created/entries" --json "{\"candidate_records\": $records}" >/dev/null
  staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$created/publication" >/dev/null
  echo "$created"
}
```

`sit` starts the attempt of the admitted entry whose entry token it is given, or takes the one open, writes the essay, ends the attempt, and waits until the platform has made the entry `completed`:

```sh
sit() {
  local access kernel attempt token first revision
  access=$(api --request POST "$PROVATIA_PLATFORM_URL/v1/entry/attempts" --header "Authorization: Bearer $1")
  kernel=$(jq --raw-output '.kernel_url | rtrimstr("/")' <<<"$access")
  attempt=$(jq --raw-output '.attempt' <<<"$access")
  token=$(jq --raw-output '.candidate_session_token' <<<"$access")
  first=$(api "$kernel/v1/attempts/$attempt/item" --header "Authorization: Bearer $token" | jq --raw-output '.item')
  api "$kernel/v1/attempts/$attempt/moves" --header "Authorization: Bearer $token" \
    --json "{\"save\": \"move-1\", \"from\": \"$first\", \"move\": \"item\", \"item\": \"ESSAY\"}" >/dev/null
  revision=$(api "$kernel/v1/attempts/$attempt/item" --header "Authorization: Bearer $token" | jq '.revision')
  api "$kernel/v1/attempts/$attempt/items/ESSAY/responses" --header "Authorization: Bearer $token" \
    --json "{\"save\": \"essay-1\", \"revision\": $revision, \"responses\": {\"RESPONSE\": {\"base\": {\"string\": \"Iron oxide in its dust\"}}}}" >/dev/null
  api --request POST "$kernel/v1/attempts/$attempt/end" --header "Authorization: Bearer $token" >/dev/null
  api "$PROVATIA_PLATFORM_URL/v1/entry?seen=admitted&wait=55" --header "Authorization: Bearer $1" \
    | jq --exit-status '.state == "completed"' >/dev/null
}
```
