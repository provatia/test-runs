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

Every answer carries `Content-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`, `X-Content-Type-Options: nosniff`, and `Cache-Control: no-store`, so that a browser that opens its address, such as that of an item's document, runs no script in it, no page shows it in a frame, and a shared computer keeps no copy of it.

Every answer and every page carries `Strict-Transport-Security: max-age=31536000; includeSubDomains`, so that a browser that has reached the platform once over HTTPS sends it nothing over HTTP for a year, where a person on the network would read what a staff member types. Each also carries `Referrer-Policy: same-origin`, so that a browser tells no other site the address a request comes from, which may hold the number of a score report.

## Safe Exam Browser

In an examination taken in Safe Exam Browser, an access code that would admit its entry or make it wait, and every request with the entry token of a waiting or an admitted entry, carry the hashes of the examination's keys, in the headers from which the kernel reads them ([Safe Exam Browser](../kernel-api/candidate.md#safe-exam-browser)).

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

A request whose staff session's roles, or whose platform credential's scopes, lack a scope it needs is refused with 403 and `missing_scope`, naming the scope in `detail`. Whatever their roles, a staff member reads and changes their own staff member; only an administrator's staff session administers the staff members and the platform credentials and chooses who marks an examination, whatever the scopes, and any other request is refused with 403 and `administrator_required`. In an examination with rooms, an invigilator or a coordinator who is not an administrator acts on the entries their assignments cover alone, and is refused others with 403 and `not_assigned`; they release and read its start code, and read its quit password of Safe Exam Browser, only with an assignment that covers one of its entries, read and sign the report of a room only with one that covers the room, and that of the examination only with one to the whole of it.

## Identifiers

An identifier is a UUIDv7, or for a response to mark a random UUIDv4, which tells a marker nothing of when the candidate answered, written as a type prefix, `_`, and 26 characters of Crockford's base32 alphabet in lower case, as the kernel's are:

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

A candidate's name and reference, a group's name, a room, and a staff member's display name and email address are held in Unicode Normalization Form C, in which `é` is one code point, and are answered so, whichever way they were sent. These, and any other name or title, are held as a reader sees them: without white space at either end, with one plain space between two words, and without characters that have no width, such as U+200B or U+00AD, which a text copied from a page brings, so a cell of a spreadsheet with a blank names nobody new. A joiner in a script such as Persian stays, as does a mark of direction inside a name, and a name of nothing else is refused as an empty one is. A reference and an email address hold no such character at all. A `starts_with`, a `reference`, a `room`, a `title`, or a `topic` that limits a list is read in the same form (`specs/platform/api-conventions` "Names as a reader sees them").

## Changes

A change is made on the resource as it was read, with `ETag` and `If-Match`, as one of the kernel's is ([Changes](../kernel-api/conventions.md#changes)): when a colleague saved first, the change is refused with 412 and `precondition_failed`, and one without `If-Match` with 428 and `precondition_required`. What the platform derives from other resources, such as an entry's `state` or an examination's number of `entries`, changes no tag. An examination's changes once it is published or closed. Of two changes made on one reading, the second is refused:

```sh
me=$PROVATIA_PLATFORM_URL/v1/me
tag=$(staff --dump-header - --output /dev/null "$me" | tr -d '\r' | sed -n 's/^etag: //Ip')
change=(--request PATCH --header "Content-Type: application/merge-patch+json" --header "If-Match: $tag")
staff "$me" "${change[@]}" --data '{"locale": "id"}' | jq '{locale}'
refused 412 precondition_failed "$me" "${change[@]}" --data '{"locale": "en"}' \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

```json
{ "locale": "id" }
```

A request that replaces a score, signs a report, or gives rooms to many, and the choice that a candidate makes of a result, are made in the same way, on what was read:

| Request | Its `If-Match` holds the `ETag` of |
|---|---|
| Changing a mark | `GET /v1/responses/{response}`, whose tag the marker's own mark alone changes |
| Correcting a score | `GET /v1/responses/{response}/marks` |
| Giving an outcome a CAT engine left out | `GET /v1/attempts/{attempt}/result` |
| Giving a score from elsewhere | `GET /v1/examinations/{examination}/entries/{entry}`, whose tag its scores change too |
| Keeping or cancelling a result | `GET /v1/entry/choice`, whose tag the outcomes that the candidate reads change |
| Signing a report | `GET /v1/examinations/{examination}/report`, of the same `room` |
| Giving rooms to many at once | `GET /v1/examinations/{examination}` |

A `PUT` of what is held already, and the choice made already, are answered as carried out, whatever tag they name, so that one whose answer was lost may be sent again as it was. Without an `If-Match`, these replace what a colleague stored:

- A list, of the candidates of an examination or of candidate records, since it comes from a register that is right whatever is stored. Its answer gives what it changed as it was before.
- A candidate's photo: the last one stored stands.

These may carry an `If-Match`, and are then refused with 412 once a colleague has changed what it names; without it, they take what is there:

| Request | Its `If-Match` holds the `ETag` of | Refused once a colleague has |
|---|---|---|
| Publishing or deleting an examination | `GET /v1/examinations/{examination}` | Changed it, or, before its deletion, published or closed it, or released a result of it |
| Deleting content | `GET /v1/content/{content}` | Stored another version of it |
| Deleting an entry of a draft | `GET /v1/examinations/{examination}/entries/{entry}` | Changed it, or given it a score |
| Giving an examination a list of candidates | The answer to the list with `preview` | Changed the room, the values, or a score of one |
| Importing candidate records | The answer to the file with `preview` | Created one, or changed the name or the groups of one |

A list longer than 1,000 candidates is sent in several requests, each looked at and taken by itself, so those before a refused one are taken.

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

[`openapi.json`](openapi.json) says of each code, in the schema `ProblemCode`, when a request is refused with it. An operation lists the codes that refuse it by their status.

A request the kernel refuses for a reason the staff member cannot correct, such as a credential the operator revoked, is answered with 500 and logged.

## OpenAPI description

`GET /v1/openapi.json` serves the OpenAPI 3.1 description without a secret, and [`openapi.json`](openapi.json) holds it as committed. `@provatia/platform-client` holds the TypeScript types generated from it:

```sh
api "$PROVATIA_PLATFORM_URL/v1/openapi.json" | jq --exit-status '.openapi | startswith("3.1")' >/dev/null
```
