# Events

How a client follows what happens in an organisation, such as a proctoring service, a notification relay, or a scoring engine, which `specs/platform/events` requires: a log of each change of state, written in the transaction of the change.

## Reading the log

`GET /v1/events`, with `events:read`, returns the events after a position, in the order they were recorded, or from the first event [kept](#how-long-events-are-kept) without one, at most `limit` of them, 100 when omitted:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/events?limit=2" | jq '.data'
```

```json
[
  {
    "position": "3n8kq5m2v7xw1r9t4c6bz0hdfy",
    "type": "content.versioned",
    "occurred_at": "2026-12-15T09:04:11.318204Z",
    "actor": "stf_01m9tjr2q8e4yv5s0w7n3xkc6b",
    "resource": "tst_01m9tjr8x1f6qnc4v2d7h9k3pw",
    "state": { "kind": "test", "qti_identifier": "examination-mars", "version": 1 }
  },
  {
    "position": "7w2cz9x4k0qv6m1t8n5rb3ydhf",
    "type": "content.versioned",
    "occurred_at": "2026-12-15T09:04:11.318204Z",
    "actor": "stf_01m9tjr2q8e4yv5s0w7n3xkc6b",
    "resource": "itm_01m9tjr8x0e2m7c5v3b9k4q6tz",
    "state": { "kind": "item", "qti_identifier": "examination-drawing", "version": 1 }
  }
]
```

| Member | Holds |
|---|---|
| `position` | Where the event is in the log |
| `type` | What changed, such as `entry.admitted`: one of the types that [What is recorded](audit.md#what-is-recorded) gives for each change |
| `occurred_at` | When the change was made |
| `actor` | Who made it: the identifier of a staff member or of a platform credential, `candidate`, `operator` for a command of the operator, or `assessment_platform` |
| `resource` | The identifier of the resource that changed |
| `state` | Its state after the change, in identifiers and states alone: no name, reference, access code, token, or mark's value. That of content holds its `kind` and its `qti_identifier`, also in `content.deleted`, after which nothing else tells what it was called |

After the `examination.deleted` of an examination, the log gains nothing more of it, nor of its entries, attempts, responses, results, and incidents.

The answer holds a `position` beside `data`: that of the last event returned, or, of a page shorter than the limit, that of the log's last event. A client stores it, also when the page is empty, and reads after it as often as it needs to. Reading after one position returns the same events in the same order each time, followed by any recorded since:

```sh
last=$(staff "$PROVATIA_PLATFORM_URL/v1/events?limit=1" | jq --raw-output '.position')
staff "$PROVATIA_PLATFORM_URL/v1/events?after=$last" | jq --exit-status '(.data | length) > 0' >/dev/null
```

An event appears once every change that recorded one before it has ended, so none appears before one already read. A position is opaque, and one of another organisation's log, or text that is no position, is refused with 422 and `invalid_request`, naming `after`:

```sh
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/events?after=latest" \
  --cookie "__Host-provatia-staff-session=$session"
```

## Following results

Who keeps a copy of results reads one again, with `GET /v1/attempts/{attempt}/result`, after each of these events, whose `state` names its `examination`, its `entry`, and its `attempt`:

| Event | The result |
|---|---|
| `result.finalized` | Is final, for the first time, or again after it awaited a score |
| `result.revised` | Was final, and holds other outcomes or awaits a score again, whatever changed it, which its revisions say: a correction, marks that count no more, a score from elsewhere, a rescoring, or its cohort scores computed again. The event names the `revision`, as `result.finalized` does |
| `result.cancelled` | Is cancelled by its candidate, and has no further event unless they keep it after all: `result.finalized` then says so |

While an examination is rescored, its cohort scores are computed, or a score is on its way to the kernel, its results read as awaiting that, and the log says nothing of it. Once they count again, each that came out otherwise has its event, and one that came out as it was has none. A client that finds a result not to be `final` therefore reads it again later.

## How long events are kept

An event is deleted 90 days after it was recorded, the earliest first, within the hour. A read after a position that a deleted event follows is refused with 410 and `position_expired`, as the [kernel's](../kernel-api/events.md#how-long-events-are-kept) is, and the refusal's `position` is that of the log's last event. The client takes it, reads again the resources it keeps something of, and then the events after it.

The [audit trail](audit.md) and the record of an entry, `GET /v1/examinations/{examination}/entries/{entry}/record`, are kept longer, as long as the organisation and the entry.
