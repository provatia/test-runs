# Audit trail

How a client reads the audit trail, which `specs/platform/audit` requires: a record of each change to the organisation's data, made with a staff session, a platform credential, or the operator's command, in the transaction of the change, of each sign-in, and of requests refused for a missing scope. [What is recorded](#what-is-recorded) lists them.

## Reading the trail

`GET /v1/audit-records`, with `audit:read`, lists the records in the order of their times, a page at a time. Each has its `id`, `recorded_at`, `actor`, the identifier of a staff member or of a platform credential, or `operator`, the `action`, such as `entry.admit`, and the identifier of the `resource` it concerned:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/audit-records?action=examination.publish" | jq '.data[] | {action, resource}'
```

```json
{ "action": "examination.publish", "resource": "exm_01mabnsjkre4ws4yawmnfhkjm9" }
```

A record whose action ends in `_unconfirmed` says that its actor asked for a change of the item bank, or for an outcome a CAT engine left out, and that the platform did not learn what came of it: the item bank shows whether the change was made, and the attempt's result whether it has the outcome. It enters the trail 2 to 3 minutes after the time it holds, and that of an import 12 to 13. So does, after 2 to 3 minutes or once the kernel answers again, the record of an intervention, a close, a new end, a rescoring, or a deletion that the kernel carried out and whose answer was lost: it holds when that was asked for, and a rescoring's always when it was first asked for, as the results it changed do. A client that follows the trail, or writes that of a closed examination to a file, reads those minutes again.

The records `examination.update`, `entry.set_additional_time`, `entry.set_context`, `staff.update`, `organization.set_photo_retention`, and `organization.set_examination_retention` have `changes` too: each field changed, as a JSON Pointer, and of a time, a number, or a choice its value `before` and `after`, either left out where there was none. An end moved by half an hour is `{"field": "/ends_at", "before": "2027-01-11T03:00:00Z", "after": "2027-01-11T03:30:00Z"}`, and twice the time of an hour for one candidate `{"field": "/additional_seconds/P1", "after": 3600}`. A title, the name of a room, a context variable, and any other text are named alone, since a person may be named in them, and so is any list but the rooms and the scheduled test parts. Of these, one that is gone stands at its place before the change, `{"field": "/rooms/0", "before": {"opens_at": …, "closes_at": …}}`, one that is new at its place after it, with `after`, either without times where it has none of its own, and what changed of one that stayed at its place after, `{"field": "/rooms/1/closes_at", …}`, whatever its place was. A room renamed stayed, and `{"field": "/rooms"}` alone says that only their order changed. A score from elsewhere that an entry is given is named by its outcome alone, as `{"field": "/outcomes/SKD"}`: the [record of the entry](events.md) holds what it was, and goes with the entry. Of a staff member the roles alone are told, `{"field": "/roles", "before": ["invigilator"], "after": ["administrator", "invigilator"]}`, and not the display name, nor what they are assigned to. The record `content.delete` has the QTI identifier of what is gone, as `{"field": "/qti_identifier", "before": "mars"}`.

`actor`, `action`, and `resource` limit the list to the records with that value, and `from` and `to`, each an RFC 3339 time, to those recorded at `from` or later and before `to`. Rina's records of the last hour:

```sh
rina=$(staff "$PROVATIA_PLATFORM_URL/v1/me" | jq --raw-output '.id')
staff "$PROVATIA_PLATFORM_URL/v1/audit-records?actor=$rina&from=$(at -3600)" \
  | jq --exit-status --arg rina "$rina" '(.data | length) > 0 and all(.data[]; .actor == $rina)' >/dev/null
```

A record of the action `content.read` says that its actor was answered with a version of a question, its right answer with it, or of a passage: read as a question or as a document, in the result of an attempt, as a response to mark, or in the preview of a version; or with the answers of a result, or the right options of the questions whose keys are to be checked, whose record names the version of the test they are the key of. An essay whose guide for markers is of another version than its candidate was given leaves a record of both. It stands for each answer with that version to that actor within the hour after it, though two at the same moment may each leave one, so the trail tells who had seen a question by a given time, and does not count how often. A list, a title, and a description leave none. Rina reads an item, and a record of its version names Rina:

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

## What is recorded

Every change to an organisation's data writes its audit record and its events in its own transaction, and a change that fails, or changes nothing, leaves none. Those whose outcome the platform may never learn are recorded before the kernel is asked, and enter the trail as an `_unconfirmed` one when it does not. A request that changes data runs to its end though its client leaves once the platform has begun it; one whose connection closes before then may never begin.

| Subject | Audit record | Event |
|---|---|---|
| Organisation, by a command | `organization.create`, `organization.rename`, `organization.replace_credential`, `organization.rotate_report_key`, `organization.revoke_report_key` | |
| Staff member, by an administrator or a command | `staff.create`, `staff.update`, `staff.change_email_address`, `staff.reset`, `staff.deactivate`, `staff.activate`, `staff.remove_name` | |
| Staff member, by themselves | `staff.sign_in`, `staff.sign_out`, `staff.set_password`, `staff.change_password`, `staff.start_enrollment`, `staff.enroll`, `staff.set_locale`, `staff.confirm`, and `staff.end_session`, whose resource is the staff session, for each one ended from another | |
| Sign-in, change of one's own password, or confirmation of who one is, with a wrong password or code; the first refused in each period of refused sign-ins | `staff.sign_in_failed`; `staff.sign_in_refused` | |
| Request without its scope, which is the resource | `access.refused`, which stands an hour for that scope and that actor | |
| Platform credential | `platform_credential.issue`, `platform_credential.revoke` | |
| Package imported | `content.import` | `content.versioned` for each content object |
| Test assembled, revised, or made from a template | `content.assemble` | `content.versioned` |
| Question, passage, or question set written, or questions of a test exchanged | `content.write` | `content.versioned` |
| Any of these asked for, its outcome not known | `content.import_unconfirmed`, `content.assemble_unconfirmed`, `content.write_unconfirmed`, `content.classify_unconfirmed`, with the time it was asked for; the resource is the content object that is to have another version, the item whose topic changes, or the organisation | |
| Content version exported | `content.export` for each | |
| Question or passage of the item bank read, in its document, in a result, to mark a response, or in a preview, and the right answers of a test, in a result or before a release | `content.read`, which stands an hour for that version and that actor | |
| Topic of an item stated, changed, or removed | `content.classify` | |
| Content object deleted | `content.delete` | `content.deleted` |
| Preview | `preview.start`, `preview.end` | |
| Candidate record | `candidate.create`, `candidate.update` | `candidate.created`, `candidate.changed` |
| Candidate's photo stored, removed | `candidate.store_photo`, `candidate.remove_photo` | |
| Photos of the organisation's candidates turned on or off, or their retention changed | `organization.set_photo_retention` | |
| Retention of closed examinations given, changed, or taken away | `organization.set_examination_retention` | |
| What is held about a candidate exported | `candidate.export` | |
| Candidate record erased, by a request or with the last examination a retention deletes | `candidate.erase`; `candidate.expire` | `candidate.erased`, once the kernel has removed the data |
| Group | `group.create`, `group.update`, `group.delete`, `group.add_members`, `group.remove_members` | |
| Examination | `examination.create`, with `staff.update` of its creator where that assigns them to it; `examination.update`, `examination.delete` | `examination.created`, `examination.changed`, `examination.deleted` |
| Closed examination deleted once its retention has passed | `examination.expire` | `examination.deleted` |
| Markers of an examination chosen | `examination.choose_markers` | |
| Examination published | `examination.publish` | `examination.published`, with the delivery |
| Examination closed | `examination.close`, when a request asked for it | `examination.closed`, and `entry.refused` or `entry.completed` for each entry that waits, or is admitted with no open attempt |
| End of admission | | `entry.refused` for each entry that waits, or is admitted, with no open attempt |
| Examination rescored | `examination.rescore`, when the kernel accepts it; `examination.annul_item`, of the examination and of the question, for one annulled | `examination.rescored`, when it has ended, with each rescoring so far |
| Key in doubt said to be right | `examination.confirm_key`, of the examination and of the version of the question | |
| Cohort scores computed again on request | `examination.compute_cohort_scores` | |
| Access codes disclosed, or one replaced | `examination.disclose_access_codes`, `entry.replace_access_code` | `entry.refused` when the replacement changed the entry's state |
| Start code released, the first time or after the loss of the key | `examination.release_start_code` | |
| Quit password of Safe Exam Browser disclosed | `examination.disclose_quit_password` | |
| Photo of an entry's candidate returned | `entry.view_photo` | |
| Candidates entered | `entry.add` | `entry.added` for each |
| Access code accepted | | `entry.waiting`, or `entry.admitted` where the examination admits automatically |
| Waiting entry admitted, refused | `entry.admit`, `entry.refuse` | `entry.admitted`, with the open attempt it goes on with, if any; `entry.refused` |
| Attempt started by the candidate | | `attempt.started`, with the attempt, once however often the start is repeated |
| Entry of a draft deleted | `entry.delete` | `entry.deleted` |
| Entry withdrawn, reinstated | `entry.withdraw`, `entry.reinstate` | `entry.withdrawn`, `entry.reinstated` |
| Entry moved to another examination | `entry.move` | `entry.withdrawn`, and `entry.added` for the entry added |
| Report of an examination signed | `examination.sign_report` | |
| Context values, additional seconds, or room of an entry changed | `entry.set_context`, `entry.set_additional_time`, `entry.set_room`, one for each of them that changed | |
| Examination suspended until it is resumed, and resumed, whether anybody writes or not | `examination.suspend`, `examination.resume`, with `examination.update` where that moves a `closes_at` | `examination.changed` where that does |
| Attempt | `attempt.suspend`, `attempt.resume`, `attempt.grant_time` | `attempt.suspended`, `attempt.resumed`, `attempt.time_granted` |
| Attempt terminated | `attempt.terminate` | `attempt.terminated`, and `entry.completed`, as for any attempt completed |
| Termination lifted | `attempt.lift_termination` | `attempt.termination_lifted` |
| Attempt completed | | `entry.completed`, and `response.created` for each response to mark |
| Incident | `incident.record` | `incident.recorded` |
| Response | `response.take`, `response.return` | |
| Mark given, or changed by its marker | `mark.record`, `mark.change` | `response.settled` or `response.awaiting_adjudication`, when it leads to either, again too |
| Response that awaits a mark again, since a rescoring gave an outcome another range than its marks were given in | | `response.reopened` |
| Score corrected | `score.correct` | `score.corrected` |
| Score from outside the test given | `outcome.supply`; `outcome.supply_unconfirmed`, with the time it was asked for, when what came of it is not known | |
| Score from outside the test removed, as a cohort score came to stand for its outcome | `outcome.remove`, of each entry that held one | |
| Result final, as at the last score of its responses, or again | | `result.finalized` |
| Final result changed, or awaiting a score again, [whatever changed it](events.md#following-results) | | `result.revised` |
| Results | `results.release`, `examination.export_results` | `results.released`, with the entries |
| Result released at completion | | `results.released`, with the entry |
| Results held back | `results.hold` | |
| Result cancelled by its candidate | | `result.cancelled`, with the entry and the attempt |

The actor is the staff member or the platform credential of the request, `operator` for a command, the administrator who last set the retention for what it deletes, `assessment_platform` for what else no request asked for, and `candidate` for an access code, a start, and a choice of a result. Nothing changes a record or an event. A record goes with its organisation, and an event after [90 days](events.md#how-long-events-are-kept). An event's position is encrypted under the organisation's `event_key`, so that it shows nothing of how many events others record.
