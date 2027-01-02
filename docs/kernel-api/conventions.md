# API conventions

The rules every endpoint follows, which `specs/services/api-conventions`, `specs/kernel/api-conventions`, and `specs/kernel/access` require.

## Paths

Every endpoint is under `/v1`. The only paths outside it are the [health checks](../operating.md#health) `/health/live` and `/health/ready`, which an orchestrator probes; any other path answers 404 with the problem code `not_found`:

```sh
refused 404 not_found "$PROVATIA_URL/deliveries" --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

A path names an act on a resource by a noun, the one the specs call the act by, as the assessment platform's API does:

| Act | Path |
|---|---|
| Suspending an attempt | `POST /v1/attempts/{attempt}/suspension` |
| Closing a delivery | `POST /v1/deliveries/{delivery}/close` |

A path parameter is named for what it holds, in both APIs: `{content}` a content object's identifier, as in `/v1/content/{content}`, and `{item_key}` an item's key within an attempt, as in `/v1/attempts/{attempt}/items/{item_key}/responses`. A verb whose noun is another word, such as `suspend`, names no path. A resource is created by a `POST` to its collection, the plural its other paths name it by, such as `POST /v1/deliveries`. Its answer, `201 Created`, names in `Location` the path at which a `GET` reads what it created, where there is one, such as `Location: /v1/deliveries/<delivery>`; without it, RFC 9110, section 15.3.2, takes the collection to be what was created. `pnpm check-api-conventions` refuses a description that breaks these rules.

## Secrets and scopes

A management request carries an API credential, and a candidate request a candidate session token, as a bearer token:

```http
Authorization: Bearer pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_<64 hexadecimal digits>
```

| Secret | Form | Stored as | Lifetime |
|---|---|---|---|
| API credential | `pvk_`, the tenant's identifier, `_`, and 32 random bytes in hexadecimal | Its SHA-256 digest, so it is shown once, when issued | Until it is revoked or, when issued with an expiry time, until then |
| Candidate session token | The tenant's identifier, `_`, and 32 random bytes in hexadecimal | Its SHA-256 digest | 12 hours from issue, without an inactivity limit, since a candidate who reads or is offline sends no request; it authorises the candidate operations of one attempt |
| Asset URL grant | [Assets](assets.md#asset-urls) | Not stored; the signature is checked with a key the kernel keeps for each tenant | Its window and the next ([Assets](assets.md#validity-and-caching)) |

An operator issues, lists, and revokes API credentials with `provatia-kernel credential` ([Commands](../operating.md#of-the-kernel)); a secret begins with its tenant's identifier for the reason [Tenants](../kernel.md#tenants) gives.

A request whose secret is missing, unknown, revoked, or expired is refused with `401` and `unauthenticated`. The response's `WWW-Authenticate` header holds the challenge RFC 9110, section 15.5.2, requires: the `Bearer` scheme of RFC 6750 with a realm naming the secret the endpoint takes, `api_credential` or `candidate_session_token`, and, when the request carried a bearer token, the error `invalid_token` (RFC 6750, section 3.1):

```http
WWW-Authenticate: Bearer realm="api_credential", error="invalid_token"
```

A request without a credential is refused with the challenge alone:

```sh
refused 401 unauthenticated "$PROVATIA_URL/v1/content"
challenge=$(curl "${curl_options[@]}" --output /dev/null --dump-header - "$PROVATIA_URL/v1/content" \
  | tr -d '\r' | sed -n 's/^www-authenticate: //Ip')
test "$challenge" = 'Bearer realm="api_credential"'
```

An API credential carries scopes, each of which grants a set of operations:

| Scope | Grants |
|---|---|
| `content:read` | Reading content: tests, sections, items, stimuli, their versions and descriptions, the content list, the files of a root, and exports |
| `content:write` | Creating roots, assets, tests, sections, items, stimuli, and their versions, giving an item its topic, deleting content, and importing packages |
| `deliveries:read` | Reading and listing deliveries |
| `deliveries:write` | Creating, updating, closing, rescoring, and deleting deliveries, and giving an attempt a review policy of its own |
| `attempts:read` | Retrieving and listing attempts, and reading an attempt's activity trail |
| `attempts:write` | Starting, suspending, resuming, and terminating attempts, granting time, issuing and revoking candidate session tokens, and erasing candidates |
| `results:read` | Reading and listing results, their revisions, and the views of their items, and downloading the files candidates uploaded |
| `results:score` | Supplying external scores |
| `events:read` | Reading the event log |

The OpenAPI description names the scope of each operation in the operation's security requirement, such as `"security": [{ "api_credential": ["content:read"] }]` for listing content. A request whose credential lacks that scope is refused with `403` and `missing_scope`, and the challenge names the scope with the error `insufficient_scope` (RFC 6750, section 3.1):

```http
WWW-Authenticate: Bearer realm="api_credential", error="insufficient_scope", scope="content:read"
```

`GET /v1/credential` returns the API credential the request carries, whatever its scopes, without its secret, so that a client learns its tenant and what it may do before it acts:

```json
{ "id": "crd_01m92pkxv0e2gsdxbq5m1vj0hw", "tenant": "ten_01m92pkxq2ebc9va3d6mefk9v4", "scopes": ["content:read", "events:read"], "expires_at": null }
```

```sh
api "$PROVATIA_URL/v1/credential" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  | jq --exit-status '(.tenant | startswith("ten_")) and (.scopes | index("attempts:write") != null) and (has("secret") | not)' >/dev/null
```

## Identifiers

A resource's identifier is a UUIDv7 written as a type prefix, `_`, and 26 characters of Crockford's base32 alphabet in lower case, such as `itm_01m92px12tetsrnqd61a3davm3`. The identifiers one kernel instance makes sort in the order it created their resources; instances whose clocks differ may order theirs differently. That of an asset is a UUIDv8, made of its root and its path, and that of a candidate file a random UUIDv4, which does not tell when it was uploaded. An identifier in the path with another type's prefix is answered as not found, and one in a body member or a query parameter is refused with `invalid_request`, naming the member or parameter. An identifier of another tenant's resource is answered exactly as one that names no resource, so a request learns nothing of another tenant's resources ("Tenant isolation" in `specs/kernel/access`).

An attempt's identifier where a delivery's is expected names no delivery:

```sh
refused 404 not_found "$PROVATIA_URL/v1/deliveries/$attempt" --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

| Prefix | Resource |
|---|---|
| `ten` | Tenant |
| `crd` | API credential |
| `itm` | Item |
| `tst` | Test |
| `sec` | Section |
| `stm` | Stimulus |
| `rot` | Root |
| `ast` | Asset |
| `dlv` | Delivery |
| `att` | Attempt |
| `fil` | Candidate file, a file a candidate uploaded as a response |
| `res` | Result |
| `ers` | Erasure, a request to erase a candidate, which the events of its acceptance and its end name |

## Representation

| What | Sent as | At most | Otherwise |
|---|---|---|---|
| A JSON body, with `snake_case` members and RFC 3339 times in UTC | `application/json` | 2 MiB | `body_too_large` |
| A QTI document | `application/xml` | 2 MiB | `body_too_large` |
| A content package | `application/zip` | 128 MiB | `body_too_large` |
| Arrays and objects within one another | | 32 levels | `malformed_request` |
| The arrays and objects of a JSON body, and their entries and members | | 30,000 together | `malformed_request` |
| A string or a query parameter holding U+0000, which PostgreSQL stores in no text | | None | `invalid_request`, naming it |

A body has a time to arrive. One of which nothing comes for 1 minute is refused with `request_timeout`, as is a JSON body or a QTI document that is not whole within 1 minute, and the request may be sent again. A package or an asset has 10 minutes, and a candidate file 27; one that is not whole by then is refused with `body_too_slow`, since it is too long for the connection.

A request that is refused before its body has arrived is answered at once. The kernel then reads and drops what the client still sends, for up to 30 seconds and until 5 pass without a byte, and closes the connection when the body has not ended by then: closed earlier, it could be reset, and the answer lost (RFC 9112, section 9.6). A client that waits for `100 Continue` is given the refusal in its place.

A time is written with any offset, and is before the year 9999; the kernel answers in UTC. A member that holds a time is named for what happens then, followed by `_at`, such as `created_at` or `ends_at`.

A JSON request body is an object. A request with faults is refused with an entry in `errors` for each missing, invalid, or unknown member, named by a JSON pointer such as `/test_version`, and for each query parameter that is invalid or that the endpoint does not take, named by its name. The URL of an asset may carry any query, which is ignored.

The body of a `PATCH` is a JSON merge patch (RFC 7396):

- It is sent as `application/merge-patch+json`; another media type is refused with `unsupported_media_type`, and the header `Accept-Patch` names this one.
- A member it gives replaces the resource's, and a member it omits stays. So does each member of an object, such as the `config_key` of a delivery's `safe_exam_browser`; a list is replaced whole.
- A member set to `null` is removed where the [description](#description) takes `null` for it, as for a delivery's `ends_at`. Elsewhere `null` is refused with `invalid_request`, as for its `safe_exam_browser`, whose keys stay.

A list answers with its resources in `data`, a page at a time ([Pagination](#pagination)).

## Changes

A change is made on the resource as it was read (RFC 9110, section 13.1.1). A `GET` of a resource that a `PATCH` changes, and the `PATCH`, answer with an `ETag`, the entity tag of what a change of it changes, and a `PATCH` sends it back as `If-Match`. A change of a resource changed since it was read, as when another client changed it first, is refused with 412 and `precondition_failed`, and changes nothing: read the resource again, and change that. A change without `If-Match` is refused with 428 and `precondition_required`; only the scores of a [result](scoring.md#its-correction) are taken with or without it. What the kernel changes of itself, such as a delivery's `state` at its close, changes no tag, and `If-Match: *` makes the change whatever the resource holds now:

```sh
read=$(tag_of "$PROVATIA_URL/v1/deliveries/$delivery")
change "$PROVATIA_URL/v1/deliveries/$delivery" --data '{"title": "Planets, morning"}' | jq '{title}'
refused 412 precondition_failed "$PROVATIA_URL/v1/deliveries/$delivery" --request PATCH \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --header "Content-Type: application/merge-patch+json" \
  --header "If-Match: $read" --data '{"title": "Planets"}'
change "$PROVATIA_URL/v1/deliveries/$delivery" --data '{"title": "Planets"}' >/dev/null
```

```json
{ "title": "Planets, morning" }
```

## Pagination

A list is ordered by identifier, an attempt's activity trail by sequence, and what was corrected since a delivery by when it was stored, the latest first, and each is returned a page at a time. `limit` sets the number of resources on a page, from 1 to 100, 100 when omitted; a page of results ends sooner where they take more than 8 MiB. When more resources follow, the page carries `next_cursor`, which is passed as `cursor` to get the next page:

```sh
api "$PROVATIA_URL/v1/content?kind=item&limit=2" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  | jq '{data: [.data[] | {id, kind}], next_cursor}'
```

```json
{ "data": [ { "id": "itm_01m92px12vfn7bbw0f26cw8ms9", "kind": "item" }, { "id": "itm_01m92px12wew8b2brayzn6by49", "kind": "item" } ], "next_cursor": "01m92px12wew8b2brayzn6by49" }
```

A list has a fixed order, and a page holds the resources after the one its cursor names, so no resource that existed when iteration began is skipped or returned twice. A resource created during iteration may appear or not, and so may content corrected again meanwhile, which then comes first. A cursor is opaque: it is passed back as received. Followed two at a time, the tenant's items are the items of one page of 100, the default:

```sh
items=()
cursor=
while :; do
  page=$(api --get "$PROVATIA_URL/v1/content" --data-urlencode kind=item --data-urlencode limit=2 ${cursor:+--data-urlencode "cursor=$cursor"} \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL")
  items+=($(jq --raw-output '.data[].id' <<<"$page"))
  cursor=$(jq --raw-output '.next_cursor // empty' <<<"$page")
  test -n "$cursor" || break
done
api "$PROVATIA_URL/v1/content?kind=item" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  | jq --exit-status --arg items "${items[*]}" '[.data[].id] | join(" ") == $items' >/dev/null
refused 422 invalid_request "$PROVATIA_URL/v1/content?kind=item&limit=101" --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

## Idempotency

A management request that creates a resource, acts on one, or issues a candidate session token may carry an `Idempotency-Key` header of 1 to 255 visible ASCII characters. The keys of each tenant are kept apart, so one key may serve each. Repeated with the same key and the same request within 24 hours, it creates nothing new but a candidate session token, acts on nothing, and is answered with the resource the first request created or acted on:

| First request | Repeat |
|---|---|
| Created a resource, `201` | `201`, the same resource, a content object as of the version the first request stored, or `404` with `not_found` when it was deleted since |
| Started an attempt | `200`, the same attempt, with a new candidate session token, or `404` with `not_found` once its candidate is erased; once the erasure's data is removed the key is forgotten, and a repeat starts anew |
| Issued a candidate session token | `201`, a new candidate session token |
| Closed or rescored a delivery | `200`, or `202` for a rescoring, the delivery in its current state, or `404` with `not_found` when it was deleted since |
| Suspended, resumed, granted time to, or terminated an attempt | `200`, the attempt in its current state |
| Supplied external scores | `200`, the result as of its current revision |
| Erased a candidate | `202`, the same erasure; once its data is removed the key is forgotten, and a repeat erases anew |
| Failed | Treated as a first request: a failed request does not use up its key |
| Still in progress | Waits for it |
| Differed in body or parameters | Refused with `idempotency_key_reused` |

A launch tool that repeats a start after a timeout gets the attempt it started, with a new candidate session token, and a key used again for another candidate is refused:

```sh
start='{"candidate": "candidate-1d3e"}'
first=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Idempotency-Key: start-1d3e" --json "$start")
again=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Idempotency-Key: start-1d3e" --json "$start")
jq --exit-status --argjson first "$first" \
  '.attempt.id == $first.attempt.id and .candidate_session_token.token != $first.candidate_session_token.token' \
  <<<"$again" >/dev/null
refused 422 idempotency_key_reused "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --header "Idempotency-Key: start-1d3e" \
  --json '{"candidate": "candidate-8e2f"}'
```

A suspension repeated with its key after the attempt was resumed acts on nothing, and answers with the attempt in progress:

```sh
retried=$(jq --raw-output '.attempt.id' <<<"$first")
for action in suspension resumption suspension; do
  key=$([ "$action" = suspension ] && echo suspend-1d3e || echo resume-1d3e)
  answer=$(api --request POST "$PROVATIA_URL/v1/attempts/$retried/$action" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --header "Idempotency-Key: $key")
done
jq --exit-status '.state == "in_progress"' <<<"$answer" >/dev/null
api --request POST "$PROVATIA_URL/v1/attempts/$retried/termination" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" >/dev/null
```

### Order of suspensions and resumptions

Two requests sent one after the other may arrive the other way round, and the kernel carries them out as they arrive: a resumption that was on its way for long would undo the suspension asked for after it. A client that suspends and resumes for several people at once therefore numbers what it asks for of each attempt, and states the number as the `order`. The highest then decides, in whichever order the requests arrive:

| A request with an `order` | Answer |
|---|---|
| Lower than the highest taken | `409` with `stale_order`; nothing changes |
| Not lower, and the attempt stands so already | `409` with `attempt_suspended` or `attempt_not_suspended`; its order counts as taken |
| Not lower otherwise | `200`, and its order counts as taken |

```sh
numbered=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-5b7a"}' | jq --raw-output '.attempt.id')
api "$PROVATIA_URL/v1/attempts/$numbered/suspension" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"order": 2}' >/dev/null
refused 409 stale_order "$PROVATIA_URL/v1/attempts/$numbered/resumption" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --json '{"order": 1}'
api --request POST "$PROVATIA_URL/v1/attempts/$numbered/termination" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" >/dev/null
```

## Errors

An error is an RFC 9457 problem details document, served as `application/problem+json`, with a stable `code`:

```json
{ "type": "about:blank", "title": "Forbidden", "status": 403, "code": "missing_scope", "detail": "this operation needs the scope content:read, which the credential does not have" }
```

A request whose head cannot be read is answered without a body: with 400 where it is not HTTP, 414 where its target is longer than 65,534 bytes, and 431 where it has more than 100 headers or is longer than 408 KiB. The 416 of an [asset's range](assets.md#byte-ranges) has none either.

A problem lists each fault in `errors`, up to 100, and `detail` counts the rest. An entry names:

| Fault in | Named by |
|---|---|
| A query parameter, or a member of the body | Its name, or a JSON pointer; and the `line` and `column` in the member when it holds a document, as a PNP document does |
| A QTI document | The `line` and `column`, counted from 1 |
| A file of a package or of a root | Its path in `file`, and the `line` and `column` when the fault has one |
| A candidate's response | A JSON pointer to it among the item's `responses`, such as `/responses/RESPONSE` |

For example:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_content", "detail": "the document is not valid QTI 3.0.1; errors lists each violation", "errors": [ { "line": 2, "column": 1, "detail": "qti-assessment-item lacks the required attribute title" } ] }
```

A delivery requested of a delivery's identifier, which is no test, and of version 0 is refused with an entry for each of the two members:

```sh
answer=$(curl "${curl_options[@]}" "$PROVATIA_URL/v1/deliveries" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$delivery\", \"test_version\": 0}")
jq --exit-status '.status == 422 and .code == "invalid_request" and ([.errors[].field] | sort) == ["/test", "/test_version"]' \
  <<<"$answer" >/dev/null
```

A [save](candidate.md#saving-responses) or a [submission](candidate.md#submitting-an-item) refuses a response that breaks a constraint its interaction declares with an entry for each, which `constraint` names. A response that is no value the interaction gives, such as a choice it does not offer or a value of another type, has one entry without `constraint`. Here one choice is selected where `min-choices` is 2, and a text does not match its `pattern-mask`:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_response", "detail": "responses break constraints their interactions declare; errors lists each", "errors": [ { "pointer": "/responses/MOONS", "constraint": "min_choices", "detail": "the response to MOONS selects fewer choices than the 2 required" }, { "pointer": "/responses/NAME", "constraint": "pattern_mask", "detail": "the response to NAME does not match its pattern mask" } ] }
```

[`openapi.json`](openapi.json) says of each code, in the schema `ProblemCode`, when a request is refused with it, and in `ResponseConstraint` what each constraint asks for. An operation lists the codes that refuse it by their status.

## Answers in a browser

Each answer carries headers for the browser that the player runs in, or that opens an address of the API:

| Header | Value | Effect |
|---|---|---|
| `Cache-Control` | `no-store`; an [asset](assets.md) has a `max-age` instead | A computer that candidates share keeps no question, response, or result in its browser's cache |
| `Content-Security-Policy` | `default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`; an asset and a candidate's file have `sandbox` alone | The browser runs no script of an answer, and no page shows one in a frame |
| `Referrer-Policy` | `same-origin` | The browser tells no other site the address, which for an asset holds a grant |
| `Strict-Transport-Security` | `max-age=31536000; includeSubDomains` | The browser uses HTTPS alone for a year |
| `X-Content-Type-Options` | `nosniff` | The browser takes the body for the media type stated |

The player keeps what a page reload or a lost connection needs in a [store of its own](../player.md#the-life-of-an-answer), and none of it in the browser's cache.

## Description

`GET /v1/openapi.json` serves, without authentication, the OpenAPI 3.1 description of the API, committed as [`openapi.json`](openapi.json). The router and the description are built from one list of handlers, so an endpoint is served exactly when it is described; [Generated files](../testing.md#generated-files) gives the command that regenerates the committed copy. The types of `@provatia/kernel-client` and of the Rust crate `provatia-kernel-client` are generated from it when they are built.

| Construct | Description |
|---|---|
| Operation | An `operationId` of its own, such as `get_current_item`, which a generated client takes as the operation's name |
| Variable value: a response or an outcome | The `QtiValue` schema: the JSON binding of QTI values of the QTI 3 Best Practices and Implementation Guide, Appendix C |
| Path parameter | One segment, except the asset route's final `{path}`, which takes the rest of the path, `/` included |
| CORS preflight of a candidate endpoint | Answered for its route, not described as an operation, since it is the browser's question whether it may call the operation |

The kernel's tests send every request through a client that checks each response against the description: its status and media type must be described for the operation, and a JSON body must match the described schema with no member the schema does not name.
