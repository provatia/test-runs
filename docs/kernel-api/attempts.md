# Attempts

Starting a candidate's attempt at a delivery, observing it, intervening in it, issuing its candidate session tokens, reading its activity trail, and erasing a candidate, which `specs/kernel/attempts` requires.

```mermaid
stateDiagram-v2
  [*] --> in_progress: started
  in_progress --> suspended: suspended by a client, by a request from outside Safe Exam Browser, or for a break the candidate takes
  suspended --> in_progress: resumed by a client, or at the end of a break by the candidate or its limit
  in_progress --> completed: ended by the candidate, the test ends, terminated by a client, or the delivery ends
  suspended --> completed: terminated by a client, or the delivery ends
```

The shell blocks of this page continue the walk-through of the [API guide](README.md#an-attempt-from-import-to-result), in its delivery of the planets test, as a proctoring tool would.

## Starting an attempt

A client starts an attempt for a candidate, whom it names by an identifier of its own choosing, from 1 to 255 characters. The kernel stores nothing else about the candidate:

```http
POST /v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29/attempts
Content-Type: application/json

{ "candidate": "candidate-7f3a" }
```

The answer is `201 Created` with the attempt and a candidate session token:

```json
{ "attempt": { "id": "att_01m92qk88xekcvsskd1yrmwf1d", "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29", "candidate": "candidate-7f3a", "preview": false, "state": "in_progress", "position": "I1", "remaining_times": [], "items_presented": 0, "items_responded": 0, "created_at": "2026-12-05T09:12:08.733905Z" }, "candidate_session_token": { "token": "ten_01m92pkxq2ebc9va3d6mefk9v4_<64 hexadecimal digits>" } }
```

The request may also give the context the attempt's items read: an environment identifier, which becomes the field `environmentIdentifier` of `QTI_CONTEXT`, and values of context variables the test or its items declare, each in the JSON binding of QTI values. The kernel sets the fields `testIdentifier` and `candidateIdentifier` itself, from the test's QTI identifier and the candidate's identifier, and refuses a value of `QTI_CONTEXT`, a value of a variable neither the test nor an item of it declares, and one of another type, naming each in `errors`:

```json
{ "candidate": "candidate-7f3a", "environment_identifier": "lab-3", "context_values": { "COHORT": { "base": { "string": "B2" } } } }
```

The request may also give the candidate's PNP document, which applies to the attempt alone, as [Accommodations](accommodations.md) describes.

A proctoring tool starts an attempt in a test centre's lab, and keeps the candidate session token for the candidate's player:

```sh
started=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-5c1d", "environment_identifier": "lab-3"}')
proctored=$(jq --raw-output '.attempt.id' <<<"$started")
proctored_token=$(jq --raw-output '.candidate_session_token.token' <<<"$started")
jq --exit-status '.attempt | .state == "in_progress" and .position == "I1"' <<<"$started" >/dev/null
```

When the candidate already has an open attempt in the delivery, whether the delivery is open or closed, the answer is `200 OK` with that attempt in its current state and a new candidate session token; no second attempt is started, and the attempt stays as it was started: the request's environment identifier, context values, PNP document, additional seconds, and `preview` are checked as for a new attempt, and give it nothing. A [closed delivery](deliveries.md#closing-a-delivery) starts no new attempt, and neither does one whose last [scheduled test part](deliveries.md#the-schedule-of-test-parts) has closed. A candidate whose attempts are all completed gets a new attempt: the kernel does not decide who may attempt a delivery or how often.

## Observing attempts

`GET /v1/attempts/<attempt>` returns an attempt as it stands, and `GET /v1/deliveries/<delivery>/attempts` lists a delivery's attempts, a page at a time, as a proctoring tool monitors an examination. `candidate` limits the list to one candidate's attempts and `state` to those in one state:

```http
GET /v1/deliveries/dlv_01m92q79rwft48nwwxbdjt2j29/attempts?state=in_progress
```

```json
{ "data": [ { "id": "att_01m92qk88xekcvsskd1yrmwf1d", "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29", "candidate": "candidate-7f3a", "preview": false, "state": "in_progress", "position": "I2", "remaining_times": [ { "unit": "test", "identifier": "planets", "title": "Planets", "seconds": 1094.207 } ], "items_presented": 2, "items_responded": 1, "created_at": "2026-12-05T09:12:08.733905Z" } ] }
```

The tool lists the attempts in progress, once the candidate's player has presented the first item:

```sh
api "$PROVATIA_URL/v1/attempts/$proctored/item" --header "Authorization: Bearer $proctored_token" >/dev/null
api "$PROVATIA_URL/v1/deliveries/$delivery/attempts?state=in_progress" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  | jq --exit-status --arg attempt "$proctored" \
    '.data | map(select(.id == $attempt)) | .[0] | .position == "I1" and .items_presented == 1' >/dev/null
```

A list shows an attempt whose time is up as it was until the kernel has completed it, about a second later, or longer where many are up at once. Retrieving the attempt completes it first.

| Member | Holds |
|---|---|
| `position` | The key of the item the candidate is at, as the [item view](candidate.md#the-current-item) gives it, while the attempt is open and awaits neither a stage nor the opening of a test part |
| `remaining_times` | The time left in each active timed unit, in the order and with the `unit`, `identifier`, `title`, and `seconds` the candidate is told ([The attempt in every response](candidate.md#the-attempt-in-every-response)), and also the `title` of an item, and a section whose `visible` is false, neither of which the candidate is told, since time is granted to any unit |
| `items_presented` | The items presented to the candidate so far |
| `items_responded` | The items whose session holds a response the candidate gave by a save, an upload, a play, or an end-attempt interaction: a response variable with a value other than NULL, its default only once the candidate has saved it. An item whose response is cleared no longer counts. Whether an item was skipped is another question, which QTI 3.0.1 answers by the value alone (information model, section 7.19.6, `allow-skipping`): where skipping is not allowed, a default is refused though the candidate chose it |
| `suspension_reason` | While the attempt is suspended for a reason ([Suspending and resuming](#suspending-and-resuming)), the reason: `safe_exam_browser_required`, or `break` for a [break](candidate.md#taking-a-break) of the candidate |
| `break` | While the candidate is on a break, when it `started_at` and, where the delivery limits breaks, the `seconds_left`, to the millisecond, before the kernel ends it |
| `pnp_document` | The PNP document the attempt was started with, as the client sent it, absent for an attempt without one and in a list ([Accommodations](accommodations.md#returning-the-pnp-document)) |

## Suspending and resuming

A client suspends an attempt in progress, as a proctor does for an incident or to grant a break, and resumes it later:

```http
POST /v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/suspension
```

The answer is the attempt, `suspended`:

```sh
api --request POST "$PROVATIA_URL/v1/attempts/$proctored/suspension" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "suspended"' >/dev/null
refused 409 attempt_suspended "$PROVATIA_URL/v1/attempts/$proctored/item" \
  --header "Authorization: Bearer $proctored_token"
api --request POST "$PROVATIA_URL/v1/attempts/$proctored/resumption" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "in_progress"' >/dev/null
```

A client that suspends an attempt because a request of its candidate came from outside [Safe Exam Browser](candidate.md#safe-exam-browser), as the assessment platform does for an entry token, sends `{"reason": "safe_exam_browser_required"}`; the attempt then gives `suspension_reason` while it is suspended, as one the kernel suspended for that reason does, and its trail and event carry the reason.

While suspended, its time stands still, and it refuses every candidate request but reading its state with `attempt_suspended`; a candidate's waiting request returns at once with the new state. `POST /v1/attempts/<attempt>/resumption` returns it to `in_progress` with the time it had left, at the same item. An attempt that awaits a stage of an adaptive section is suspended too: it still awaits the stage, takes it if it arrives, and once resumed presents it, or awaits it again ([Deliveries](deliveries.md)). Suspending an attempt that is suspended is refused with `attempt_suspended`, resuming one in progress with `attempt_not_suspended`, and either on a completed attempt with `attempt_not_in_progress`. Each records an [event](events.md#event-types) naming the credential.

A client that resumes an attempt whose candidate is on a [break](candidate.md#taking-a-break) ends the break. One that suspends it takes the suspension over: the break ends, the attempt stays suspended, without `suspension_reason` or with the one the client gives, and the candidate waits for the client to resume it.

## Granting time

A client adds time to the maximum time of one timed unit of an open attempt, suspended or not, naming the unit by its QTI identifier: the test, a test part, a section, or an item reference with a maximum time, or both where the test shares its identifier with one of these:

```http
POST /v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/time
Content-Type: application/json

{ "unit": "planets", "seconds": 600 }
```

The answer is the attempt, the unit's `seconds` in `remaining_times` increased by the seconds granted, which add to any granted before. One request grants from 1 to 86,400 seconds, a day, a bound chosen so that a mistyped number cannot extend an examination by years; a longer extension takes several requests. A unit with no maximum time, and an identifier that names no unit of the test, are refused with `invalid_request` naming `/unit`; `seconds` out of that range, or a grant after which the unit's time would end past the end of the year 9999, the latest moment the kernel's clock names, counted from the grant with the time left in a unit the candidate is in and with the whole maximum time, grants included, of a unit the candidate is not in, with `invalid_request` naming `/seconds`; a unit that has ended, that the candidate has left and cannot return to, or that the attempt does not present with `timed_unit_ended`, since it would give the candidate no time; a completed attempt with `attempt_not_in_progress`. The planets test sets no maximum time, so its test is granted none:

```sh
refused 422 invalid_request "$PROVATIA_URL/v1/attempts/$proctored/time" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json '{"unit": "planets", "seconds": 600}'
```

## Terminating an attempt

`POST /v1/attempts/<attempt>/termination` completes an open attempt, suspended or not, with the responses recorded so far: every item session closes, the responses of items not submitted are processed, outcome processing runs, and the [result](results.md#the-result-of-an-attempt) is created. The candidate's position changes with `position_change` `terminated`, and `attempt.completed` names the credential. It also ends an attempt whose stored order of items or position is not one its test can give, and whose candidate gets a 500 to every request. A completed attempt is refused with `attempt_not_in_progress`:

```sh
api --request POST "$PROVATIA_URL/v1/attempts/$proctored/termination" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status '.state == "completed"' >/dev/null
refused 409 attempt_not_in_progress "$PROVATIA_URL/v1/attempts/$proctored/termination" \
  --request POST --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

## Limiting a candidate's attempts

The kernel starts an attempt for any candidate in an open delivery; a client that allows a number of attempts counts them itself before it starts one. This function starts an attempt for a candidate unless the candidate has completed `limit` attempts of the delivery, which the list filtered by candidate and state counts; a limit of 100 or less, a page of the list, needs one request:

```sh
start_within_limit() {
  local candidate=$1 limit=$2 completed
  completed=$(api --get "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
    --data-urlencode "candidate=$candidate" --data-urlencode state=completed --data-urlencode limit=100 \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq '.data | length')
  if ((completed >= limit)); then
    echo "$candidate has completed $completed attempts of $limit" >&2
    return 1
  fi
  api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json "$(jq --null-input --arg candidate "$candidate" '{$candidate}')" \
    | jq --raw-output '.attempt.id'
}
```

The candidate whose attempt was terminated above may make a second attempt of two, and once that is terminated too, no third:

```sh
second=$(start_within_limit candidate-5c1d 2)
api --request POST "$PROVATIA_URL/v1/attempts/$second/termination" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" >/dev/null
if start_within_limit candidate-5c1d 2; then
  echo "a third attempt started" >&2
  exit 1
fi
```

Two starts for one candidate at the same moment may both count fewer completed attempts than the limit, so a client whose limit must hold for such starts sends each candidate's starts one at a time. A candidate with an open attempt is returned it whatever the count, as [Starting an attempt](#starting-an-attempt) states.

## Preview attempts

A start with `"preview": true` starts a preview attempt, as an authoring tool does to let an author try a test. For the candidate it is like any other attempt, and its result holds the outcomes an ordinary attempt with the same responses would. The attempt, its [result](results.md#the-result-of-an-attempt), and its [events](events.md#event-types) carry `"preview": true`, so that a client leaves it out of what it reports about candidates.

## Candidate session tokens

A client issues a new candidate session token for any attempt, open or completed:

```http
POST /v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/candidate-session-tokens
```

The answer is `201 Created` with the new candidate session token. Candidate session tokens issued earlier stay valid until they expire. A launch tool issues one to let the candidate continue an attempt in progress whose token has expired, and to open a completed attempt for [review](candidate.md#reviewing-the-completed-attempt). [API conventions](conventions.md#secrets-and-scopes) gives their form and lifetime.

A client that lets an attempt continue in one browser alone, as when it admits the candidate again on another computer, sends `revoke_earlier` as `true`: the transaction that issues the new candidate session token deletes the earlier ones of the attempt, so that the kernel accepts no other from then on. A request without a body, or with `revoke_earlier` `false`, revokes none:

```sh
reissued=$(api "$PROVATIA_URL/v1/attempts/$proctored/candidate-session-tokens" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json '{"revoke_earlier": true}' | jq --raw-output '.token')
refused 401 unauthenticated "$PROVATIA_URL/v1/attempts/$proctored/state" --header "Authorization: Bearer $proctored_token"
api "$PROVATIA_URL/v1/attempts/$proctored/state" --header "Authorization: Bearer $reissued" \
  | jq --exit-status '.state == "completed"' >/dev/null
```

`DELETE /v1/attempts/<attempt>/candidate-session-tokens` revokes every candidate session token of an attempt, open or completed, and changes nothing else of it, as a client does when the attempt completes and its result is to be held back from the candidate until a [review](candidate.md#reviewing-the-completed-attempt) is allowed. The answer is `204 No Content`, for an attempt that has no token left too. A request made with a revoked token after the answer is refused with `unauthenticated`; a candidate's request already [waiting](candidate.md#following-the-attempt) returns when its wait ends, with a state the candidate has seen:

```sh
api --request DELETE "$PROVATIA_URL/v1/attempts/$proctored/candidate-session-tokens" --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
refused 401 unauthenticated "$PROVATIA_URL/v1/attempts/$proctored/state" --header "Authorization: Bearer $reissued"
```

## The review policy of one attempt

`PUT /v1/attempts/<attempt>/review-policy`, with `deliveries:write`, gives a completed attempt a [review policy](deliveries.md) of its own, which holds for its [review](candidate.md#reviewing-the-completed-attempt) in the place of its delivery's, whatever the delivery's becomes, as a client does that shows one candidate the solutions as soon as they finish while others are still answering. The answer is `204 No Content`, and the same request repeated changes nothing more; one for an attempt that is not completed is refused with `attempt_not_completed`:

```sh
api --request PUT "$PROVATIA_URL/v1/attempts/$proctored/review-policy" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json '{"review_policy": "responses_and_solutions"}'
reviewer=$(api "$PROVATIA_URL/v1/attempts/$proctored/candidate-session-tokens" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json '{}' | jq --raw-output '.token')
api "$PROVATIA_URL/v1/attempts/$proctored/review" --header "Authorization: Bearer $reviewer" \
  | jq --exit-status '.review_policy == "responses_and_solutions"' >/dev/null
```

## Activity trail

`GET /v1/attempts/<attempt>/trail` returns every action in the attempt in the order it occurred, a page at a time:

```json
{ "data": [ { "sequence": 1, "kind": "item_viewed", "actor": { "kind": "candidate" }, "item": "I1", "revision": 0, "occurred_at": "2026-12-05T09:12:09.418Z" }, { "sequence": 2, "kind": "response_saved", "actor": { "kind": "candidate" }, "item": "I1", "revision": 1, "occurred_at": "2026-12-05T09:12:40.877Z" }, { "sequence": 3, "kind": "time_granted", "actor": { "kind": "credential", "credential": "crd_01m92pkxv0e2gsdxbq5m1vj0hw" }, "unit": "planets", "seconds": 600, "occurred_at": "2026-12-05T09:13:02.104Z" } ] }
```

The trail of the proctored attempt records the item viewed, the suspension, the resumption, the termination, and the completion:

```sh
api "$PROVATIA_URL/v1/attempts/$proctored/trail" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  | jq --exit-status '[.data[].kind] == ["item_viewed", "suspended", "resumed", "terminated", "attempt_completed"]' \
    >/dev/null
```

| Kind | Recorded when |
|---|---|
| `item_viewed` | The candidate retrieves an item, or moves to one |
| `response_saved` | A save of responses, a play of media, a file, or a comment is applied; a repeated one is not recorded again |
| `item_submitted` | An item is submitted: by the candidate, by their move to the next item, or by an answer that is final once chosen, at the revision of its save |
| `navigated` | The candidate moves, or the end of their item's time moves them on, the actor then being the kernel; `item` is the item moved to |
| `suspended`, `resumed` | A client suspends or resumes the attempt, the kernel suspends it at a candidate request from outside [Safe Exam Browser](candidate.md#safe-exam-browser), or a [break](candidate.md#taking-a-break) starts or ends. A suspension that gave a `reason` carries it. Both entries of a break carry the `reason` `break`: the first, of the candidate, names the `item` they were at, and the actor of the second is who ended it, the candidate, a client, or the kernel at the limit. A client's suspension that takes a break over is one entry `suspended`, which ends the break. An [outage](../kernel.md#outages) of the kernel leaves both entries too, of the kernel and with the `reason` `outage`, between whose times the attempt's time stood still: the attempt stayed `in_progress`, and no event records them |
| `time_granted` | A client grants `seconds` to the timed unit `unit` |
| `time_limit_elapsed` | The maximum time of the timed unit `unit` elapses, which ends it; the actor is the kernel |
| `adaptive_stage_received` | A CAT engine's stage of the adaptive section `unit` arrives; the actor is the kernel |
| `cat_engine_failure` | A call to the CAT engine of the adaptive section `unit` fails, or brings a stage the section cannot take, and is to be sent again; the actor is the kernel |
| `terminated` | A client terminates the attempt |
| `delivery_ended` | The [end of the delivery](deliveries.md#the-end-of-a-delivery) completes the attempt |
| `attempt_completed` | The attempt is completed, by the candidate, the client that terminated it, or the kernel when the test's time elapsed or the delivery ended |

An entry's actor has the form of an [event's](events.md#event-types): the candidate, a client with the API credential named, or the kernel. An entry names the item it concerns by its key, as the [item view](candidate.md#the-current-item) gives it. It is appended in the transaction of the change it records, with the kernel's time of that change and the revision the change gave the item session. What time alone brings about, the end of a timed unit, of a break, or of the delivery, bears the moment it came, also where the kernel, stopped or behind, applied it later. The trail holds no response: the responses are in the item sessions. It is kept as long as the attempt.

## Erasing a candidate

A client erases every attempt of a candidate identifier within its tenant, open or completed, with its responses, candidate files, activity trail, and result:

```http
POST /v1/erasures
Content-Type: application/json

{ "candidate": "candidate-7f3a" }
```

The answer is `202 Accepted`, with the identifier of the erasure:

```json
{ "id": "ers_01m92r3fq8e1ab6n6ekr2wq0vd" }
```

From then on no request retrieves the attempts, their trails, results, or files, and their candidate session tokens are refused; `candidate.erased` records it. A bulk job removes their data in the background, in a time that grows with the number of attempts and files; the kernel guide's [Bulk jobs](../kernel.md#bulk-jobs) describes it. `candidate.removed` records when it has, and both [events](events.md#event-types) name the erasure and list the attempts erased, without the candidate's identifier. An empty `attempts` says that the tenant held no attempt of that identifier: look for a mistake in it before telling anyone that their data is gone. A client that must know when the data is gone reads the log for it:

```sh
erasure=$(api "$PROVATIA_URL/v1/erasures" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-5c1d"}' | jq --raw-output .id)
refused 404 not_found "$PROVATIA_URL/v1/attempts/$proctored" --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
api "$PROVATIA_URL/v1/events?types=candidate.removed&wait=55" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" |
  jq --exit-status --arg erasure "$erasure" 'any(.data[]; .state.erasure == $erasure)' >/dev/null
```

The events about the attempts stay. Until the data is removed, a start repeated with its idempotency key is answered with `404` and `not_found`. Once it is, the kernel holds nothing derived from the candidate's identifier or from the attempts' PNP documents: the idempotency keys of the erasure and of the starts of its attempts are forgotten, so that a repeat with one of them is a new request, which starts a new erasure or a new attempt. A later start for the same candidate identifier starts a new attempt.
