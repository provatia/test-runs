# Audit trail

How a client reads the audit trail, which `specs/platform/audit` requires: a record of each change to the organisation's data, made with a staff session, a platform credential, or the operator's command, in the transaction of the change, and of each sign-in and each request refused for a missing scope ([Assessment platform](../platform.md#audit-records-and-events)).

## Reading the trail

`GET /v1/audit-records`, with `audit:read`, lists the records in the order they were recorded, a page at a time. Each has its `id`, `recorded_at`, `actor`, the identifier of a staff member or of a platform credential, or `operator`, the `action`, such as `entry.admit`, and the identifier of the `resource` it concerned:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/audit-records?action=examination.publish" | jq '.data[] | {action, resource}'
```

```json
{ "action": "examination.publish", "resource": "exm_01mabnsjkre4ws4yawmnfhkjm9" }
{ "action": "examination.publish", "resource": "exm_01mabnskqjer6tvmajsafta3js" }
{ "action": "examination.publish", "resource": "exm_01mabnsmfjekebdx9nqervagae" }
{ "action": "examination.publish", "resource": "exm_01mabnsmtzeybsw650ak1v7459" }
```

A record of the action `content.import_unconfirmed`, `content.assemble_unconfirmed`, `content.write_unconfirmed`, or `outcome.supply_unconfirmed` says that its actor asked for an import, an assembly, a question or a passage, an exchange of questions, or [an outcome a CAT engine left out](results.md), and that the platform did not learn what came of it: the item bank shows whether the content is there, and the attempt's result whether it has the outcome. It enters the trail 2 to 3 minutes after the time it holds, so a client that follows the trail reads those minutes again.

`actor`, `action`, and `resource` limit the list to the records with that value, and `from` and `to`, each an RFC 3339 time, to those recorded at `from` or later and before `to`. Rina's records of the last hour:

```sh
rina=$(staff "$PROVATIA_PLATFORM_URL/v1/me" | jq --raw-output '.id')
staff "$PROVATIA_PLATFORM_URL/v1/audit-records?actor=$rina&from=$(jq --null-input --raw-output 'now - 3600 | floor | todate')" \
  | jq --exit-status --arg rina "$rina" '(.data | length) > 0 and all(.data[]; .actor == $rina)' >/dev/null
```

A record of the action `content.read` says that its actor was answered with a version of a question, its right answer with it, or of a passage: read as a question or as a document, in the result of an attempt, as a response to mark, or in the preview of a version. It stands for each answer with that version to that actor within the hour after it, though two at the same moment may each leave one, so the trail tells who had seen a question by a given time, and does not count how often. A list, a title, and a description leave none. Rina reads an item, and a record of its version names Rina:

```sh
item=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item" | jq --raw-output '.data[0] | "\(.id)/versions/\(.version)"')
staff "$PROVATIA_PLATFORM_URL/v1/content/$item" >/dev/null
staff --get --data-urlencode "resource=$item" --data 'action=content.read' "$PROVATIA_PLATFORM_URL/v1/audit-records" \
  | jq --exit-status --arg rina "$rina" 'any(.data[]; .actor == $rina)' >/dev/null
```

An actor that names neither a staff member nor a platform credential, nor `operator`, and a time that is not one, are refused with 422 and `invalid_request`, naming each:

```sh
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/audit-records?actor=rina" \
  --cookie "__Host-provatia-staff-session=$session"
```
