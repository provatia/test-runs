# API conventions

The rules every endpoint of the assessment platform follows, which `specs/services/api-conventions`, `specs/platform/api-conventions`, and `specs/platform/access` require. They are the kernel's ([API conventions](../kernel-api/conventions.md)) where this page names no difference.

## Paths

Every endpoint is under `/v1`. Outside it, the platform serves its [health checks](../operating.md#health) and the [pages](../platform.md#pages) of the staff interface and the candidate pages; a path under `/v1` of no endpoint answers 404 with the problem code `not_found`:

```sh
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/examination"
```

Paths follow the kernel's rules ([Paths](../kernel-api/conventions.md#paths)):

| Rule | Example |
|---|---|
| An act is named by its noun | `POST /v1/staff-members/{staff_member}/deactivation` |
| A resource is created at its collection | `POST /v1/entry/attempts` starts the entry's attempt |
| A creation's `201` names in `Location` the path that reads what it created, where there is one | `Location: /v1/candidate-records/<record>` |
| A path parameter is named for what it holds | `{item_key}`, an item's key within an attempt, in `/v1/attempts/{attempt}/result/items/{item_key}` |

Some paths are the kernel's too, such as `/v1/content`, `/v1/tests/{test}`, and `/v1/attempts/{attempt}/result`. Each names the platform's resource, which holds what the organisation knows of the same thing and not what the kernel keeps: a result names its entry, its candidate's name and reference, and its release, and holds no candidate identifier, PNP document, or delivery of the kernel. A client reads the kernel's from the kernel.

## Secrets

A request names who makes it by a secret. Each is the organisation's identifier, `_`, and 32 random bytes in hexadecimal, a platform credential's after `ppk_`, so that a request names its organisation before any row is read, and the platform stores each only as its SHA-256 digest:

| Secret | Carried as | Taken by | Ends |
|---|---|---|---|
| Staff session | The cookie `__Host-provatia-staff-session`, `Secure`, `HttpOnly`, `SameSite=Strict`, `Path=/`, with no `Domain` | The staff endpoints | 1 hour after its last request, 12 hours after the sign-in, at the sign-out, and when its staff member ends it; a confirmation and a change of the password give it another secret |
| Platform credential | A bearer token | The staff endpoints, but for an administrator's and a staff member's own, with the scopes it was issued | When it is revoked, and at its expiry, if it has one |
| Sign-in link | A bearer token, the fragment of the link, which a browser sends to no server | The endpoints under `/v1/sign-in-link` | 72 hours after an invitation, 24 after a reset, and once the enrolment is complete |
| Device cookie | The cookie `__Host-provatia-device`, with the same attributes, which holds those of the 10 staff members who signed in in the browser last | The sign-in alone, which counts failures by it; it authorises no request | After 90 days, and at a reset |
| Entry token | A bearer token | The candidate endpoints under `/v1/entry` | 12 hours after it is issued, or before, as at a refusal of its entry; until the 12 hours are over, `GET /v1/entry` tells how |

A request whose secret is missing, unknown, or ended is refused with 401 and `unauthenticated`. The header `WWW-Authenticate`, which RFC 9110, section 15.5.2, asks of every 401, names the secret the endpoint takes: `Bearer realm="platform_credential"`, `sign_in_link`, or `entry_token`, and `Cookie realm="staff_session"` where it takes a staff session alone, and at a sign-in. No scheme is registered for a cookie, and a browser opens no dialog for one it does not know:

```sh
refused 401 unauthenticated "$PROVATIA_PLATFORM_URL/v1/me"
refused 401 unauthenticated "$PROVATIA_PLATFORM_URL/v1/entry" --header "Authorization: Bearer $link"
```

The tabs of a browser share the staff session's cookie, so a tab that shows one staff member's screen may send its request after another has signed in in the next. A page therefore names whose screen it shows in the header `Provatia-Staff-Member`, and a request that names another staff member than the one signed in is refused in the same way:

```sh
refused 401 unauthenticated "$PROVATIA_PLATFORM_URL/v1/me" \
  --cookie "__Host-provatia-staff-session=$session" --header "Provatia-Staff-Member: stf_01m9tjr2q8e4yv5s0w7n3xkc6b"
```

What a browser asks for by itself, such as a picture in a page, carries no such header, and is answered as the one signed in may read it.

## Requests from another origin

A request with a staff session whose method is neither `GET` nor `HEAD` is refused with 403 and `cross_origin_request` unless its `Origin` header is the origin of the platform's public URL, `PROVATIA_PLATFORM_PUBLIC_URL`, so that a page of another site cannot act with a staff member's session:

```sh
refused 403 cross_origin_request "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: https://elsewhere.example" \
  --json '{"name": "Budi Santoso", "reference": "2027-0042"}'
```

The candidate endpoints, those of the tag `candidate`, answer a page of any origin, since their requests carry an access code or an entry token and no cookie: each answer, a refusal included, carries `Access-Control-Allow-Origin: *`, and a preflight is answered with the methods `GET` and `POST` and the headers `Authorization`, `Content-Type`, and those of a page in [Safe Exam Browser](#safe-exam-browser). The staff and sign-in endpoints carry no such header, so a browser keeps their answers from a page of another site:

```sh
curl "${curl_options[@]}" --dump-header - --output /dev/null "$PROVATIA_PLATFORM_URL/v1/entry" \
  --header "Origin: https://exams.example" --json '{"access_code": "NOT-A-CODE"}' \
  | grep --ignore-case --quiet '^access-control-allow-origin: \*'
```

## Safe Exam Browser

In an examination taken in [Safe Exam Browser](examinations.md#safe-exam-browser), an access code that would admit its entry or make it wait, and every request with the entry token of a waiting or an admitted entry, carry the hashes of the examination's keys, in the headers from which the kernel reads them ([Safe Exam Browser](../kernel-api/candidate.md#safe-exam-browser)).

Every answer carries `Content-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`, `X-Content-Type-Options: nosniff`, and `Cache-Control: no-store`, so that a browser that opens its address, such as that of an item's document, runs no script in it, no page shows it in a frame, and a shared computer keeps no copy of it.

Every answer and every page carries `Strict-Transport-Security: max-age=31536000; includeSubDomains`, so that a browser that has reached the platform once over HTTPS sends it nothing over HTTP for a year, where a person on the network would read what a staff member types. Each also carries `Referrer-Policy: same-origin`, so that a browser tells no other site the address a request comes from, which may hold the number of a score report.

## Roles and scopes

A staff member holds one or more roles, and each role gives scopes, each of which grants a set of operations:

| Role | Scopes |
|---|---|
| Administrator | Every scope |
| Author | `content:read`, `content:write` |
| Invigilator | `candidates:read`, `candidates:write`, `examinations:read`, `examinations:write`, `entries:write`, `admission:write`, `invigilation:read`, `invigilation:write` |
| Coordinator | Those of the invigilator, and `coordination:write`, which releases a start code |
| Marker | `marks:write` |
| Results | `examinations:read`, `marks:read`, `results:read`, `results:release` |

The OpenAPI description names the scope of each operation in its security requirements, under `staff_session` and `platform_credential`, such as `"security": [{ "staff_session": ["candidates:write"] }, { "platform_credential": ["candidates:write"] }]` for creating a candidate record, and again in the description of its 403 response. A staff operation that refuses every platform credential, as an administrator's, a staff member's own, and the signature of a report do, names `staff_session` alone. An operation that needs several scopes names them together, and one that takes either of two names each as an alternative.

An adapter of the [1EdTech Proctoring Services Specification 1.0](https://www.imsglobal.org/spec/proctoring/v1p0) needs a platform credential with `examinations:read`, `admission:write`, `invigilation:read`, and `invigilation:write` alone: it admits an entry, suspends, resumes, and terminates its attempt, grants it time, and records what the service flags as an incident.

A request whose staff session's roles, or whose platform credential's scopes, lack a scope it needs is refused with 403 and `missing_scope`, naming the scope in `detail`. Whatever their roles, a staff member reads and changes their own staff member; only an administrator's staff session administers the staff members and the platform credentials and chooses [who marks an examination](marking.md#who-marks-an-examination), whatever the scopes, and any other request is refused with 403 and `administrator_required`. In an examination with [rooms](examinations.md#rooms), an invigilator or a coordinator who is not an administrator acts on the entries their assignments cover alone, and is refused others with 403 and `not_assigned`; they release and read its start code, read its quit password of Safe Exam Browser, and read and sign its report, only with an assignment that covers one of its entries.

## Identifiers

An identifier is a UUIDv7 written as a type prefix, `_`, and 26 characters of Crockford's base32 alphabet in lower case, as the kernel's are:

| Prefix | Identifies |
|---|---|
| `org` | An organisation |
| `stf`, `ses`, `pcr` | A staff member, a staff session, and a platform credential |
| `cnd`, `grp` | A candidate record, and a group of them |
| `exm` | An examination |
| `ent`, `inc` | An entry, and an incident |
| `rsp` | A response to mark |
| `mrk` | A mark |
| `cor` | A correction of a score |
| `aud` | An audit record |
| `prv` | A preview |
| `itm`, `tst`, `sec`, `stm`, `rot` | An item, a test, a section, such as a question set, a stimulus, which a passage is, and a root, which holds them with the files they name, of the item bank, the kernel's identifiers of them |
| `att`, `fil` | An attempt, and a file a candidate uploaded in one, the kernel's identifiers of them |

An identifier in the path with another type's prefix is answered as not found, and one in a body member with `invalid_request`, naming the member. An identifier of another organisation's resource is answered exactly as one that names no resource:

```sh
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/examinations/$record" \
  --cookie "__Host-provatia-staff-session=$session"
```

## Representation

Bodies are JSON, `application/json`, but for a file, such as a photo or the rows of an import, and a change is a JSON merge patch, `application/merge-patch+json` (RFC 7396): a member it omits stays, `null` removes one where the [OpenAPI description](#openapi-description) takes it, and so within an object, such as an examination's `rank`; a list is replaced whole. A time is an RFC 3339 time in UTC, before the year 9999, such as `2027-01-11T08:00:00Z`, in a member named for what happens then, followed by `_at`, such as `closes_at`. A list is answered a page at a time, oldest first unless its operation says otherwise, as `data` and, when more follow, `next_cursor`, which the next request passes as `cursor`; `limit` takes from 1 to 100 entries a page, 100 when omitted:

```sh
first=$(staff "$PROVATIA_PLATFORM_URL/v1/content?limit=1")
jq --exit-status '(.data | length) == 1 and (.next_cursor | type) == "string"' <<<"$first" >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/content?limit=1&cursor=$(jq --raw-output '.next_cursor' <<<"$first")" \
  | jq '.data | length'
```

```json
1
```

A control character, one of Unicode's general category Cc, is refused with 422 and `invalid_request` in a name, a title, a reference, an email address, the path and the description of a picture, and a text that limits a list; a mark's comment may hold tabs and line breaks, and no other:

```sh
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/candidate-records?starts_with=2027%00" \
  --cookie "__Host-provatia-staff-session=$session"
```

A candidate's name or reference, a group's name, a room, and a cell of an import of staff members are refused in the same way when they start as a spreadsheet program's formula does, with `=`, `+`, `-`, or `@`, or the full-width form of one, so that no file the platform writes holds a cell that runs. A hyphen further on stays, as in `2027-0042`.

U+FFFE and U+FFFF, which no XML document holds, are refused alike in each of these but an email address, a comment included.

A candidate's name and reference, a group's name, a room, and a staff member's display name and email address are held in Unicode Normalization Form C, in which `é` is one code point, and are answered so, whichever way they were sent. White space at either end of these, and of any other name or title, is taken off, as are characters without a width, such as U+200B, so a cell of a spreadsheet with a blank names nobody new; a name of nothing else is refused as an empty one is. A `starts_with`, a `reference`, or a `room` that limits a list is read in the same form (`specs/platform/api-conventions` "One spelling of names").

## Changes

A change is made on the resource as it was read, with `ETag` and `If-Match`, as one of the kernel's is ([Changes](../kernel-api/conventions.md#changes)): when a colleague saved first, the change is refused with 412 and `precondition_failed`, and one without `If-Match` with 428 and `precondition_required`. What the platform derives from other resources, such as an entry's `state` or an examination's number of `entries`, changes no tag:

```sh
change "$PROVATIA_PLATFORM_URL/v1/me" --data '{"locale": null}' > /dev/null
read=$(tag_of "$PROVATIA_PLATFORM_URL/v1/me")
change "$PROVATIA_PLATFORM_URL/v1/me" --data '{"locale": "id"}' | jq '{locale}'
refused 412 precondition_failed "$PROVATIA_PLATFORM_URL/v1/me" --request PATCH \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "Content-Type: application/merge-patch+json" --header "If-Match: $read" --data '{"locale": "en"}'
change "$PROVATIA_PLATFORM_URL/v1/me" --data '{"locale": null}' > /dev/null
```

```json
{ "locale": "id" }
```

A request that replaces a score, signs a report, or gives rooms to many is made in the same way, on what was read:

| Request | Its `If-Match` holds the `ETag` of |
|---|---|
| [Changing a mark](marking.md#changing-a-mark) | `GET /v1/responses/{response}`, whose tag the marker's own mark alone changes |
| [Correcting a score](marking.md#correcting-a-score) | `GET /v1/responses/{response}/marks` |
| Giving [an outcome a CAT engine left out](results.md#an-outcome-a-cat-engine-left-out) | `GET /v1/attempts/{attempt}/result` |
| Giving [a score from elsewhere](results.md#scores-from-elsewhere) | `GET /v1/examinations/{examination}/entries/{entry}`, whose tag its scores change too |
| Signing a report | `GET /v1/examinations/{examination}/report`, of the same `room` |
| Giving [rooms to many at once](examinations.md#rooms) | `GET /v1/examinations/{examination}` |

A `PUT` of what is held already is answered as carried out, whatever tag it names, so one whose answer was lost may be sent again as it was. Without an `If-Match`, these replace what a colleague stored:

- A list, of [candidates](examinations.md#from-a-list) or of candidate records, since it comes from a register that is right whatever is stored. Its answer gives what it changed as it was before.
- A candidate's photo: the last one stored stands.

## Idempotency

A request to a staff endpoint that creates a resource or acts on one may carry an `Idempotency-Key` header, as a request to the kernel may ([Idempotency](../kernel-api/conventions.md#idempotency)); the OpenAPI description names it among the parameters of each such operation. The keys of each organisation are kept apart, so one key may serve each. Repeated with the same key and the same request within 24 hours, the request creates nothing and acts on nothing, and is answered with the resource the first request created or acted on, as it now stands, without a secret that request disclosed:

```sh
first=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" --header "Idempotency-Key: register-0050" \
  --json '{"name": "Wayan Putra", "reference": "2027-0050"}')
again=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" --header "Idempotency-Key: register-0050" \
  --json '{"name": "Wayan Putra", "reference": "2027-0050"}')
jq --exit-status --argjson again "$again" '.id == $again.id' <<<"$first" >/dev/null
```

The same key with another request is refused with 422 and `idempotency_key_reused`:

```sh
refused 422 idempotency_key_reused "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "Idempotency-Key: register-0050" --json '{"name": "Wayan Putra", "reference": "2027-0051"}'
```

## Errors

A refusal is a problem document, `application/problem+json` (RFC 9457), whose `code` names the problem and, for a request the platform refuses as invalid, whose `errors` names each `field`, a query parameter by its name or a member of the body by its JSON pointer, and what is wrong with it, or for a file each place in it, as the endpoint's page shows:

```sh
refused=$(curl "${curl_options[@]}" "$PROVATIA_PLATFORM_URL/v1/examinations" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json "{\"title\": \"Mars\", \"test\": \"$test\", \"test_version\": $test_version,
    \"opens_at\": \"2027-01-11T10:00:00Z\", \"closes_at\": \"2027-01-11T08:00:00Z\", \"attempt_limit\": 1}")
jq '{status, code, errors}' <<<"$refused"
```

```json
{
  "status": 422,
  "code": "invalid_request",
  "errors": [{ "field": "/closes_at", "detail": "must be later than opens_at" }]
}
```

| Status | Code | Means |
|---|---|---|
| 400 | `malformed_request` | The path or the query cannot be decoded, or the body cannot be received whole, is not JSON within its [bounds](../platform.md#limits), or, as a list to import, is not UTF-8 |
| 401 | `unauthenticated` | The request's secret is missing, unknown, or ended |
| 401 | `sign_in_failed` | A sign-in is not accepted, whatever was wrong |
| 403 | `missing_scope` | The staff session's roles, or the platform credential's scopes, lack the operation's scope, named in `detail` |
| 403 | `reauthentication_failed` | A change of one's password, or a confirmation, whose password or code is wrong, whichever it is |
| 403 | `confirmation_required` | The operation needs a confirmation, `POST /v1/me/confirmation`, within the last 10 minutes; nothing is changed, and the request may be repeated after one, with the same `Idempotency-Key` |
| 403 | `administrator_required` | The operation is an administrator's, and the request is no staff session of a staff member who holds the administrator role |
| 403 | `not_assigned` | An operation on an entry, or a read of what it holds, in an examination with [rooms](examinations.md#rooms), that no assignment of the staff member covers; a room that they are not assigned to, for an entry without one; a release or read of its start code, or a read or signature of its report, that no assignment covers an entry for; a change, publication, closing, or deletion of the examination, rooms given to many of its entries at once, or a removal of its last room, by a staff member assigned to rooms alone; a read or change of a candidate record each of whose entries is in such an examination and covered by none, or its entry, by its identifier or its group, in any examination; or a reading or marking of the responses of an examination that an administrator [chose others](marking.md#who-marks-an-examination) to mark |
| 403 | `staff_member_required` | A signature of a report by a platform credential |
| 403 | `cross_origin_request` | A staff request that changes something comes from [another origin](#requests-from-another-origin) |
| 403 | `safe_exam_browser_required` | A candidate request of an examination taken in [Safe Exam Browser](#safe-exam-browser) does not carry the hashes of its keys; for an access code, `configuration` gives where the browser reads the examination's configuration, and is absent where it is open with it, and computes a Browser Exam Key that the examination does not list |
| 403 | `organization_suspended` | Any operation that needs the kernel, while the operator [suspends the organisation](../operating.md#suspending-an-organisation); once they reinstate it, the request may be repeated |
| 404 | `not_found` | No resource of the organisation, or no endpoint, has the path |
| 405 | `method_not_allowed` | No endpoint at the path takes the method; `Allow` names those that one takes |
| 408 | `request_timeout` | Nothing of the body arrived for 1 minute, or a JSON body, a QTI document, or a list was not whole within 1 minute; the request may be sent again |
| 409 | `password_not_set` | An enrolment before the sign-in link set a password |
| 409 | `enrollment_not_started` | A confirmation before the enrolment |
| 409 | `email_address_in_use` | Another staff member of the installation has the email address, compared without regard to case |
| 409 | `last_administrator` | A change of staff members that would leave the organisation without an active administrator who has enrolled |
| 409 | `staff_member_active` | A removal of the name of a staff member who is active |
| 409 | `former_staff_member` | A change, a reset, or an activation of a staff member whose name is removed |
| 409 | `reference_in_use` | A candidate record whose reference another record of the organisation has |
| 409 | `group_name_in_use` | A group whose name another group of the organisation has |
| 409 | `photos_off` | A photo stored in an organisation that holds none |
| 409 | `photo_not_shown` | A photo asked for earlier than 24 hours before the opening of the entry's examination, or after its close |
| 409 | `examination_closed` | A change to a closed examination, or of an end that has passed |
| 409 | `examination_published` | A [change](examinations.md#changing-an-examination) a published examination does not take, or its deletion or that of one of its entries |
| 409 | `admission_closed` | A publication after the examination's `closes_at`, or an admission of an entry with no open attempt or a start of an attempt after it or during a close |
| 409 | `examination_changed` | A publication of a draft that was changed while the kernel was asked for its delivery, a first release while what the candidates read was changed, a withdrawal or reinstatement of an entry while the examination was closed, or a move or an addition while what an entry takes along, or the test that takes it, was changed; repeated, it acts on the examination as changed |
| 409 | `examination_not_published` | An operation of a published examination on a draft |
| 409 | `examination_not_closed` | A release, a computation of cohort scores, or a read or a signature of the report, before the close |
| 409 | `room_not_finished` | A read or a signature of the report of a room whose hours are not over, or in which someone has not finished |
| 409 | `too_few_entries` | [Rooms given to many at once](examinations.md#rooms), where fewer entries can be given one than the request names |
| 409 | `result_not_final` | A release that names entries without a final result, each named in `errors`; the `reason` of each entry a release that names none leaves out; and a [computation of cohort scores](results.md#cohort-scores) asked for while attempts await a mark, which `attempts` names |
| 409 | `cohort_scoring_in_progress` | A computation of cohort scores asked for while one of the examination is at work |
| 409 | `no_cohort_scores` | A computation of cohort scores asked for an examination that states none |
| 409 | `results_not_released` | A candidate's read of results not released to them, or review of an attempt before |
| 409 | `reports_off` | A download of the [score reports](results.md#score-reports) of an examination that issues none |
| 409 | `report_not_printable` | A download of a [score report](results.md#score-reports) with letters that none of its fonts has, which the detail names |
| 409 | `attempt_not_reviewable` | A candidate's review of an attempt of an examination whose candidates read their score alone |
| 409 | `result_chosen` | A candidate's [choice](results.md#cancelling-a-result) other than the one they made of a result, or a read of the result to choose after it |
| 409 | `choice_closed` | A candidate's first choice of a result, or a read of the result to choose, after the close, or where no result awaits a choice |
| 409 | `results_released` | A change of what candidates read after the first release |
| 409 | `examination_not_open` | An access code entered, or an attempt started, before the entry's hours, which begin at the problem's `opens_at`, in its `room` where it has one |
| 409 | `configuration_not_served` | A download of the configuration of [Safe Exam Browser](examinations.md#safe-exam-browser) of an examination not taken in it, or after the close; or, without `examinations:write`, of a draft, or more than 30 minutes before the opening |
| 409 | `no_quit_password` | A read of the [quit password](examinations.md#quit-password) of an examination not taken in Safe Exam Browser, or of a published one whose password was sealed under a [lost key](../operating.md#losing-a-key) |
| 409 | `attempt_limit_reached` | An access code of an entry that has made as many attempts as its examination allows, and has no result to read or to [choose](results.md#cancelling-a-result) |
| 409 | `attempt_terminated` | An access code of an entry whose last attempt staff terminated, which makes no other and has no result to read or to choose |
| 409 | `entry_not_waiting` | An admission or a refusal of an entry that is not waiting |
| 409 | `entry_waiting` | A withdrawal of an entry that is waiting |
| 409 | `attempt_open` | A withdrawal of an entry whose attempt is open, or such an entry left waiting by an admission of every waiting entry |
| 409 | `attempt_started` | A change of an entry's additional seconds once an attempt of it has started or is starting, or of an examination's `part_schedule` once an attempt of it has started |
| 409 | `attempt_changed` | A [move](examinations.md#moving-an-entry) of an entry whose candidate has begun or ended an attempt since the client read it |
| 409 | `no_open_attempt` | An intervention in an entry whose attempt is completed, or whose candidate never started one |
| 409 | `attempt_suspended` | A suspension of an attempt that is suspended |
| 409 | `attempt_not_suspended` | A resumption of an attempt that is in progress |
| 409 | `no_time_limit` | Time granted to a unit the test does not have or does not limit |
| 409 | `timed_unit_ended` | Time granted to a unit whose time is over for the attempt |
| 409 | `entry_not_admitted` | A start of an attempt, or a candidate session token, for an entry that is not admitted |
| 409 | `attempt_not_started` | A candidate session token for an admitted entry whose candidate has not started the attempt |
| 409 | `examination_suspended` | A start of an attempt while every attempt of the examination is suspended |
| 409 | `examination_settings_refused` | A start of an attempt the kernel refuses for the settings of the examination or of the entry |
| 409 | `nothing_presented` | A start of an attempt, or of a [preview](item-bank.md#previewing-content), to which the test would present no question: its candidate has chosen none of its [parts](examinations.md#context-of-the-attempts), or those they chose have closed |
| 409 | `entry_moved` | The access code or the reinstatement of an entry [moved](examinations.md#moving-an-entry) to another examination, whose `examination_title` and `opens_at` the refusal of the code gives |
| 409 | `entry_withdrawn` | The access code of an entry [withdrawn](examinations.md#withdrawal) |
| 409 | `entry_exists` | A move into an examination in which the candidate record has an entry |
| 409 | `start_code_closed` | A release of a start code of an examination that states none, is not published, or is outside the time of its release |
| 409 | `start_code_not_released` | A read of a start code, or a start of an attempt that needs one, before a coordinator released it |
| 409 | `no_response_to_mark` | No response of the item awaits the marker |
| 409 | `response_not_reserved` | A mark of a response not reserved to the marker |
| 409 | `response_not_settled` | A correction of a score of a response that awaits a mark, or a correction or a [change of a mark](marking.md#changing-a-mark) where the kernel does not hold the scores yet |
| 409 | `mark_stands` | A [change of a mark](marking.md#changing-a-mark) on which something was decided, which only a [correction](marking.md#correcting-a-score) replaces |
| 409 | `result_cancelled` | The [QTI document](results.md#results-as-qti-documents) of a result its candidate cancelled |
| 409 | `qti_identifier_in_use` | An assembled test whose QTI identifier another test of the item bank has |
| 409 | `test_not_assembled` | The assembly, or a revision, of a test that was imported or made from a template |
| 409 | `test_assembled` | An [exchange of questions](item-bank.md#exchanging-questions) in a test that was assembled, which is revised instead |
| 409 | `questions_not_exchangeable` | An exchange of questions in a test that uses a file of its package, which its next version would lack, or that is [too large](item-bank.md#exchanging-questions) |
| 409 | `test_changed` | An exchange of questions in a version of a test that has a later one; read it again |
| 409 | `not_a_question_set` | A read, or a change, of a section that was imported [as a question set](item-bank.md#question-sets) |
| 409 | `question_not_editable` | A version of an item [read as a question](item-bank.md#questions) that holds what a question does not |
| 409 | `content_in_use` | A deletion of content that an examination, a test version, or a delivery references, as `referenced_by` states |
| 410 | `position_expired` | A read of the [event log](events.md#how-long-events-are-kept) after a position whose next events are deleted; `position` is the one to go on after |
| 412 | `precondition_failed` | A [change](#changes), or another request made on what was read, of a resource, a score, or a report changed since its `ETag` was read; read it again |
| 413 | `body_too_large` | A body over the [limit](../platform.md#limits) of its endpoint |
| 413 | `body_too_slow` | A package, a photo, or a file of a question not whole within 10 minutes, so that it is too long for the connection |
| 415 | `unsupported_media_type` | A body of another media type than the endpoint takes |
| 422 | `invalid_request` | A member, parameter, or identifier is not valid, or none that the endpoint takes, as `errors` names |
| 422 | `too_many_rows` | An import of a file of more than 10,000 rows |
| 422 | `idempotency_key_reused` | An [idempotency key](#idempotency) of another request |
| 422 | `password_too_common` | A password that is commonly used, or made of names known of the staff member |
| 422 | `invalid_content` | A content package or an assembled test the kernel refuses, with its reasons |
| 422 | `content_not_deliverable` | A test version that uses a feature the kernel does not deliver, which `detail` names |
| 422 | `cat_engine_refused` | A CAT engine or its token endpoint at an address the kernel does not call |
| 422 | `item_pool_mismatch` | A CAT engine's item pool for an adaptive section that differs from the section's items, which `errors` names |
| 422 | `too_many_entries` | An addition or a move of entries to a published examination that would then have more than 999,999, or the publication of one with more |
| 422 | `too_many_reports` | A download in one document of the [score reports](results.md#score-reports) of an examination, or of a room, that has more than 10,000 |
| 422 | `unknown_access_code` | No entry the candidate may enter has the access code |
| 422 | `start_code_wrong` | A start of an attempt with a start code of neither the current period nor the one before |
| 428 | `precondition_required` | A [change](#changes), or another request made on what was read, without `If-Match` |
| 500 | `internal_error` | A failure of the platform, logged; the request may be repeated |
| 502 | `cat_engine_failed` | The kernel reached no CAT engine or token endpoint, or one refused its call; the request may be repeated |
| 503 | `temporarily_unavailable` | The platform cannot serve the request now; it may be repeated after the seconds that the header `Retry-After` gives, as every answer with 503 does |
| 503 | `kernel_unavailable` | The kernel did not answer, failed, or stayed busy: a read, the start of an attempt, and a request with an idempotency key that it answers with 503 are sent to it again for up to 30 seconds first. The request may be repeated |

A request the kernel refuses for a reason the staff member cannot correct, such as a credential the operator revoked, is answered with 500 and logged.

## OpenAPI description

`GET /v1/openapi.json` serves the OpenAPI 3.1 description without a secret, and [`openapi.json`](openapi.json) holds it as committed. `@provatia/platform-client` holds the TypeScript types generated from it:

```sh
api "$PROVATIA_PLATFORM_URL/v1/openapi.json" | jq --exit-status '.openapi | startswith("3.1")' >/dev/null
```
