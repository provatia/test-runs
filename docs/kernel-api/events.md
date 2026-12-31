# Events

The event log, through which a client learns what changed in the kernel, which `specs/kernel/events` requires.

## Reading the log

```http
GET /v1/events?after=<position>&wait=55
```

```json
{ "data": [ { "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d", "type": "attempt.completed", "occurred_at": "2026-12-05T09:12:51.918Z", "actor": { "kind": "candidate" }, "resource": { "type": "attempt", "id": "att_01m92qk88xekcvsskd1yrmwf1d" }, "state": { "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29", "state": "completed", "reason": "ended", "completed_at": "2026-12-05T09:12:51.918Z" }, "preview": false } ], "position": "5k2m9q7v1h3x8c0t4w6r2n8p1d" }
```

| Parameter | Effect |
|---|---|
| `after` | Returns the tenant's events after this position; without it, from the first event [kept](#how-long-events-are-kept). A position the tenant's log did not return is refused with `invalid_request` |
| `limit` | At most this many events, from 1 to 100; 100 by default. A page also ends with the event that brings the length of their `state` to 512 KiB, whatever the length of that one |
| `types` | Only these event types, separated by commas, of the first 10,000 events after `after` |
| `wait` | Up to 55 seconds: a read that finds no later event, 10,000 at a time where `types` is given, stays open until one is recorded or the wait elapses, when it returns an empty list and the position described below |

Events come in the order they were recorded, and reading from one position always yields the same events, none omitted. A client stores the answer's `position` and reads after it next:

| A read that | Answers with the `position` of |
|---|---|
| Returns its `limit`, or 512 KiB of `state` | The last event returned |
| Returns fewer, or none | The last event it examined, whether or not `types` names its type, so that the next read does not examine it again: the last visible or, with `types`, the 10,000th after `after` where more follow. In a log without an event, the log's beginning |

A client stands at the log's end when a read answers with the very position it was given. An empty `data` does not say so: with `types`, the events asked for may follow behind 10,000 of others.

