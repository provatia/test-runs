# Admission

How a candidate enters an examination with an access code and waits, how an invigilator admits them, and how the candidate starts the attempt, which the player then takes, as `specs/platform/admission` requires.

```mermaid
stateDiagram-v2
  [*] --> absent: added
  absent --> waiting: the access code entered
  absent --> admitted: the access code entered, where the examination admits automatically
  waiting --> admitted: an admission; the candidate then starts the attempt, or goes on with the one open
  admitted --> waiting: the access code entered again, as on another computer
  admitted --> completed: the kernel completes the attempt
  waiting --> completed: the kernel completes the attempt
  completed --> waiting: the access code entered, attempts left
  waiting --> refused: a refusal, the end of admission, or the close, before any attempt
  refused --> waiting: the access code entered
  admitted --> absent: the end of admission, the close, or another access code, before any attempt
  waiting --> absent: another access code, before any attempt
  waiting --> admitted: a refusal, the attempt open
  waiting --> completed: a refusal, the end of admission, the close, or another access code, after an attempt
  admitted --> completed: the end of admission, the close, or another access code, after an attempt
  absent --> withdrawn
  refused --> withdrawn
  admitted --> withdrawn: before the start, or by a move, which completes the attempt
  completed --> withdrawn
  withdrawn --> absent: a reinstatement, before any attempt
  withdrawn --> completed: a reinstatement, after an attempt
```

The examination of this page enters two candidates, Ani Wulandari and Budi Santoso:

```sh
budi=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --json '{"name": "Budi Santoso", "reference": "2027-0042"}' | jq --raw-output '.id')
sitting=$(held "Mars, second sitting" "$record" "$budi")
codes=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/access-codes")
ani_code=$(jq --raw-output '.data[] | select(.reference == "2027-0041") | .access_code' <<<"$codes")
budi_code=$(jq --raw-output '.data[] | select(.reference == "2027-0042") | .access_code' <<<"$codes")
```

## Entry by access code

A candidate's browser enters with `POST /v1/entry` and the member `access_code`, with no secret. The code is read as the candidate types it, without regard to case, spaces, or hyphens, with `I` and `L` as `1` and `O` as `0`. The answer, with 201, holds an entry token and the entry: its state, the examination's state and who admits its entries, whether admission to it is over, whether the candidate may read released results, what they read and when, as `candidates_read` and `results_released`, whether they may cancel a result, as `candidates_may_cancel`, and where it offers that, `result_choice`, where the choice of the result of the last completed attempt stands, the candidate's name and reference, the organisation's name as `organization_name`, the examination's title, and the languages the candidate's PNP document asks an interface to use, as its `language-of-interface` elements give them, in order. What the code does depends on the examination and on the entry:

