# Invigilation

How an invigilator, or a proctoring service with a platform credential, follows the attempts of an examination, intervenes in them, and records incidents, which `specs/platform/invigilation` requires.

The examination of this page enters Ani Wulandari, who is admitted and starts her attempt, and Budi Santoso, who is absent:

```sh
hall=$(held "Mars, examination hall" "$record" "$budi")
hall_code=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/access-codes" \
  | jq --raw-output '.data[] | select(.reference == "2027-0041") | .access_code')
hall_entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries" \
  | jq --raw-output '.data[] | select(.reference == "2027-0041") | .id')
hall_token=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$hall_code\"}" | jq --raw-output '.entry_token')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/admission" >/dev/null
api --request POST "$PROVATIA_PLATFORM_URL/v1/entry/attempts" --header "Authorization: Bearer $hall_token" >/dev/null
```

## Observing an examination

`GET /v1/examinations/{examination}/observation`, with `invigilation:read`, lists every entry with its state, a page at a time, and one that waits for admission with the time it began to as `waiting_began_at`, and, to a request with `admission:write`, with whether its candidate record holds a [photo](candidates.md#photos) as `has_photo`. An entry with an open attempt has it as the kernel held it at most 2 seconds before: its state, the items presented and responded to, the seconds left in each active timed unit, named by the unit's QTI identifier, and `seconds_left` before the attempt ends, in the first of them or until the examination's `ends_at`. None is more than the time until `ends_at`, whatever was granted, and an attempt that neither limits has no `seconds_left`. No member holds the test's content or a unit's title, and the candidate's name and reference are given to a request that also has `candidates:read`. A `room` limits it to that [room](examinations.md#rooms)'s entries, and each entry is given with its `room`; a `standing` to those that stand so, and `starts_with` to those whose candidate's name or reference starts with the text, compared without regard to case:

| `standing` | The entries |
|---|---|
| `waiting` | That wait for admission, also with an attempt open at another computer |
| `suspended` | Admitted, whose open attempt the kernel holds suspended for another reason than a break |
| `on_break` | Admitted, whose candidate is on a [break](../kernel-api/candidate.md#taking-a-break) |
| `writing` | Admitted, whose open attempt is not suspended |
| `not_started` | Admitted, with no open attempt |
| `absent`, `refused`, `completed`, `withdrawn` | In that state |

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/observation" | jq '.data[0]'
```

```json
{
  "id": "ent_01m9x6ggw8ery8v38can10tgrf",
  "candidate_record": "cnd_01m9x6ge70eds963mtvkxb82bn",
  "name": "Ani Wulandari",
  "reference": "2027-0041",
  "entry_number": 731604,
  "room": null,
  "state": "admitted",
  "attempt": {
    "id": "att_01m9x6ggzcezvafbgc2q9pabp7",
    "state": "in_progress",
    "items_presented": 0,
    "items_responded": 0,
    "remaining_times": [{ "identifier": "examination-mars", "seconds": 5399.97 }],
    "seconds_left": 5399.97
  }
}
```

The observations asked for within 2 seconds share one reading of the kernel's list of open attempts, unless an attempt was admitted or intervened in meanwhile through the same instance, which the next observation shows. An attempt completed or erased since has no `attempt`, and its entry is `completed` once the assessment platform has followed the kernel. An observation is refused with 503 and `kernel_unavailable` when the kernel does not answer; a page without an open attempt is answered from the platform's database.

`GET /v1/examinations/{examination}/observation/counts` counts the entries that stand each way, limited to a `room` when given, with the most `seconds_left` of an attempt in progress, as `longest_remaining_seconds`, and the QTI identifiers of the timed units active in the open attempts, from the same reading of the kernel. Of the `absent`, those are `still_to_come` whose access code is accepted now, by the [hours of their room](examinations.md#rooms). A screen of the room reads the counts, those who need the invigilator, and the page it shows, and nothing of the other entries:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/observation/counts" | jq '{waiting, suspended, writing, timed_units}'
```

```json
{ "waiting": 0, "suspended": 0, "writing": 1, "timed_units": ["examination-mars"] }
```

`GET /v1/examinations/{examination}/entries/{entry}/observation` gives one entry alone in the same form, with its attempt as the kernel holds it now:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/observation" \
  | jq '[.state, .attempt.state, .attempt.remaining_times[0].identifier]'
```

```json
["admitted", "in_progress", "examination-mars"]
```

An attempt suspended because a request of its candidate came from outside [Safe Exam Browser](admission.md#safe-exam-browser) gives `suspension_reason` as `safe_exam_browser_required` while it is suspended, which the invigilation screen says. One whose candidate is on a break gives `break` there, and the break as `break`, with when it started and, where the examination states [`break_minutes`](examinations.md), the seconds left of the attempt's breaks, after which the attempt goes on by itself:

```json
{ "state": "suspended", "suspension_reason": "break", "break": { "started_at": "2027-01-11T09:40:00Z", "seconds_left": 360 } }
```

An observation says nothing else of what the candidate's PNP document grants.

## Suspending and resuming an attempt

With `invigilation:write`, `POST /v1/examinations/{examination}/entries/{entry}/suspension` suspends the entry's open attempt, as when the candidate is taken ill: its time stops, and the kernel refuses its candidate's requests until `POST /v1/examinations/{examination}/entries/{entry}/resumption` lets it go on with the time it had. Each answers with the [entry](examinations.md#entries), as every action on an entry does, and its [observation](#observing-an-examination) shows the attempt:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/suspension" | jq '.state'
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/observation" | jq '.attempt.state'
refused 409 attempt_suspended "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/suspension" \
  --request POST --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/resumption" >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/observation" | jq '.attempt.state'
```

```json
"admitted"
"suspended"
"in_progress"
```

Both act on a break too: a resumption ends it, and a suspension takes it over, so that the candidate cannot return until the attempt is resumed, and the time from then on counts as no break.

An entry without an open attempt is refused with 409 and `no_open_attempt`, and one whose examination is closed with `examination_closed`, as every intervention on this page is.

## Granting time

`POST /v1/examinations/{examination}/entries/{entry}/time`, with `seconds` from 1 to 86,400, adds time to the maximum time of the test, or of the timed unit whose QTI identifier `unit` gives, on top of any granted before:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/time" --json '{"seconds": 600}' >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/observation" \
  | jq --exit-status '.attempt.remaining_times[0].seconds > 5400' >/dev/null
refused 409 no_time_limit "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/time" \
  --json '{"seconds": 600, "unit": "S9"}' \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

A grant repeated without an [idempotency key](conventions.md#idempotency) adds its time again.

## Intervening in every attempt

`POST /v1/examinations/{examination}/suspension` suspends every attempt in progress, as at a fire alarm, `POST /v1/examinations/{examination}/resumption` resumes every suspended one, one suspended before the examination was included, but none whose candidate is on a break, whose time would run while they are away, and `POST /v1/examinations/{examination}/time` grants time to every open attempt. A body that names a `room`, such as `{"room": "Lab 2"}`, acts on the attempts of that room alone, and a staff member [bound to rooms](staff.md#assignments) acts on those of their rooms alone. Each acts on the attempts as they stand when it is carried out, one opened since a screen last counted them included. Only a suspension of every room holds each [start](admission.md#starting-the-attempt), until the resumption of every room, also where each attempt was resumed by itself before, and the counts of the observation say so as `examination_suspended`; an attempt whose start the kernel is making meanwhile is suspended with the others, before its candidate reaches a question. The answer holds the number of attempts changed and each entry whose attempt could not be, with the code and the detail of the problem an intervention in it alone would have been answered with; an attempt that stands so already, as one suspended before, is in neither:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/suspension"
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/resumption" >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/time" --json '{"seconds": 300}' | jq --exit-status '.changed == 1' >/dev/null
```

```json
{ "changed": 1, "not_changed": [] }
```

Once the kernel does not answer for one attempt, those not yet asked for are given the reason `kernel_unavailable`. A suspension or a resumption is then repeated with another key, or none, and acts on the attempts left. A grant is repeated for each entry the answer names whose attempt an observation shows without the time, since one of the whole examination would add it again to the attempts that have it; a request whose own answer was lost is repeated with its key, which adds no time twice.

## Incidents

`POST /v1/examinations/{examination}/entries/{entry}/incidents`, with `invigilation:write`, records what happened to an entry, in an examination of any state, so that one reported the day after a close is kept too. The incident names its recorder and the entry's attempt open at that time, if one was:

| Member | Holds |
|---|---|
| `text` | 1 to 2,000 characters |
| `occurred_at` | When it occurred: the time of the request when omitted, and when it is up to a minute later, as by a clock that is ahead; a later one is refused |
| `severity` | From 0 to 1, when the recorder rates it |
| `code` | At most 100 characters, such as a proctoring service's |

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/incidents" \
  --json '{"text": "Mobile telephone on the desk", "severity": 0.4, "code": "telephone"}'
```

```json
{
  "id": "inc_01m9x9tx3rerrt8xyhgjmxstfq",
  "entry": "ent_01m9x9tvbje2m99x14pryzvhcb",
  "attempt": "att_01m9x9tvq2e7tw3gk5x8zbb0hq",
  "text": "Mobile telephone on the desk",
  "severity": 0.4,
  "code": "telephone",
  "occurred_at": "2026-12-15T16:51:09.041248Z",
  "recorder": "stf_01m9x9spm8emgvtaa9hdfpw69t",
  "recorded_at": "2026-12-15T16:51:09.048944Z"
}
```

`GET /v1/examinations/{examination}/incidents`, with `invigilation:read`, lists the examination's incidents by the time they occurred, a page at a time, limited to those of one entry by `entry`, each with its candidate's `name` and `reference` for a request that also has `candidates:read`:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/incidents?entry=$hall_entry" | jq --exit-status '.data | length == 1' >/dev/null
```

In an examination with [rooms](examinations.md#rooms), an invigilator or a coordinator who is not an administrator lists the incidents of the entries their assignments cover, and is refused those of another entry with 403 and `not_assigned`.

No request changes or deletes an incident: another corrects it, and both are listed. An incident goes with its entry, at the erasure of the candidate record or the deletion of the examination. The text may hold personal data, so neither the audit record, `incident.record`, nor the event, `incident.recorded`, holds it.

## Terminating an attempt

`POST /v1/examinations/{examination}/entries/{entry}/termination` completes the open attempt with the responses saved so far, as of a candidate removed from the room. The entry becomes `completed` as after any [completion](admission.md#completion), once the platform has followed the kernel's event of it, so the answer, the entry, still has `attempt_open`:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/termination" | jq '.attempt_open'
```

```json
true
```

Each intervention leaves an audit record whose resource is the attempt, `attempt.suspend`, `attempt.resume`, `attempt.grant_time`, or `attempt.terminate`. The completion of an attempt by a move leaves the `entry.move` of the move alone.

Termination is the measure for misconduct, and its attempt has no [score report](results.md#score-reports) and leaves its entry without a [rank](results.md#rank). A candidate who cannot go on for another cause, as one taken ill, is [moved](examinations.md#moving-an-entry) to a make-up examination instead, which completes the attempt with no termination.

## Report of an examination

From the close, `GET /v1/examinations/{examination}/report`, with `invigilation:read`, returns the examination's report; before it, 409 and `examination_not_closed`:

| Member | Holds |
|---|---|
| `attendance` | Each entry, in the order of its number, with its `room`, its `state`, the `started_at` and `completed_at` of each of its attempts, and the examination it was `moved_to`; its candidate's `name` and `reference` only to a request that also has `candidates:read`, as a proctoring service's has not |
| `happenings` | The releases of its [start code](admission.md#start-codes), the refusals, `entry.refused`, of an invigilator and of the end of admission, the suspensions, resumptions, grants of time, terminations, incidents, moves, [withdrawals](examinations.md#withdrawal), reinstatements, and [breaks](../kernel-api/candidate.md#taking-a-break), in the order of time, each with its `actor`; a break, `break.taken`, stands at the time it started, with its `ended_at` and who `ended_by` names: the `candidate`, the `kernel` at the limit or at an end of the attempt, or who resumed, suspended, or terminated the attempt; the completion of an attempt by a move is the move's |
| `signatures` | Each signature, with the `name` its staff member had as they signed, which stays when theirs is changed or [removed](staff.md#removing-a-name), `signed_at`, and `current`, whether the report still holds what was signed |

`POST /v1/examinations/{examination}/report/signatures`, with `invigilation:write`, signs the report as the staff member of the staff session read it, which its `ETag` names in `If-Match` as for a [change](conventions.md#changes), and returns it: one that has changed since is refused with 412 and `precondition_failed`. The signature records the SHA-256 digest of the report, the names and references of its candidates included, without its signatures and the `to_entry` of its moves. A staff member signs again only once the report has changed since their last signature, which stays: a signature of an unchanged report records nothing. A platform credential is refused with 403 and `staff_member_required`, and no operation removes a signature. An incident recorded, an entry withdrawn, or a candidate renamed after the close changes the report, so each signature made before reads as `current` false.

The report of one [room](examinations.md#rooms) alone, with `?room=`, is there as soon as the room is over: its hours have ended, and none of its entries waits or writes. Until then it is refused with 409 and `room_not_finished`. It holds the room's entries and what happened to them, and is signed with the `room` in the body, so that nothing that happens elsewhere changes what was signed:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/report?room=Lab%202" | jq '{room, entries: (.attendance | length)}'
```

```json
{ "room": "Lab 2", "entries": 1 }
```

The report of the examination holds the signatures of its rooms too, each with its `room`. Who is assigned to rooms alone reads and signs theirs, and is refused the whole with 403 and `not_assigned`.

## Record of an entry

`GET /v1/examinations/{examination}/entries/{entry}/record`, with `invigilation:read`, tells what happened to an entry in one list, in order of time, so that a disputed attempt can be reconstructed. Each member of `happenings` has its time, its `type`, and its `actor`:

| `type` | What happened | `actor` |
|---|---|---|
| `entry.waiting` | An access code made the entry wait | `candidate` |
| `entry.admitted`, `entry.refused` | An admission, a readmission, or a refusal | Who admitted or refused, `candidate` under [automatic admission](admission.md#automatic-admission), or `assessment_platform` at the end of admission |
| `entry.withdrawn`, `entry.reinstated` | A [withdrawal](examinations.md#withdrawal) or a reinstatement, with the reason, where one was given, in `stated_reason` | Who asked for it |
| `incident.recorded` | An incident, at the time it occurred, with the incident in `incident` | Its recorder |
| `entry.moved` | A [move](examinations.md#moving-an-entry) to another examination, or to this one, with the move in `moved`, whose `to_entry` is `null` once the entry it added was deleted; it stands for the completion of the open attempt | Who moved it |
| A kind of the kernel's [activity trail](../kernel-api/attempts.md#activity-trail), such as `item_viewed`, `response_saved`, or `suspended` | What the trail of an attempt records, with its item and the item's `number` in the test, its unit, its seconds, and the `reason` of a suspension; a break is `suspended` and `resumed` with the reason `break`, unless another suspension or the completion ended it | `candidate`, `kernel`, or, for an intervention, who asked for it |

A break is no incident, and no result, export, rank, score board, or score report tells of one.

A code accepted after the end of admission, which only reads the entry, is not in the record.

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$hall/entries/$hall_entry/record" | jq '[.happenings[].type]'
```

```json
[
  "entry.waiting",
  "entry.admitted",
  "suspended",
  "resumed",
  "time_granted",
  "suspended",
  "resumed",
  "time_granted",
  "incident.recorded",
  "terminated",
  "attempt_completed"
]
```

A termination the close of the examination made has the actor `assessment_platform`. The times of the trail are the kernel's clock's, and the others the platform's, so two that are less apart than the clocks are may be listed in either order.