A position is opaque, and reveals nothing of other tenants ([Event positions](../kernel.md#event-positions)).

## Event types

| Type | Recorded when | Actor | `state` |
|---|---|---|---|
| `delivery.created` | A delivery is created | The credential | `test`, `test_version`, `state` |
| `delivery.updated` | A delivery's title, review policy, end, schedule, keys of Safe Exam Browser, or credentials of CAT engines change, or the kernel moves its end after an [outage](../kernel.md#outages) | The credential, or the kernel | `title`, `review_policy`, `ends_at` when the delivery has an end, and `part_schedule` when it has one |
| `delivery.closed` | A delivery is closed, on request or at its end | The credential, or the kernel at the delivery's end | `state` |
| `delivery.rescored` | The rescoring of a delivery ends: every completed attempt reflects its replacements, except those skipped, and the items whose `left_out` in the result says why not | The kernel | `attempts_skipped`, the number of completed attempts whose stored state could not be re-evaluated, and `skipped`, the identifiers of the first 1,000 |
| `delivery.deleted` | A delivery is deleted | The credential | None |
| `delivery.removed` | The data of a deleted delivery and of its attempts is removed | The kernel | None |
| `attempt.started` | An attempt is started | The credential | `delivery`, `state` |
| `attempt.suspended` | A client suspends an attempt, the kernel does at a candidate request from outside [Safe Exam Browser](candidate.md#safe-exam-browser), or a candidate takes a [break](candidate.md#taking-a-break), or is on it again after a client's suspension | The credential, the kernel, or the candidate | `delivery`, `state`, and `reason` where the suspension gave one: `break` for a break, and `safe_exam_browser_required` from the kernel or a client |
| `attempt.resumed` | A client resumes an attempt, or a break ends | The credential; or, at the end of a break, the candidate who returns, or the kernel at the limit | `delivery`, `state`, and the `reason` `break` at the end of a break |
| `candidate.erased` | A client erases a candidate; the resource is `{ "type": "candidate" }`, with no identifier | The credential | `erasure`, the identifier the answer to the erasure gives; `attempts`, the attempts erased |
| `candidate.removed` | The data of an erasure's attempts is removed; the resource is as for `candidate.erased` | The kernel | `erasure` and `attempts`, as for `candidate.erased` |
| `attempt.completed` | An attempt is completed | The candidate; the credential that terminated it, or that resumed it where nothing was left to take; or the kernel, where time ended the test, as a maximum time, the close of the last scheduled part, or the delivery's end does, or where its CAT engine did, with a stage of no items or by failing too long | `delivery`, `state`, `reason`, what ended it, as the candidate's [`position_change`](candidate.md#following-the-attempt) names it, and `completed_at`, when it completed, as its result gives it: before the event's own `occurred_at` where the kernel came to it late; and, where [nothing was heard](../kernel.md#candidates-cut-off) of the candidate for a time, `silences`, each `last_heard_at` when, `ended_at` when, and whether the candidate was `heard_again` then, since a pause or the end may have come first, in order, the 100 longest where there are more |
| `result.created` | A completed attempt's result is created | The actor of its `attempt.completed` | `attempt`, `status`, `revision` |
| `result.revised` | A result gains a revision that does not make it final: a score supplied while another is still missing, a score corrected, what a CAT engine answered to a [last report](adaptive-tests.md#the-last-report), or other versions that a rescoring scored it with | The credential that supplied the score; the kernel, for a last report or a rescoring | `attempt`, `status`, `revision` |
| `result.finalized` | A result becomes final: at once for a fully machine-scored attempt, or in the revision after which it awaits no score, which records no `result.revised` | The actor of its `attempt.completed`; or of the revision: the credential that supplied the last score, or the kernel, for a last report or a rescoring after which none is awaited | `attempt`, `status`, `revision` |
| `outage.ended` | The kernel serves again after an [outage](../kernel.md#outages), of which it tells every tenant; the resource is `{ "type": "outage" }`, with no identifier | The kernel | `began_at` and `ended_at`, between which the time of the attempts in progress stood still |

An event's actor is a credential, named by its identifier, the candidate, or the kernel. `preview` is true on the events of a preview attempt and of its result, and on those of an erasure whose attempts are all previews, and false on every other. No event holds a candidate identifier, a response, a file, a comment, or a PNP document.

## Order and visibility

An event is written in the transaction of the change it records, so it exists if and only if the change took effect. A read returns an event once every transaction that may have recorded one before it has ended ([Event visibility](../kernel.md#event-visibility)). An event that becomes visible therefore follows the events already visible, and a client that has read past a position never misses an event before it.

A waiting read that knows of an event still held back looks again every 100 milliseconds until it is visible.

## How long events are kept

An event is deleted 90 days after it was recorded, the earliest first, within 2 hours. A read after a position that a deleted event follows is refused, so that a client that stopped for longer learns that it has missed some:

```json
{ "type": "about:blank", "title": "Gone", "status": 410, "code": "position_expired", "detail": "events after the position are deleted, as each is 90 days after it was recorded; read the resources again, and then the events after position", "position": "7h3v0c9q2m5x8k1t4w6r2n8pbd" }
```

```mermaid
flowchart LR
  refused["410: take the position<br/>of the refusal"] --> read["Read the resources again<br/>that the client keeps something of"]
  read --> store["Store what they show,<br/>and that position"]
  store --> follow["Read the events after it"]
```

- The position of the refusal is the log's end before the resources are read. What changes while they are read is in the log after it, so the client may learn of it twice and misses nothing.
- A resource answered with `not_found` was erased or deleted, as its missing event said.
- A client that has read no event stores the `position` of its first read all the same. Reading without one later, it would begin at the first event kept and not learn that others were before it.

## Following the log

A client that acts on events reads after the position of the last event it processed, with `wait`, so that each read returns as soon as an event is recorded:

- It stores the position in the transaction of the event's effects. Stored apart, an event would be processed twice, or skipped, when the client stops between the two.
- It makes an effect on another system, such as a score passed back, idempotent, since that cannot join the transaction: keyed by the result and its revision, for example.

The effect of this client is a line of `processed` that holds the event's position, type, and resource, so that one write stores both. It reads from the first event kept until it has processed the event its argument names, and fails after 120 seconds:

```sh
processed=/tmp/provatia-processed-events
: >"$processed"
follow() {
  local awaited=$1 deadline=$((SECONDS + 120)) after page
  until grep --quiet -- "$awaited" "$processed"; do
    if ((SECONDS >= deadline)); then
      echo "the log holds no $awaited after 120 seconds" >&2
      return 1
    fi
    after=$(tail -n 1 "$processed" | cut -d ' ' -f 1)
    page=$(api "$PROVATIA_URL/v1/events?wait=55${after:+&after=$after}" \
      --header "Authorization: Bearer $PROVATIA_CREDENTIAL")
    jq --raw-output '.data[] | "\(.position) \(.type) \(.resource.id // .resource.type)"' <<<"$page" >>"$processed"
  done
}
```

An attempt is started, suspended, resumed, and terminated while the client follows the log:

```sh
followed_delivery=$(api "$PROVATIA_URL/v1/deliveries" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$test_id\", \"test_version\": 1}" | jq --raw-output '.id')
followed=$(api "$PROVATIA_URL/v1/deliveries/$followed_delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-e5b2"}' | jq --raw-output '.attempt.id')
follow "attempt.started $followed"
for action in suspension resumption termination; do
  api --request POST "$PROVATIA_URL/v1/attempts/$followed/$action" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL" >/dev/null
done
followed_result=$(api "$PROVATIA_URL/v1/attempts/$followed/result" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --raw-output '.id')
follow "result.finalized $followed_result"
followed_types=$(grep -e " $followed\$" -e " $followed_result\$" "$processed" | cut -d ' ' -f 2 | paste -s -d ' ' -)
test "$followed_types" = "attempt.started attempt.suspended attempt.resumed attempt.completed result.created result.finalized"
```

The client has processed every event of the tenant's log once, those the pages before this one recorded included. Stopped before it wrote its last five lines, it resumes after the last line it wrote and processes those five events again, and no other:

```sh
test -z "$(cut -d ' ' -f 1 "$processed" | sort | uniq -d)"
cp "$processed" /tmp/provatia-processed-whole
head -n "$(($(wc -l <"$processed") - 5))" /tmp/provatia-processed-whole >"$processed"
follow "result.finalized $followed_result"
cmp "$processed" /tmp/provatia-processed-whole
```
