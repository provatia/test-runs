# Examinations

An organisation's examinations, their entries, their publication, the changes they take, their close, and their deletion, which `specs/platform/examinations`, `attempt-settings`, and `entries` require.

```mermaid
stateDiagram-v2
  [*] --> draft: POST /v1/examinations
  draft --> published: POST /v1/examinations/{examination}/publication, which has the kernel create its delivery
  published --> closed: POST /v1/examinations/{examination}/close
  published --> closed: after closes_at, once no attempt is open
  published --> closed: at ends_at
  published --> closed: once another client deletes its delivery
  draft --> [*]: DELETE /v1/examinations/{examination}
  closed --> [*]: DELETE /v1/examinations/{examination}, with records:delete and its delivery
```

## Creating an examination

`POST /v1/examinations`, with `examinations:write`, creates an examination as a `draft`. An invigilator or a coordinator who creates one, and is no administrator, is assigned to the whole of it. A member that is refused is named in the answer, 422 with `invalid_request`:

| Member | Values | When omitted | Also refused |
|---|---|---|---|
| `title` | 1 to 200 characters | Refused | |
| `test`, `test_version` | One version of a test of the item bank | Refused | |
| `opens_at` | From when an access code is accepted | Refused | |
| `closes_at` | After when no attempt starts | Refused | No later than `opens_at` |
| `ends_at` | When the kernel completes every attempt still open | An attempt open at `closes_at` runs until its own time ends or, in a test without a time limit, until its candidate ends it | Earlier than `closes_at` |
| `attempt_limit` | The attempts of each entry, 1 to 10 | Refused | |
| `admitted_by` | `invigilator`, who admits each waiting entry, or `automatic`, as its access code is accepted | `invigilator` | |
| `start_code_minutes` | 5 to 120, after which the start code that candidates start with changes | No start code | |
| `device_check` | What candidates check before Start: `none`; `sound`, that they hear a sample sound; or `sound_and_microphone`, that they also hear up to 5 seconds of their voice played back, a recording that never leaves their browser. The one that fits a test stands [beside its title](item-bank.md#the-tests) | `none` | |
| `end_waits_for_answers` | Whether a candidate's [end of the test](../kernel-api/candidate.md#ending-the-attempt) waits until every question they can still answer is answered. In a test without a time limit, nothing but `ends_at` ends the attempt of whoever leaves one open | `false` | |
| `answers_final_when_chosen` | Whether the first option chosen in a question of one choice, once confirmed, is the [final answer](../kernel-api/candidate.md#saving-responses) | `false` | |
| `time_warning_minutes` | 1 to 60, the minutes before the end of a time limit at which the player warns the candidate | 5 | |
| `break_minutes` | 0 to 1,440, how long the breaks of one attempt may take together, for the candidates whose PNP document grants them. At the limit the time of the test runs again by itself | No limit | |
| `part_schedule` | The `test_part`, `opens_at`, and `closes_at` of each test part, as the subtests of SIMAK UI are taken; returned in UTC | No schedule | A part missing, repeated, unknown to the test, or out of its order; one that closes no later than it opens, or opens before the one before it closes |
| `rooms` | The `name` of each [room](#rooms), at most 1,000, those with hours of their own with `opens_at` and `closes_at`; returned in UTC, and absent from a list of examinations | No room but those its entries state | A room named twice, one time without the other, a `closes_at` no later than its `opens_at`, or a time outside the window |
| `offered_supports` | A PNP document of at most 8,192 bytes that offers supports, such as contrast and larger text, as options to every candidate | None | One that activates or prohibits a support, declares additional testing time, or gives a support its `activate-as-option-set` does not name |
| `offered_needs` | The same supports as the `access_needs` of a candidate record, written into `offered_supports`, whose other supports stay, and are named in `other_offered` | None | A support stated twice, or without the setting it takes |
| `marking` | [How the responses are marked](marking.md#the-marking-settings) | By 1 marker | |
| `candidates_read` | What a candidate reads with their access code once their result is released: `nothing`, `score`, `score_and_responses`, or `score_responses_and_solutions`, the solutions where the test [shows them](results.md#reviewing-an-attempt) | `nothing` | |
| `solutions_shown` | When they read the solutions and explanations: `at_close`, or [as each result is released](results.md#solutions-at-completion), `at_completion` | `at_close` | Where candidates read no solutions |
| `results_released` | `by_staff`, who [release](results.md#release) them after the close, or [`at_completion`](results.md#release-at-completion) of each attempt | `by_staff` | |
| `candidates_may_cancel` | Whether a candidate may [cancel](results.md#cancelling-a-result) a result they read at its end | `false` | Where candidates read `nothing` |
| `marker_comments_shown` | Whether they read the [comments of their markers](marking.md#who-reads-a-comment) with a released result | `false` | Where candidates read `nothing` |

Its other members have sections of their own: [`context_values`](#context-of-the-attempts), [`safe_exam_browser`](#safe-exam-browser), [`rank`](results.md#rank), [`cohort_scores`](results.md#cohort-scores), [`score_board`](results.md#score-board), and [`score_reports`](results.md#score-reports).

A fault within a member is named by its place, such as `/part_schedule/1/opens_at`. Each attempt starts with the candidate record's PNP document and the offered supports, a support the record's document names kept as it states it; a change of them, of a draft or a published examination, reaches the attempts started after it.

The resit opens a day after the run, for two hours, and ends half an hour after it closes:

```sh
resit=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
  \"title\": \"Mars, resit\", \"test\": \"$test\", \"test_version\": $test_version,
  \"opens_at\": \"$(at 86400)\", \"closes_at\": \"$(at 93600)\", \"ends_at\": \"$(at 95400)\",
  \"attempt_limit\": 1, \"candidates_read\": \"score\"}")
jq 'del(.id, .test, .created_at)' <<<"$resit"
resit=$(jq --raw-output '.id' <<<"$resit")
```

```json
{
  "title": "Mars, resit",
  "test_version": 1,
  "opens_at": "2027-01-11T08:00:00Z",
  "closes_at": "2027-01-11T10:00:00Z",
  "ends_at": "2027-01-11T10:30:00Z",
  "attempt_limit": 1,
  "marking": { "markers": 1 },
  "candidates_read": "score",
  "admitted_by": "invigilator",
  "device_check": "none",
  "end_waits_for_answers": false,
  "answers_final_when_chosen": false,
  "rooms": [],
  "without_room": { "entries": 0, "without_attempt": 0 },
  "time_warning_minutes": 5,
  "offered_needs": [],
  "other_offered": [],
  "results_released": "by_staff",
  "candidates_may_cancel": false,
  "marker_comments_shown": false,
  "score_board": false,
  "score_reports": false,
  "safe_exam_browser": false,
  "state": "draft"
}
```

`GET /v1/examinations/{examination}`, with `examinations:read`, reads an examination. Beside its settings it gives, among others:

| Member | Holds |
|---|---|
| `entries` | How many of its entries are not withdrawn, in the rooms of the reader's assignments |
| `entries_not_taken` | How many of those are `absent` or `refused`: once the examination is closed, their candidates did not take it, whether they never entered their access code, waited for admission in vain, or made no attempt |
| `test_title` | The title of the version of its test; absent when the kernel does not give it within 1 second |
| `longer_times` | To a request with `candidates:read`, each of its rooms in which additional time or breaks let somebody take longer, with the `maximum_seconds` of the longest such attempt, its breaks included, or without them where nothing limits it. It names neither candidate nor need |
| `closed_at` | When it was closed, once it is: before its `closes_at` where a request closed it early |
| `first_released_at` | When its first result was released: from then on what its candidates read, its cohort scores, and its rank do not change |

`GET /v1/examinations`, with `examinations:read`, lists them a page at a time, `oldest` first or in the `order` `newest`, and limits the list to a `state`, and to those that offer a `test` in any version, where a request gives them. Of each it gives `id`, `title`, `test`, `state`, `opens_at`, `closes_at`, `admitted_by`, and `candidates_read`, its `closed_at` once it is closed, and its `test_title` once `GET /v1/tests` has shown that version:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit" | jq '{title, test_title, state, entries}'
staff "$PROVATIA_PLATFORM_URL/v1/examinations?state=draft&order=newest" | jq '[.data[] | {title, state}]'
```

```json
{ "title": "Mars, resit", "test_title": "Mars examination", "state": "draft", "entries": 0 }
[{ "title": "Mars, resit", "state": "draft" }]
```

Both say as `codes_used` whether an access code was accepted, for an entry that is not withdrawn, and what an examination awaits of the staff, so that a list shows where someone is needed:

| Member | Counts | Given to a request that also has |
|---|---|---|
| `entries_waiting` | The entries that wait for admission | |
| `responses_to_mark` | The responses that await a [mark or an adjudication](marking.md); without `marks:read`, those that the one who asks may give it | `marks:write` |
| `entries_unreleased` | The entries whose attempts are completed and whose results are not [released](results.md#release), but for those whose every result is cancelled | `results:read` |
| `cohort_scores_refused` | The code of the last computation of its [cohort scores](results.md#cohort-scores), when it was refused | `results:read` |

`awaiting=true` limits the list to the examinations that await something those scopes read, and `awaiting=false` to the others. A release is awaited once the examination is closed, and only where its candidates read something of their results:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations?state=closed&awaiting=true" \
  | jq '[.data[] | {title, responses_to_mark, entries_unreleased}]'
```

```json
[]
```

## Entries

`POST /v1/examinations/{examination}/entries`, with `entries:write`, enters the candidate records `candidate_records` names, 1 to 1,000 at a time, and answers with the entries it added: a candidate record entered already keeps its one entry, also a withdrawn one, which `withdrawn` counts and a [reinstatement](#withdrawal) brings back, and one the organisation does not hold is refused, naming its position. A published examination has at most 999,999 entries, one for each [number](#publication): what would give it more, its publication included, is refused with `too_many_entries`:

```sh
budi=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --json '{"name": "Budi Santoso", "reference": "2027-0042"}' | jq --raw-output '.id')
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" --json "{\"candidate_records\": [\"$record\", \"$budi\"]}" \
  | jq '[.added[] | {candidate_record, state}]'
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" --json "{\"candidate_records\": [\"$record\"]}" \
  | jq '.added | length'
```

```json
[
  { "candidate_record": "cnd_01mabnsjf0eh4885gw4jygb01h", "state": "absent" },
  { "candidate_record": "cnd_01mabnskpceh38hs6cb7tyxzc3", "state": "absent" }
]
0
```

In place of the candidate records, the request may name a group, `group`, whose members at that moment it enters; a record that joins or leaves the group later changes no entry:

```sh
citra=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --json '{"name": "Citra Lestari", "reference": "2027-0043"}' | jq --raw-output '.id')
year=$(staff "$PROVATIA_PLATFORM_URL/v1/groups" --json '{"name": "Year 12"}' | jq --raw-output '.id')
staff "$PROVATIA_PLATFORM_URL/v1/groups/$year/members" --json "{\"candidate_records\": [\"$citra\"]}" >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" --json "{\"group\": \"$year\"}" | jq '.added | length'
```

```json
1
```

With `take_along_from`, another examination, each entry added states what the entry there of the same candidate record does, as one [moved](#moving-an-entry) does, so that whoever was absent begins the make-up examination with the time and the subjects that are theirs. `left_out` names what the test here does not take, such as `{"field": "/additional_seconds/P1", "entries": 2}`; with `"preview": true` the answer says so with nobody entered. A test that has to be read for this while the kernel does not answer is refused with 503.

`GET /v1/examinations/{examination}/entries`, with `examinations:read`, lists the entries a page at a time, limited to those in a `state`, to those not withdrawn that hold no score for the outcome `without_outcome`, and, to a request that also has `candidates:read`, to the candidate of a `reference`, whose case counts, when they are given, each with its candidate record, its state, its `entry_number` once the examination is published, the number of attempts it has made, `attempt_count`, whether one is open, and with the candidate's name and reference when the request also has `candidates:read`:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries?state=absent" | jq '[.data[] | {name, reference, state}]'
```

```json
[
  { "name": "Ani Wulandari", "reference": "2027-0041", "state": "absent" },
  { "name": "Budi Santoso", "reference": "2027-0042", "state": "absent" },
  { "name": "Citra Lestari", "reference": "2027-0043", "state": "absent" }
]
```

`GET /v1/examinations/{examination}/entries/{entry}`, with the same scope, reads one entry as the list gives it:

```sh
first_entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" | jq --raw-output '.data[0].id')
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$first_entry" | jq '{name, reference, state}'
```

```json
{ "name": "Ani Wulandari", "reference": "2027-0041", "state": "absent" }
```

`DELETE /v1/examinations/{examination}/entries/{entry}`, with `entries:write`, deletes an entry of a draft, as of a candidate entered by mistake, whom a later request can enter again. The audit trail holds `entry.delete`, with the event `entry.deleted`. An entry of a published examination is [withdrawn](#withdrawal) instead, and its deletion refused with 409 and `examination_published`:

```sh
mistaken=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" | jq --raw-output '.data[2].id')
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$mistaken"
```

### From a list

`POST /v1/examinations/{examination}/entries/import`, with `entries:write` and `candidates:write`, takes a list of 1 to 1,000 candidates by their `reference`. It enters who is not entered, creates the candidate record of a reference without one, which then needs a `name`, and gives each entry the [`room`](#rooms), the [`context_values`](#context-of-the-attempts), and the [scores from elsewhere](results.md#scores-from-elsewhere), `outcomes`, that the list states. A list with a score needs `results:write` too. What a candidate's object leaves out stays as it is, so the same list again changes nothing, and a list may hold one corrected score alone. An entry that was [withdrawn](#withdrawal) stays so, which `withdrawn` counts. With `"preview": true` nothing is taken, and `changes` holds each entry the list would change, as it is now:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/import" --json '{
  "preview": true,
  "candidates": [
    { "reference": "2027-0041", "room": "Lab 2" },
    { "reference": "2027-0090", "name": "Eka Putri", "room": "Lab 2" }
  ]
}'
```

```json
{
  "entered": 1,
  "registered": 1,
  "unchanged": 0,
  "withdrawn": 0,
  "released": 0,
  "changes": [{ "reference": "2027-0041", "room": null, "context_values": {}, "outcomes": {} }]
}
```

A list with a fault is refused whole with 422, each fault named by its place, such as `/candidates/0/name`: a reference that stands twice, a name other than the candidate record holds, and whatever a change of the entry would be refused for. A closed examination takes scores alone. Where the list replaces scores of released results, which `released` counts, it states one `reason` for all of them, which the [revision](results.md#what-a-revision-changed) of each result holds.

## Rooms

An entry may hold the `room` its candidate sits in, of 1 to 100 characters: a creation of entries gives it to each entry it adds, and `PATCH /v1/examinations/{examination}/entries/{entry}`, with `entries:write` and a merge patch, gives it or, with `null`, removes it, until the close. Its attempt's items read it as the field `environmentIdentifier` of `QTI_CONTEXT`. The slips print it, and `GET /v1/examinations/{examination}/entries` and `GET /v1/examinations/{examination}/observation` take a `room` to list that room's entries alone:

```sh
seated=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" | jq --raw-output '.data[0].id')
change "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$seated" --data '{"room": "Lap 2"}' | jq '{room}'
```

```json
{ "room": "Lap 2" }
```

An examination names its `rooms` before anybody is in one. It is read with them in the order given, and after them each other room that an entry states, as one of a list does: `entries` counts those in a room that are not withdrawn, `without_attempt` those of them that have made no attempt, and `without_room` holds both numbers for the entries in none. A change gives every room anew, until the close; one that it leaves out stays a room of the examination while an entry is in it.

A room may have hours of its own within the window, as where one examination is held in several places and sessions: `opens_at` states from when the access codes of its entries are accepted, and `closes_at` after when none of them starts. Every other entry has the window's. A code entered before is refused with 409 and `examination_not_open`, with the `opens_at` and the `room` of its entry, and within 60 seconds after a room's `closes_at` its entries that have not started leave the admission, as those of the examination do at its own. The attempts go on until their time is over.

A room typed wrongly is given its right `name` beside `renamed_from`, the name it had. Its entries, those with an attempt included, and the assignments to it take the name, and a signature of its report stays under the former one. The name of another room of the examination is refused, naming `/rooms/1/name`, and a `renamed_from` that is none of its rooms, naming `/rooms/1/renamed_from`:

```sh
rooms=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit" \
  | jq '{rooms: [{name: "Lab 1", opens_at, closes_at}, {name: "Lab 2", renamed_from: "Lap 2"}]}')
change "$PROVATIA_PLATFORM_URL/v1/examinations/$resit" --data "$rooms" | jq '{rooms, without_room}'
```

```json
{
  "rooms": [
    {
      "name": "Lab 1", "opens_at": "2027-01-11T08:00:00Z", "closes_at": "2027-01-11T10:00:00Z",
      "entries": 0, "without_attempt": 0
    },
    { "name": "Lab 2", "entries": 1, "without_attempt": 1 }
  ],
  "without_room": { "entries": 1, "without_attempt": 1 }
}
```

`POST /v1/examinations/{examination}/room-change`, with `entries:write`, gives the entries of the room `from`, or with `null` those in none, the rooms of `to`, each named once: to each as many `entries` as it says, in the order of the list of entries, so that 60 candidates are divided among three rooms, or those of a cancelled session among the others. An entry with an attempt, or one that is starting, stays, since the report of its room tells of it. The answer counts how many `changed` and how many are `left`. Where fewer entries can be given a room than the request names, as after a colleague's change, it is refused with 409 and `too_few_entries`, and gives none. It is made on the examination as it was read, as a [change](conventions.md#changes) is, so that nobody is given a room that a colleague has renamed since. The access codes stay good:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/room-change" \
  --header "If-Match: $(tag_of "$PROVATIA_PLATFORM_URL/v1/examinations/$resit")" \
  --json '{"from": null, "to": [{"room": "Lab 1", "entries": 1}]}' | jq .
```

```json
{ "changed": 1, "left": 0 }
```

From its first entry with a room on, an examination binds an invigilator or a coordinator who is not an administrator to their assignments, which naming rooms alone does not: they act on an entry, its attempt, and its candidate record, and read it and its access code, photo, and PNP document, only where an assignment of theirs to the examination, or to the entry's room, covers it, and are refused otherwise with 403 and `not_assigned`. Their lists of its entries, of its access codes, and of candidate records leave out what no assignment covers, and an operation on every entry at once acts on those covered. They give an entry without a room, such as a new one, only a room they are assigned to, the first of an examination included, and move an entry they cover to any room. In no examination, with rooms or without, do they enter a candidate record that their list of candidate records leaves out: a group that holds one is refused whole, and `errors` names `/group` and no candidate.

What reaches every room asks for an assignment to the whole examination, one whose `room` is `null`: changing the examination, publishing it, closing it, deleting it, giving rooms to many at once, reading or signing the report of the whole, and taking its last room away, by a change or a deletion of the only entry that has one. Such a request of anyone assigned to rooms alone is refused with 403 and `not_assigned`. The start code, which the staff of each room use, asks for an assignment that covers one entry, and the report of a room for one that covers the room.

An administrator, a platform credential, and anyone in an examination without rooms are bound by none.

## Publication

`POST /v1/examinations/{examination}/publication`, with `examinations:write`, creates the examination's delivery in the kernel, with the review policy `none` and the examination's `ends_at`, and then gives each entry an access code and an `entry_number`, drawn at random from 1 to 999,999 and never changed, which no other entry of the examination has, so that the order of a class list does not tell who holds which; an entry added later is given both [as it is added](#access-codes). It makes the examination `published`, naming its delivery, also one without an entry, whose candidates come one after another while it is open. A published examination is answered as it is, and a publication repeated after it failed between the kernel's answer and its own commit creates the delivery once:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/publication" | jq '{state, delivery}'
```

```json
{ "state": "published", "delivery": "dlv_01m9tjtq2n5c8vxh0f3k7d1r4b" }
```

An examination whose `closes_at` has passed is refused with 409 and `admission_closed`.

Before a draft is published, its staff learn which examinations, published or closed, can present items of its test version, whatever their test, since their candidates can meet the same questions. Reading an examination alone gives the 20 of them that open last as `shared_items`, the last first: each with its `examination`, its `title`, whether it offers the `same_test`, in the same version, how many `items` of this examination's it can present, and, to a request that also has `content:read`, the `titles` of the first 3 of them, in the order of their QTI identifiers; the member is absent when the kernel does not describe the test version within 1 second. The draft offers the resit's test version:

```sh
draft=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
  \"title\": \"Mars, draft\", \"test\": \"$test\", \"test_version\": $test_version,
  \"opens_at\": \"$(at 86400)\", \"closes_at\": \"$(at 93600)\", \"attempt_limit\": 1}" | jq --raw-output '.id')
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$draft" | jq '.shared_items[] | select(.title == "Mars, resit") | del(.examination)'
```

```json
{
  "title": "Mars, resit", "same_test": true, "items": 4,
  "titles": ["Orbits, uploaded", "Red planet, essay", "Larger moon"]
}
```

Reading a draft alone also gives `cut_short`, since neither the additional time nor the [breaks](../kernel-api/candidate.md#taking-a-break) of a candidate move its end: how many `entries` may lose some of theirs at `ends_at`, and when the last of these would finish, as `finishes_at`. An attempt is taken to start at the `closes_at` of its room, and to last the maximum time of the test, or of the test parts it is presented together, with the entry's `additional_seconds` or the candidate's additional testing time, and `break_minutes` for a candidate who is granted breaks. Where the examination states a `part_schedule`, it lasts until the last of these parts closes for the candidate. An entry whose additional time is unlimited counts, as does one with breaks where no `break_minutes` is stated, and there is then no `finishes_at`. The member is absent when the kernel does not describe the test version within 1 second. It keeps no draft from being published:

```json
{ "entries": 1, "finishes_at": "2047-01-11T11:15:00Z" }
```

Where the sections of an [assembled](item-bank.md#assembling-a-test) test give candidates some of their items, and these are worth different points, one candidate can reach more points than another. A draft of such a test, read alone, says so as `paper_points`: the points of the paper worth `least` and of the one worth `most`, and the `sections` that make the difference, each with its `title` and how many of its `items` a candidate is given, `select`. The member is absent where every paper is worth the same, as each is in a test whose [`score_scale`](item-bank.md#a-score-out-of-100) is `out_of_100`, and where an item declares no maximum of its score:

```json
{ "least": 18.0, "most": 23.0, "sections": [{ "title": "Essays", "select": 2, "items": 4 }] }
```

A delivery the kernel refuses leaves the examination a draft, and the refusal holds the kernel's reasons: with `content_not_deliverable`, `errors` names each element whose behaviour a vendor defines, with its file and place ([`vendor_extensions`](item-bank.md#reading-a-content-version)). A test with an item whose externally scored outcome is no single `float` or `integer`, which no [mark](marking.md#recording-a-mark) could score, is refused with `invalid_request`, naming `/test`, the item, and the outcome. A test whose sections a CAT engine selects is published with a body that holds the credentials of each engine, `cat_engine_credentials`, as the kernel takes them ([Adaptive tests](../kernel-api/adaptive-tests.md)); they are passed to the kernel and kept nowhere else, and a publication without those of an engine is refused with `invalid_request`, naming the engine:

```json
{
  "cat_engine_credentials": [
    {
      "engine": "https://engine.example/",
      "client_id": "provatia-kernel",
      "client_secret": "s3cr3t+key/9",
      "token_endpoint": "https://engine.example/token"
    }
  ]
}
```

## Access codes

`GET /v1/examinations/{examination}/access-codes`, with `entries:write`, discloses the access code of each entry of a published or closed examination that is not withdrawn, with its `entry_number` and its `entry_url`, a page at a time in the order of the entries, and records each disclosure. The `entry_url` is the address of the [candidate interface](../platform.md#pages) that enters with that code by itself, and takes it out of the address; a printed slip holds it as a QR code. A request that also has `candidates:read` receives each candidate's name and reference; one without receives the codes with the entry numbers alone, as a room that names no candidate hands them out. To one that has `admission:write`, `has_photo` says whose slip may hold a photo. A `reference` limits them to one candidate, for a request that has `candidates:read`, as [a shop](selling.md) asks for the link of one buyer:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/access-codes" | jq '.data[] | del(.entry)'
```

```json
{ "entry_number": 482915, "room": "Lab 2", "name": "Ani Wulandari", "reference": "2027-0041", "access_code": "Q4W7N2KD9XHM", "entry_url": "http://127.0.0.1:8082/candidate/#...", "has_photo": false }
{ "entry_number": 73104, "room": "Lab 1", "name": "Budi Santoso", "reference": "2027-0042", "access_code": "B8T3RZ6PV0CJ", "entry_url": "http://127.0.0.1:8082/candidate/#...", "has_photo": false }
```

`POST /v1/examinations/{examination}/entries/{entry}/access-code`, with `entries:write`, gives an entry of a published or closed examination a new access code, as when another candidate has seen the one it had, which is refused from then on as `unknown_access_code`. Whoever entered with that one is out too, and the candidate whose browser has the open attempt goes on: every other entry token of the entry ends. An entry that waited is `admitted` with an open attempt; otherwise it is `absent`, or `completed` after an attempt, as is one admitted with none open. The answer discloses the new code with its `entry_url`, once for an idempotency key, and the audit trail holds `entry.replace_access_code`, with the event `entry.refused` where that changed the entry's state:

```sh
seen=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/access-codes" | jq --raw-output '.data[0].entry')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$seen/access-code" | jq '{access_code}'
```

```json
{ "access_code": "5VKE8R1TQ0ZB" }
```

An entry added to a published examination, as of a candidate entered on the day, is given its `entry_number` and access code at once. The answer that adds it discloses the code, once for an idempotency key, to a request that a download would give it to, so that the candidate is handed it without a download of every other; the audit trail holds `entry.add`:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" --json "{\"candidate_records\": [\"$citra\"]}" \
  | jq '.added[] | {entry_number, access_code}'
```

```json
{ "entry_number": 610352, "access_code": "H6M2QX9TB4RW" }
```

A draft, whose entries have none, is refused with 409 and `examination_not_published`:

```sh
refused 409 examination_not_published "$PROVATIA_PLATFORM_URL/v1/examinations/$draft/access-codes" \
  --cookie "__Host-provatia-staff-session=$session"
```

## Withdrawal

`POST /v1/examinations/{examination}/entries/{entry}/withdrawal`, with `entries:write`, withdraws an entry of a published examination, as of a candidate who will not sit it, also one admitted whose candidate has not pressed Start. While it is withdrawn its access code is refused with 409 and `entry_withdrawn`, its entry token ends, its [score report](results.md#score-reports) reads as withdrawn, and it leaves the [rank](results.md#rank) and the [score board](results.md#score-board). A body `{"reason": "…"}`, of 1 to 500 characters, says why, and may be left out. An entry whose attempt is open is refused with 409 and `attempt_open`, and one that is waiting with `entry_waiting`, until it is refused:

```sh
leaving=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/access-codes" | jq --raw-output '.data[1].entry')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$leaving/withdrawal" | jq '{state}'
```

```json
{ "state": "withdrawn" }
```

`POST /v1/examinations/{examination}/entries/{entry}/reinstatement`, with the same scope and the same body, takes a withdrawal back. An entry that has made no attempt is `absent` again, and one that has is `completed`, with its attempts and their results, and is ranked again. Its access code is accepted again; one that may be in the wrong hands is [replaced](#access-codes):

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$leaving/reinstatement" | jq '{state}'
```

```json
{ "state": "absent" }
```

The record of the entry, `GET /v1/examinations/{examination}/entries/{entry}/record`, and the report of the examination, `GET /v1/examinations/{examination}/report`, hold each of them with its reason and its actor. The audit trail holds `entry.withdraw` and `entry.reinstate`, with the events `entry.withdrawn` and `entry.reinstated`, none with the reason. Either request leaves an entry that is already as it asks unchanged.

### After the close

From the close on, as when an investigation finds a fraud in a result released already, both requests need `results:release` in place of `entries:write`, and a reason; one without is refused with 422 and `invalid_request`, naming `/reason`:

| What | After the withdrawal | After the reinstatement |
|---|---|---|
| The result | Staff read it, with `withdrawn` and the reason; the candidate reads that they are no longer registered, and neither the result nor why | A released result is read again |
| The score report | Reads as withdrawn, within 60 seconds | One is issued under a new number |
| The rank and the score board | Leave the entry out, and those behind it move up | Hold it again |
| The [cohort scores](results.md#cohort-scores) of the others | Stay, until they are asked for again | Stay likewise, unless a result of the entry awaits its own |

A review the candidate has open goes on until its candidate session token ends.

## Moving an entry

`POST /v1/examinations/{examination}/entries/{entry}/move`, with `entries:write`, and with `invigilation:write` too where its attempt is open, moves an entry of a published examination to another examination of the organisation, as a candidate who could not finish to a make-up examination, with `{"examination": "exm_…", "reason": "Taken ill, 09:20", "room": "Lab 2", "attempt": "att_…", "attempt_open": true}`: a reason of 1 to 500 characters; if any, the room the candidate sits in there; and `attempt` and `attempt_open` as the entry was read, with `null` for an entry without an `attempt`. Where its candidate has begun or ended an attempt since, the move is refused with `attempt_changed`, so that no result is withdrawn that the client has not seen: read the entry again, and move it if it is still to go.

In one step it withdraws the entry, as a [withdrawal](#withdrawal) does, and adds to the other examination an entry of the same candidate record that has made no attempt, with its own number and, once that examination is published, its own access code, which the answer discloses as for an [entry added](#access-codes); it answers with both, `withdrawn` and `added`, and with `left_out`. The entry added states the `additional_seconds`, the `context_values`, and the `outcomes` of the one withdrawn, but for those that the test there does not take: a unit whose time it does not limit, a variable it does not declare, a score it does not need. `left_out` names each of these, such as `{"field": "/additional_seconds/P1", "entries": 1}`; the answer to a repeat names none. What the candidate record holds, such as its accommodations, applies there by itself. An attempt open at the move is completed with the responses saved so far, as soon as the kernel answers, which is no termination: the record of each entry and the report of the examination hold the move, with its reason and actor. The moved entry is neither released, ranked, nor reported, its access code is refused with 409, `entry_moved`, and the other examination's `examination_title` and `opens_at`, and its reinstatement with `entry_moved`. The move stays in the record and the report, with the title the other examination had, when that examination, a draft, or the entry added to it is deleted: its `to_entry` is then `null`. Once the entry added is deleted, or withdrawn, as after a move to the wrong examination, the entry moved may be reinstated, or moved again. A move is refused, changing nothing, for an entry that is waiting with `entry_waiting`, for one moved already with `entry_moved`, from or into a closed examination with `examination_closed`, and into one where the candidate record has an entry with `entry_exists`.

## Changing an examination

`PATCH /v1/examinations/{examination}`, with `examinations:write`, changes an examination, and leaves what the merge patch omits as it is:

| State | What changes |
|---|---|
| `draft` | Every member a request that creates an examination gives, and [`browser_exam_keys`](#safe-exam-browser) |
| `published` | `title`, `opens_at`, `closes_at`, `ends_at`, `rooms`, the [context](#context-of-the-attempts) of its attempts, `offered_supports` or `offered_needs`, `part_schedule` until an attempt starts, `browser_exam_keys`, `score_board` to `false`, [`score_reports`](results.md#score-reports), `marker_comments_shown`, and, until the first release, `candidates_read`, [`rank`](results.md#rank), and `cohort_scores` |
| `closed` | `title`, `score_board` to `false`, `score_reports`, `marker_comments_shown`, and `candidates_read`, `rank`, and `cohort_scores` until the first release |

The resit's admission and its end are moved an hour later. `ends_at` is changed in the kernel's delivery first, so that each candidate's remaining time follows it, and `null` removes it; the kernel refuses an end that is not in the future, with 422 and `invalid_request` naming `/ends_at`. `part_schedule` is changed in the delivery first too, and with the window, as an examination moved to the next day, until an attempt of the examination starts: after, it is refused with 409 and `attempt_started`, and its removal with `examination_published`:

```sh
change "$PROVATIA_PLATFORM_URL/v1/examinations/$resit" \
  --data "{\"closes_at\": \"$(at 97200)\", \"ends_at\": \"$(at 99000)\"}" | jq '{closes_at, ends_at, state}'
```

```json
{ "closes_at": "2027-01-11T11:00:00Z", "ends_at": "2027-01-11T11:30:00Z", "state": "published" }
```

Of a published examination, a change of the test, its version, the attempt limit, the marking settings, `admitted_by`, `start_code_minutes`, `device_check`, `end_waits_for_answers`, `answers_final_when_chosen`, `break_minutes`, `time_warning_minutes`, `results_released`, `solutions_shown`, `candidates_may_cancel`, or `safe_exam_browser`, or a [score board](results.md#score-board) turned on, is refused with 409 and `examination_published`; candidates who come to read the solutions through a change of `candidates_read` read them `at_close`. A change a closed one does not take is refused with `examination_closed`, as is a change of an end that has passed, after which the kernel has closed the delivery; and a change of `candidates_read`, `rank`, or `cohort_scores` after the first release with `results_released`:

```sh
refused 409 examination_published "$PROVATIA_PLATFORM_URL/v1/examinations/$resit" \
  --request PATCH --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "If-Match: $(tag_of "$PROVATIA_PLATFORM_URL/v1/examinations/$resit")" \
  --header "Content-Type: application/merge-patch+json" --data '{"attempt_limit": 2}'
```

A question, or the scoring of the test, that turns out wrong once the examination is published is corrected by a [rescoring](results.md#rescoring-an-examination), whether anyone has started or not.

A draft changed while its publication waits for the kernel is not published: the publication is refused with 409 and `examination_changed`, and repeated publishes the draft as changed.

## Safe Exam Browser

An examination whose attempts are taken in [Safe Exam Browser](https://safeexambrowser.org/developer/overview.html) states `safe_exam_browser` as `true`, which only a draft changes, with admission by an invigilator, who resumes what the browser's check suspends, and lists as `browser_exam_keys`, by its publication, from 1 to 20 Browser Exam Keys of 64 hexadecimal digits, one for each version of the browser its candidates run, since anyone who reads the configuration computes its Config Key. `admitted_by` as `automatic` is refused with 422 naming `/safe_exam_browser`, a key of another length naming it, as `/browser_exam_keys/0`, and a publication without a key, or a change that leaves a published examination none, naming `/browser_exam_keys`. The keys change until the close, in the kernel's delivery first, so that both services accept a key added from then.

The browser computes a key from its own code and the configuration, so staff download the draft's configuration, open it in each version on a reference computer, and list the keys computed by a change of the draft: a request that creates an examination takes none. The keys count as those of the configuration downloaded last before they were listed. Another `device_check` or `test` can change the configuration, and so does the quit password that is drawn anew [once the key is lost](../operating.md#losing-a-key). The publication is then refused with 422 naming `/browser_exam_keys`, until the configuration is downloaded again and the keys computed from it are listed. A key listed before that download is refused beside the new ones, naming it.

Its publication writes its configuration: a property list of plain data, gzip compressed after the prefix `plnd` and compressed again ([File Format](https://safeexambrowser.org/developer/seb-file-format.html)), whose start page is the entry page of the candidate interface, whose quit page is `/candidate/quit.html`, which sends the keys in its requests' headers, which allows the candidate interface and the kernel alone, whose `examKeySalt` is the examination's own, so that its Browser Exam Keys open no other examination, which leaves candidates the clipboard, which allows the microphone where the test holds a recording interaction or `device_check` is `sound_and_microphone`, and never the camera, and which lets candidates choose a file of the computer where the test holds an upload interaction. On Windows, the browser stays on the usual desktop, whose shell it ends and where it hides the windows of other programs, since a screen reader says nothing on a desktop of the browser's own. Safe Exam Browser for macOS gives what the configuration allows to every page, and the browser for Windows gives both to every page whatever it says, so the candidate pages' permissions policy, `microphone=(self), camera=()`, bounds them: the player gives the microphone to the recording interaction's frame alone. The examination then gives the configuration's `config_key`, which the delivery holds with the Browser Exam Keys ([Safe Exam Browser](../kernel-api/candidate.md#safe-exam-browser)).

`GET /v1/examinations/{examination}/safe-exam-browser-configuration` downloads the configuration, `application/seb`: with `examinations:write` from the draft until `closes_at`, a draft's as its publication will write it, to compute the keys; with `examinations:read` alone from 30 minutes before `opens_at` until `closes_at`, so that staff open the browser with it on each computer before candidates come. At another time it is refused with 409 and `configuration_not_served`. [Conventions](conventions.md#safe-exam-browser) says what a candidate's requests carry then.

The reference computer shows the key under "Exam": on macOS in the browser's settings, on Windows in the SEB Configuration Tool, which is installed beside the browser. The builds for 32-bit and for 64-bit Windows compute different keys. The browser starts in no virtual machine, and on Windows neither over Remote Desktop nor beside a second screen.

### Quit password

A candidate leaves the browser by the quit link of the end page, which asks nothing. Before that, the browser quits only for who types the examination's quit password, and it locks a session that was broken off, as by switching the computer off, until the same password is typed. The configuration holds the password's SHA-256.

`GET /v1/examinations/{examination}/safe-exam-browser-quit-password`, with `invigilation:write`, answers with the password, such as `{ "quit_password": "k7m2-qxr9-4tnd" }`, typed as it is written, with its hyphens. It is drawn for the draft and stays the same, since another would make another configuration, with other keys. Each read is recorded as `examination.disclose_quit_password`. It is refused with 409 and `no_quit_password` for an examination not taken in Safe Exam Browser.

## Context of the attempts

An examination may state as `context_values` what the items of its test read of whom it is held for, when it is created or by a change until it is closed: the value of each context variable, by the variable's identifier, in the JSON binding of QTI values, at most 65,536 bytes of JSON and 1,000 values of JSON in all. Each attempt started from then on is given them, with the entry's [room](#rooms) as the environment identifier.

A change merges `context_values` as it does the examination's members: a variable it names takes the value given, one it names with `null` is removed, and the others stay. Since a merge keeps the members of a value too, a value of another base type replaces the earlier one in two changes, of which the first removes the variable.

A value is checked against the test version's declarations, which the platform reads from the kernel's [description](../kernel-api/content.md#descriptions) once for each version, as the kernel checks it when an attempt starts. A value of `QTI_CONTEXT`, of a variable neither the test nor an item of it declares, or that is not the binding of a value of each declaration of its variable is refused with 422 and `invalid_request`, naming it, such as `/context_values/COHORT`; so is one a change of a draft's test leaves undeclared. Of a variable that chooses test parts, which `candidate_needs` names, a value that holds anything but the identifiers of these parts is refused too, with the parts in `detail`, since the kernel would present nothing for a misspelt one. The Mars test declares no context variable, so it refuses `COHORT`:

```sh
curl "${curl_options[@]}" "$PROVATIA_PLATFORM_URL/v1/examinations/$resit" \
  --request PATCH --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "If-Match: $(tag_of "$PROVATIA_PLATFORM_URL/v1/examinations/$resit")" \
  --header "Content-Type: application/merge-patch+json" \
  --data '{"context_values": {"COHORT": {"base": {"string": "B2"}}}}' | jq '{status, code, errors}'
```

```json
{
  "status": 422,
  "code": "invalid_request",
  "errors": [{ "field": "/context_values/COHORT", "detail": "neither the test nor an item of it declares this context variable" }]
}
```

An entry may state values of its own, in the place of the examination's for each variable it names, such as the subjects its candidate chose, of a test whose test parts have pre-conditions on them: `PATCH /v1/examinations/{examination}/entries/{entry}`, with `entries:write`, merges `context_values` into the entry's as a change of the examination does, at most 4,096 bytes of JSON and 100 values in all, until its attempt starts, each checked as the examination's are. The audit trail holds `entry.update`, with no event. The Mars test declares no `SUBJECTS`:

```sh
entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" | jq --raw-output '.data[0].id')
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$entry" \
  --request PATCH --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "If-Match: $(tag_of "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries/$entry")" \
  --header "Content-Type: application/merge-patch+json" \
  --data '{"context_values": {"SUBJECTS": {"list": {"identifier": ["physics", "biology"]}}}}'
```

The same request gives an entry time of its own, as `additional_seconds`: the whole seconds its attempt adds to the maximum time of each timed unit it names, the test or a test part, section, or item reference by its identifier, those of its section documents included, in place of what the candidate's PNP document adds there, up to 100 units ([Accommodations](../kernel-api/accommodations.md#additional-testing-time)). A unit the test does not hold, and the test, a part, or a section without a time limit, which `timed_units` of [the test](item-bank.md#the-tests) leaves out, are refused with 422, each named, such as `/additional_seconds/P3`. The time and the values change only until an attempt of the entry starts, and are refused after with 409 and `attempt_started`; so is a change while the entry's start waits for the kernel, which has read them, so that no change is lost. Once a start has failed, or 60 seconds after it began where it was given up, as when the candidate's browser leaves, a change asks the kernel first whether it started the attempt, and is refused so when it did, and otherwise made:

```json
{ "additional_seconds": { "P1": 1800, "P2": 300 } }
```

A later `{"additional_seconds": {"P1": null}}` removes those of `P1` and leaves those of `P2`, and `{"additional_seconds": null}` removes all.

A test may need more of each candidate than their answers: `candidate_needs` of the examination, as of [the test](item-bank.md#the-tests), names as `parts` the test parts that a candidate chooses among, each with the `variable` whose value holds the identifiers of those they chose, says in `every_part_chosen` whether the test has no other part, and names as `scores` the [scores from elsewhere](results.md#scores-from-elsewhere). Of the entries that are not withdrawn, the examination counts those that hold no score, as `missing` of each, and those that take each number of chosen parts, as `parts_taken`, such as `[{ "parts": 2, "entries": 485 }, { "parts": 0, "entries": 15 }]`. It is absent while the kernel does not describe the test. A candidate for whom the variable holds nothing takes none of the parts whose condition also asks whether it does, and each of the others, since a condition without an answer keeps nobody from a part. Whoever takes none, of a test that has no other, has nothing to start, and their start is refused with 409 and `nothing_presented` until staff give the entry a part.

A publication checks the context values of every entry, its units, and its scores again, as a change of the draft's test may leave some that the new version does not hold, and refuses with 422, naming each, such as `/entries/{entry}/additional_seconds/P1`. Should the kernel still refuse a start for them, it is refused with 409 and `examination_settings_refused`, and the entry stays admitted with no attempt until they are corrected. An author tries the values in a [preview](item-bank.md#previewing-content) before. The values enter the kernel, which holds no personal data, so they state nothing that names a candidate.

## Closing an examination

From `closes_at` no attempt starts, and within 60 seconds every entry that waits with no open attempt is `refused`, and every one admitted with none is `absent`, or either is `completed` after an earlier attempt; an attempt open then goes on, and its candidate may be admitted to it again. A published examination is closed within 60 seconds of the first of these:

| When | The attempts still open |
|---|---|
| `closes_at` has passed and no attempt is open | None |
| The kernel has closed the delivery, as it does at `ends_at` | The kernel completes them by its own clock |
| A request closes it | Terminated |

`POST /v1/examinations/{examination}/close`, with `examinations:write`, closes a published examination. The kernel closes its delivery and terminates every attempt of it in progress or suspended, an attempt completed meanwhile counting as terminated; then every waiting entry is `completed` when it has made an attempt and `refused` otherwise, and the examination becomes `closed`. A closed examination is answered as it is, so that a close repeated after a failure closes it once, and a draft is refused with 409 and `examination_not_published`:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/close" | jq '{state}'
refused 409 examination_not_published "$PROVATIA_PLATFORM_URL/v1/examinations/$draft/close" \
  --request POST --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

```json
{ "state": "closed" }
```

A closed examination takes no entry, refused with 409 and `examination_closed`:

```sh
refused 409 examination_closed "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/entries" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json "{\"candidate_records\": [\"$record\"]}"
```

## Deleting an examination

`DELETE /v1/examinations/{examination}` deletes a draft at a request with `examinations:write`, and at one with `records:delete` a closed examination with its entries, access codes, responses to mark, marks, and score reports, whose numbers are then answered as unknown, and with its delivery in the kernel, whose attempts and results no request retrieves from then on. The audit records and the events of the examination stay, and the audit trail holds `examination.delete`, with the event `examination.deleted`:

```sh
spare=$(held "Mars, spare" "$record")
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$spare/close" >/dev/null
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/examinations/$spare"
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/examinations/$spare" --cookie "__Host-provatia-staff-session=$session"
staff "$PROVATIA_PLATFORM_URL/v1/audit-records?resource=$spare" | jq --exit-status '[.data[].action] | index("examination.publish") != null' >/dev/null
```

The examination is gone with the answer, however many entries it has: no request, list, or export finds anything of it. The request goes on removing its rows from the database for 5 seconds, 1,000 entries at a time, and the [queue](../platform.md#queued-work) removes those left.

A published one is refused with 409 and `examination_published`: it is closed first. A closed one whose results are issued as score reports, read alone with `records:delete`, says how many its deletion would erase, as `score_reports_issued`.

## Retention of closed examinations

Closed examinations stay until somebody deletes them, unless an administrator gives them a retention (`specs/platform/examinations` "Retention of closed examinations"). `PATCH /v1/organization`, an administrator's alone, sets `examination_retention_days`, from 30 to 3,650, the days after its close at which each closed examination is deleted, and `null` takes it away. Nothing is deleted sooner than 7 days after the last change, a longer retention included, so a retention given by mistake is taken away in time:

```sh
change "$PROVATIA_PLATFORM_URL/v1/organization" --data '{"examination_retention_days": 365}' \
  | jq 'del(.photo_retention_days)'
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit" | jq --exit-status '.deletes_at != null' >/dev/null
change "$PROVATIA_PLATFORM_URL/v1/organization" --data '{"examination_retention_days": null}' >/dev/null
```

```json
{
  "examination_retention_days": 365,
  "next_examination_deletion": {
    "deletes_at": "2028-01-11T10:02:17.482Z",
    "examination": "exm_01m92pkxq2ebc9va3d6mefk9v4",
    "title": "Mars",
    "count": 2
  }
}
```

| Member | Says |
|---|---|
| `next_examination_deletion` | The closed examination deleted first, from when, and the `count` of those deleted within 24 hours from then, it included; `null` when none is to be |
| `deletes_at` of an examination read alone | From when a closed examination is deleted; absent while closed examinations stay |

No examination is excepted: whoever needs one for longer raises the retention for all, or takes an [export of its results](results.md) first.

The deletion leaves what a [request's](#deleting-an-examination) does, and erases each candidate record it leaves without an entry and in no group, as `DELETE /v1/candidate-records/{record}` does. The audit trail holds `examination.expire` and `candidate.expire`, in the name of the administrator who last set the retention, and the event is the same `examination.deleted`. When the kernel or an instance fails half-way, the next run goes on, and an examination whose results the kernel has deleted goes though the retention was taken away meanwhile.