| The examination | The entry | The code |
|---|---|---|
| Published | With an open attempt | Makes the entry `waiting`, to be admitted to that attempt from this browser |
| Published, before the `opens_at` of the entry's [room](examinations.md#rooms) | Without one | Is refused with 409 and `examination_not_open`, whose `opens_at` and `room` say when and where the candidate comes |
| Published, until `closes_at` | Without one, with attempts left | Makes the entry `waiting`, or `admitted` where the examination [admits automatically](#automatic-admission) |
| Published, until `closes_at` | Having made the attempts `attempt_limit` allows, or its last one terminated by staff, its result released [at completion](results.md#release-at-completion) to a candidate who reads it | Leaves the entry as it is; the entry token reads it and its results |
| Published | Without one, its last result awaiting the candidate's [choice](results.md#cancelling-a-result) to keep or cancel it | Leaves the entry as it is; the entry token reads it and makes the choice |
| Published, until `closes_at` | Having made the attempts `attempt_limit` allows, with no result to read or to choose | Is refused with 409 and `attempt_limit_reached` |
| Published, until `closes_at` | Its last attempt terminated by staff, with no result to read or to choose | Is refused with 409 and `attempt_terminated`, whatever `attempt_limit` allows; [moved](examinations.md#moving-an-entry) to another examination, the candidate has an attempt there |
| Published, from `closes_at`, or closed | Without one | Leaves the entry as it is; the entry token reads it, and its results once they are released |
| A draft | Any | Is refused with 422 and `unknown_access_code` |
| Published or closed | [Withdrawn](examinations.md#withdrawal) | Is refused with 409 and `entry_withdrawn`, or, of an entry [moved](examinations.md#moving-an-entry), with `entry_moved` |

A refused code changes nothing.

```sh
typed=$(sed 's/..../&-/g; s/-$//' <<<"$ani_code" | tr '[:upper:]' '[:lower:]')
entered=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$typed\"}")
ani_token=$(jq --raw-output '.entry_token' <<<"$entered")
jq '.candidate_entry' <<<"$entered"
```

```json
{
  "state": "waiting",
  "attempt_open": false,
  "examination_state": "published",
  "admission_closed": false,
  "results_readable": false,
  "candidates_read": "score",
  "admitted_by": "invigilator",
  "device_check": "none",
  "results_released": "by_staff",
  "candidates_may_cancel": false,
  "start_code": false,
  "safe_exam_browser": false,
  "name": "Ani Wulandari",
  "reference": "2027-0041",
  "entry_number": 408113,
  "organization_name": "Northfield Examinations Board",
  "examination_title": "Mars, second sitting",
  "interface_languages": [],
  "closes_at": "2027-01-18T04:00:00Z",
  "examination_closes_at": "2027-01-18T04:00:00Z",
  "part_schedule": [],
  "attempts": 0,
  "attempt_limit": 1,
  "maximum_seconds": 5400,
  "questions": 4
}
```

The entry reads what an attempt allows, for the page before Start: its `room`, where it has one; until when it may start, as `closes_at`; when the examination closes, as `examination_closes_at`, the earliest that staff release its results and that solutions `at_close` are shown; when every attempt ends, as `ends_at`, and when each scheduled test part opens and closes, where the examination states them; how many attempts it has made of its `attempt_limit`, and which of them a rank counts, as `ranked_attempt`. `maximum_seconds` holds the candidate's additional time, and is absent where nothing limits the attempt. `questions` is absent where attempts may differ in it. Neither is there, nor a part's title, when the kernel does not describe the test within 1 second.

A code no such entry has is answered with 422 and `unknown_access_code`:

```sh
refused 422 unknown_access_code "$PROVATIA_PLATFORM_URL/v1/entry" --json '{"access_code": "7K3QDM9RXH2P"}'
```

An access code is 12 symbols of the 32 digits and capital letters other than `I`, `L`, `O`, and `U`, each chosen at random, so 60 bits; no two entries of an installation have one code, and an invigilator [discloses it](examinations.md#access-codes) again whenever needed.

## Entry tokens

An entry token reads the state of its entry and its released results, downloads the [score reports](results.md#score-reports) issued for it, and is refused 12 hours after it is issued. What else it does, and what ends it before, follow the entry:

| The browser that holds it | Does | Until |
|---|---|---|
| Waits for admission | Nothing more | The access code is entered again, the entry is refused, or an attempt open meanwhile is completed |
| Was admitted | Starts the attempt, or takes the one open, also while the entry waits for another browser | The entry is admitted from another browser; before the start, the access code is entered again or admission ends |
| Entered with no attempt to wait for, as after the end of admission | Makes the [choice](results.md#cancelling-a-result) of the last result while it is open | It expires |

A [withdrawal](examinations.md#withdrawal) ends every entry token of its entry, and so does a [replaced access code](examinations.md#access-codes) while no attempt of the entry is open.

An entry token that ended is refused with 401 by every endpoint but `GET /v1/entry`, which tells the browser that held it why until it expires, also one that asked nothing at that moment, as on a phone that slept:

| What ended it | `GET /v1/entry` answers |
|---|---|
| A refusal, the end of admission, or a withdrawal before the start | 200, `ended` `refused` |
| The completion of the attempt it waited for, or a withdrawal or a [move](examinations.md#moving-an-entry) of an entry whose attempt was open or completed | 200, `ended` `completed` |
| The access code entered again, a readmission, or a replaced access code | 200, `ended` `replaced`: the entry goes on in another browser |
| 12 hours since its issue | 401: the access code gives another |

Whoever holds an entry token that was refused may be the wrong person, so beside `ended` the answer holds only what the page that says so shows, and nothing that names the candidate: `admission_closed`, `candidates_read`, `safe_exam_browser`, `organization_name`, and `interface_languages`.

Once the attempt is completed, `attempt_end` says how, with `ended` `completed` and with the entry in the state `completed`, so that a page that slept can tell its candidate:

| `attempt_end` | The last attempt was completed by |
|---|---|
| `ended` | Its candidate |
| `time_limit_elapsed` | Its maximum time |
| `terminated` | A [termination](invigilation.md#terminating-an-attempt) |
| `delivery_ended` | The end or the close of its examination, or a [move](examinations.md#moving-an-entry) of its entry |
| Left out | What the platform did not learn, as the kernel had [deleted the event](../platform.md#following-the-kernel) before it was read |

## Waiting for admission

`GET /v1/entry`, with the entry token, reads the entry. With `seen`, the state the browser last read, and `wait`, up to 55 seconds, it answers at once if the state differs from `seen`, or if the examination is closed and no attempt of the entry is open, and otherwise holds the request until one of these holds or the wait elapses, as the kernel's waiting requests do ([Waiting requests](../kernel.md#waiting-requests)). A close is recorded before the platform learns that it completed an attempt, so a page that waits for `attempt_end` asks on while `attempt_open` is true. A longer wait is refused with 422, naming `wait`:

```sh
api "$PROVATIA_PLATFORM_URL/v1/entry?seen=absent&wait=55" --header "Authorization: Bearer $ani_token" | jq '{state}'
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/entry?seen=waiting&wait=56" --header "Authorization: Bearer $ani_token"
```

```json
{ "state": "waiting" }
```

## Admitting an entry

A staff member whose roles give `admission:write` admits a waiting entry with `POST /v1/examinations/{examination}/entries/{entry}/admission`, which makes it `admitted` and asks nothing of the kernel. An entry whose attempt is open goes on with it, which the answer names as `attempt` with `attempt_open` true; any other has none until its candidate [starts it](#starting-the-attempt), so that the time does not run while the candidate reads that they may start. The answer is the entry:

```sh
ani_entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/entries" \
  | jq --raw-output '.data[] | select(.reference == "2027-0041") | .id')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/entries/$ani_entry/admission" \
  | jq '{state, attempt_open, attempt_count}'
```

```json
{
  "state": "admitted",
  "attempt_open": false,
  "attempt_count": 0
}
```

From `closes_at` on, an entry with no open attempt is refused with 409 and `admission_closed`, and at any time one that is not waiting with `entry_not_waiting`:

```sh
refused 409 entry_not_waiting "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/entries/$ani_entry/admission" \
  --request POST --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

### Readmission and further attempts

A candidate whose computer fails enters the access code on another one. The entry waits there while the attempt goes on, and the browser admitted before keeps it until an invigilator admits the entry: the entry token of that browser then ends, and the first candidate session token the new browser takes revokes those issued before, so the attempt goes on in one browser, with the time it has left and with no start. An entry whose attempts are all completed and fewer than `attempt_limit` is admitted again, and its candidate starts a new attempt, which the kernel starts with the candidate record's PNP document of that moment, and the supports the examination offers then.

## Admitting every waiting entry

`POST /v1/examinations/{examination}/admission` admits, in one transaction, each waiting entry of the examination with no open attempt, as an admission of each alone does, and answers with the number admitted and, for each waiting entry not admitted, the code and the detail of the problem its own admission would have been answered with. An entry that waits while its attempt is open in another browser stays `waiting`, with the reason `attempt_open`, since its admission moves the attempt: an invigilator admits it by name. A body with `entries`, 1 to 1,000 of them, admits those alone, whatever [room](examinations.md#rooms) each is in, so that an invigilator admits nobody who came since they looked; one that is not waiting has the reason `entry_not_waiting`. A body with `room`, and without `entries`, admits the waiting entries of that room alone. A staff member bound to rooms admits those of their rooms, and a named entry beyond them has the reason `not_assigned`:

```sh
budi_token=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$budi_code\"}" | jq --raw-output '.entry_token')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/admission"
```

```json
{ "admitted": 1, "not_admitted": [] }
```

## Refusing a waiting entry

A request with `admission:write` refuses a waiting entry, as when the candidate's identity is not confirmed, with `POST /v1/examinations/{examination}/entries/{entry}/refusal`. The entry is `refused` from then, or, where it has made an attempt, `completed`, or `admitted` while that is open in another browser, whose candidate notices nothing; and the candidate may enter the access code again. The audit trail holds `entry.refuse`, with the event `entry.refused`:

```sh
spare=$(held "Mars, spare room" "$budi")
spare_code=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$spare/access-codes" | jq --raw-output '.data[0].access_code')
spare_entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$spare/entries" | jq --raw-output '.data[0].id')
api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$spare_code\"}" >/dev/null
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$spare/entries/$spare_entry/refusal" | jq '{state, attempt_count}'
```

```json
{ "state": "refused", "attempt_count": 0 }
```

## Automatic admission

In an examination whose `admitted_by` is `automatic`, an access code that is accepted admits its entry at once, and the browser that entered it [starts the attempt](#starting-the-attempt), or goes on with the one open, with no invigilator: so a candidate takes a practice examination when they choose. The event `entry.admitted` names the candidate as its actor, and no `entry.waiting` comes before it. The code entered on another computer while the attempt is open moves the attempt there at once, and the browser admitted before stops at its next request, as after a [readmission](#readmission-and-further-attempts):

```sh
practice=$(admitted_by=automatic held "Mars, practice" "$budi")
practice_code=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$practice/access-codes" | jq --raw-output '.data[0].access_code')
api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$practice_code\"}" | jq '.candidate_entry | {state, admitted_by}'
```

```json
{ "state": "admitted", "admitted_by": "automatic" }
```

## Safe Exam Browser

In an examination taken in [Safe Exam Browser](examinations.md#safe-exam-browser), an access code that would make its entry wait, or admit it, and every request with an entry token of a waiting or admitted entry, carry the hashes of the examination's keys, as the kernel checks those of a candidate session token ([Safe Exam Browser](../kernel-api/candidate.md#safe-exam-browser)): in the browser's own headers, which it sends to the candidate interface, the host of its page, or in the headers the page fills from the browser's JavaScript API. Any other is refused with 403 and `safe_exam_browser_required`, doing nothing it asks; a code entered after the close, to read a released result, is not checked.

```mermaid
flowchart LR
  code["Access code from another browser"] --> refused["403, with configuration:<br/>the address, for 10 minutes"]
  token["Entry token from another browser"] --> suspended["403, and the open attempt<br/>suspended until an invigilator resumes it"]
```

The refusal of an access code gives in `configuration` the `https` address at which the browser reads the examination's configuration for 10 minutes, `GET /v1/safe-exam-browser-configurations/{address}`, a public endpoint that answers 404 before and after, as for an address it never gave; the entry page opens it under the scheme `sebs`. A code refused so suspends nothing, so that a code read on a neighbour's desk cannot stop their attempt. A request with an entry token suspends the open attempt, with the responses saved before it, and the [observation](invigilation.md) gives the attempt's `suspension_reason`, `safe_exam_browser_required`; where the kernel cannot be reached, the refusal stands and the queue asks the kernel again until it suspends the attempt.

## Starting the attempt

The candidate of an admitted entry, shown their name, reference, and the examination, starts the attempt with `POST /v1/entry/attempts` and the entry token. Until `closes_at`, the platform asks the kernel to start an attempt for the candidate record's candidate identifier in the examination's delivery, with the candidate record's PNP document, to which each support the examination [offers every candidate](examinations.md#creating-an-examination) is added as an option unless that document names it, and the examination's [context](examinations.md#context-of-the-attempts), counts it among the entry's attempts, records the event `attempt.started` with the candidate as its actor, and answers with the kernel's base URL, the attempt, and a candidate session token, which the player is given ([Candidate endpoints](../kernel-api/candidate.md)). The time of the attempt runs from then:

```sh
api --request POST "$PROVATIA_PLATFORM_URL/v1/entry/attempts" \
  --header "Authorization: Bearer $budi_token" | jq '{kernel_url, attempt}'
```

```json
{ "kernel_url": "http://127.0.0.1:8080/", "attempt": "att_01m9tjss3kekb9a7qh5bhk1t0n" }
```

The kernel returns the candidate's open attempt rather than start another, so a start repeated after its answer was lost, or made twice at once from two tabs, is answered with the same attempt and counts it once. A start is refused, and starts nothing, with 409 and:

| Code | When |
|---|---|
| `entry_not_admitted` | The entry is not admitted with this entry token, as while it waits |
| `examination_not_open` | The hours of the entry were moved since it was admitted: `opens_at` and `room` say when and where its candidate starts |
| `admission_closed` | The entry's `closes_at` has passed, or the examination is closed or being closed |
| `examination_suspended` | An invigilator [suspended every attempt](invigilation.md) of the examination, until they resume them |
| `examination_settings_refused` | The kernel refuses what the start gives it of the examination or the entry, its [context](examinations.md#context-of-the-attempts) or additional seconds, or the candidate's PNP document, which staff checked as they gave it; `errors` names each as the examination or the entry does, such as `/context_values/COHRT`. The entry stays `admitted` with no attempt, and a start once staff correct them starts it |
| `nothing_presented` | The test has no part for the entry: its candidate has [chosen](examinations.md#context-of-the-attempts) none, or those they chose have closed. The entry stays `admitted` with no attempt, and a start once staff give it an open part starts it |
| `start_code_not_released` | The examination asks for a [start code](#start-codes), and no coordinator has released it |

### Start codes

An examination that states `start_code_minutes`, from 5 to 120, starts an attempt only with its start code, which a coordinator releases and the invigilator reads out to the room, so that an access code alone starts nothing before the examination or outside the room:

```mermaid
sequenceDiagram
  participant coordinator as Coordinator
  participant invigilator as Invigilator
  participant candidate as Candidate
  participant platform as Assessment platform
  coordinator->>platform: POST /v1/examinations/{examination}/start-code
  invigilator->>platform: GET /v1/examinations/{examination}/start-code
  invigilator-->>candidate: announces the code
  candidate->>platform: POST /v1/entry/attempts with start_code
```

| Request | Needs | Answers |
|---|---|---|
| `POST /v1/examinations/{examination}/start-code` | `coordination:write`, from 30 minutes before `opens_at` until `closes_at` of a published examination; otherwise 409 and `start_code_closed` | `code`, 6 symbols of the alphabet of access codes, and `changes_at`. The first release begins the periods, recorded as `examination.release_start_code`; a later one returns the code as it stands |
| `GET /v1/examinations/{examination}/start-code` | `invigilation:read`, after the first release; before it, 409 and `start_code_not_released` | The same |
| `POST /v1/entry/attempts` with `{"start_code": "k7m2qx"}` | The code of the current period or of the one before, read as an access code is, without regard to case | The attempt; a code of neither is refused with 422 and `start_code_wrong`, and starts nothing |

The code changes every `start_code_minutes`, counted from the first release, and the code of the period before stays accepted, so that a candidate who types the code just announced as it changes still starts. A start that takes an open attempt, as after a [readmission](#readmission-and-further-attempts), needs no code. Each code is drawn from a secret of 32 random bytes, sealed under the key of `PROVATIA_PLATFORM_SECRET_KEY` and drawn again at the first release after the [loss of the key](../operating.md#losing-a-key), and the period's number; no code is stored. The setting changes only while the examination is a draft.

## Candidate session token

The candidate's browser takes the open attempt again with `POST /v1/entry/candidate-session-tokens` and the entry token. For an admitted entry, the kernel issues a new candidate session token of the attempt, which revokes the earlier ones, and the answer holds it with the kernel's base URL and the attempt. The platform keeps no candidate session token, so a reloaded page takes one again, and an earlier one is of no use:

```sh
api --request POST "$PROVATIA_PLATFORM_URL/v1/entry/candidate-session-tokens" \
  --header "Authorization: Bearer $budi_token" | jq '{kernel_url, attempt}'
```

```json
{ "kernel_url": "http://127.0.0.1:8080/", "attempt": "att_01m9tjss3kekb9a7qh5bhk1t0n" }
```

An admitted entry whose candidate has not started the attempt, as Ani Wulandari's, is refused with 409 and `attempt_not_started`:

```sh
refused 409 attempt_not_started "$PROVATIA_PLATFORM_URL/v1/entry/candidate-session-tokens" \
  --request POST --header "Authorization: Bearer $ani_token"
```

An entry that is not admitted is refused with 409 and `entry_not_admitted`, and so is one whose attempt the kernel reports completed once it has issued the token, which it then revokes: the platform revokes the tokens of a completed attempt as it learns of the completion, and a token issued after that would otherwise outlive it:

```sh
refused 409 entry_not_admitted "$PROVATIA_PLATFORM_URL/v1/entry/candidate-session-tokens" \
  --request POST --header "Authorization: Bearer $entry_token"
```

## Completion

The platform [follows the kernel's event log](../platform.md#following-the-kernel). Once the kernel completes an entry's attempt, the entry becomes `completed`, the attempt's candidate session tokens are revoked, and each item whose outcomes await a score becomes a [response to mark](marking.md):

```sh
sit "$ani_token"
api "$PROVATIA_PLATFORM_URL/v1/entry" --header "Authorization: Bearer $ani_token" | jq '{state}'
```

```json
{ "state": "completed" }
```
