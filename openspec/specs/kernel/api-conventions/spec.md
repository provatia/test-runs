# kernel/api-conventions Specification

## Purpose

Defines the rules every endpoint of the HTTP API follows: kinds of endpoint, versioning, identifiers, representation, errors, pagination, idempotency, cross-origin access, the published description, and the client libraries built on it.

## Requirements

### Requirement: Kinds of endpoint
Every endpoint of the HTTP API SHALL be of one of three kinds, each accepting only its own credential: a management endpoint, an API credential; a candidate endpoint, a candidate session token; an operator endpoint, the operator credential. The exceptions are the asset route, authorised by the signed grant in its path, and the published API description and the health endpoints, `/health/live` and `/health/ready` of `specs/kernel/operations` "Health reporting", which need none.

#### Scenario: Credential of each endpoint in the description
- **WHEN** the security requirement of every operation in the published API description is read
- **THEN** each operation other than the asset route and the description itself names exactly one of the API credential, the candidate session token, and the operator credential, and neither `/health/live` nor `/health/ready` is described

### Requirement: Versioned paths
Every endpoint of the HTTP API other than the health endpoints SHALL be served under the path prefix `/v1`, and the kernel SHALL respond with 404 to any other path.

#### Scenario: Unversioned path
- **WHEN** a client requests `/deliveries`
- **THEN** the kernel responds with 404

### Requirement: Typed identifiers
Every resource SHALL be identified by an opaque string that begins with a prefix naming its type, and the kernel SHALL respond with 404, stating the expected identifier type, to an identifier whose prefix does not match the type the endpoint expects.

#### Scenario: Identifier of the wrong type
- **WHEN** a client requests a delivery using an identifier with the attempt prefix
- **THEN** the kernel responds with 404 and a problem stating the expected identifier type

### Requirement: Representation
Request and response bodies SHALL be JSON with `snake_case` member names and RFC 3339 UTC timestamps, except QTI documents in the content endpoints (`application/xml`), content packages (`application/zip`), assets, and candidate files uploaded and downloaded (each in its own media type). A QTI or PNP document inside a JSON body, such as an item's markup or the PNP document of an attempt, SHALL be a string member holding its XML.

#### Scenario: Timestamp format
- **WHEN** a client retrieves any resource that carries a creation time
- **THEN** the time is an RFC 3339 string in UTC

#### Scenario: PNP document in a JSON body
- **WHEN** a client starts an attempt whose JSON body carries a PNP document as a string member and later retrieves the attempt
- **THEN** the attempt's PNP document is returned as a string member holding the same XML

### Requirement: Request size
The kernel SHALL refuse with 413 and the code `body_too_large` a JSON body or a QTI document longer than 2 MiB. Content larger than that arrives as a content package or an asset; an uploaded asset, a candidate file, and a content package have the limits of `specs/kernel/content-repository` "Assets", `specs/kernel/candidate-session` "Candidate files", and `specs/kernel/content-repository` "Package size".

#### Scenario: Oversized JSON body
- **WHEN** a client sends a body of 3 MiB to create a delivery
- **THEN** the kernel responds with 413 and the code `body_too_large`

### Requirement: Time for a body
The kernel SHALL refuse with 400 and the code `malformed_request` a JSON body or a QTI document it has not received within 1 minute, and a content package, an asset, or a candidate file it has not received within 10 minutes, so that a client sending slowly holds no more of an instance's time.

#### Scenario: Body that stops arriving
- **WHEN** a client sends half of a JSON body and then nothing
- **THEN** the kernel refuses the request 1 minute after it began to read the body

#### Scenario: Package that stops arriving
- **WHEN** a client sends half of a content package and then nothing
- **THEN** the kernel refuses the request 10 minutes after it began to read the package

### Requirement: JSON nesting
The kernel SHALL refuse with 400 and the code `malformed_request` a JSON body whose arrays and objects nest more than 32 levels deep, deeper than any body the published API description defines, or that holds more than 30,000 values, each array, each object, and each entry and member of them counted as one. It SHALL refuse either before it holds the values in memory, of which they take about 100 times that of the body.

#### Scenario: JSON body nested too deep
- **WHEN** a client sends a JSON body whose arrays nest 33 levels deep
- **THEN** the kernel responds with 400 and the code `malformed_request`

#### Scenario: JSON body of very many values
- **WHEN** a client sends a JSON body of 2 MiB that holds 250,000 objects of one member each
- **THEN** the kernel responds with 400 and the code `malformed_request`

### Requirement: Length of a text
The kernel SHALL refuse with 422 and the code `invalid_request`, naming the member, a text of a request that names or identifies something, such as a title, a candidate identifier, an environment identifier, a save identifier, or a scorer identifier, when it is empty or longer than 255 characters.

#### Scenario: Candidate identifier of 256 characters
- **WHEN** a client starts an attempt for a candidate identifier of 256 characters
- **THEN** the kernel responds with 422, naming `/candidate`, and starts no attempt

### Requirement: Problem details for errors
Every error response but the 416 of an asset's range SHALL be an RFC 9457 problem details document carrying a machine-readable `code` that is the same wherever the condition occurs, and the kernel SHALL respond to a validation failure with 422, the code `invalid_request`, and one entry per invalid field or content diagnostic, and to a request the database did not serve in time, for want of a connection, a lock, or within the statement timeout, with 503 and `temporarily_unavailable`.

#### Scenario: Validation failure
- **WHEN** a client creates a delivery with two invalid fields
- **THEN** the kernel responds with 422 and a problem document listing both fields

#### Scenario: Same condition on two endpoints
- **WHEN** a client lists deliveries with a `limit` of 101 and lists content of kind `item` with a `limit` of 101
- **THEN** both responses carry the code `invalid_request`

#### Scenario: Database too busy
- **WHEN** a request waits for a lock past the lock timeout
- **THEN** the kernel responds with 503 and `temporarily_unavailable`

### Requirement: Challenge of a 401
Every 401 SHALL carry in `WWW-Authenticate` a challenge whose realm names the credential its endpoint takes (RFC 9110, section 15.5.2).

#### Scenario: Request without a credential
- **WHEN** a request lists content without an `Authorization` header
- **THEN** the kernel responds with 401 and the challenge `Bearer realm="api_credential"`

### Requirement: Wait after a 503
Every 503 of the API SHALL carry a `Retry-After` (RFC 9110, section 10.2.3): the 10 seconds `specs/kernel/content-repository` "Waiting for content's turn" states, and otherwise 1 second, since the kernel cannot foresee when its database answers again.

#### Scenario: Database too busy for a while
- **WHEN** a request waits for a lock past the lock timeout
- **THEN** the kernel's 503 carries `Retry-After: 1`

### Requirement: Methods of a path
The kernel SHALL respond with 405 and the code `method_not_allowed` to a request whose method no endpoint at its path takes, and SHALL name in the header `Allow` the methods that one takes.

#### Scenario: Method an endpoint does not take
- **WHEN** a client sends `PUT /v1/deliveries`, a path whose endpoints take `GET` and `POST`
- **THEN** the kernel responds with 405, the code `method_not_allowed`, and an `Allow` header that names those methods

### Requirement: Capped problem lists
A problem document SHALL list at most 100 invalid fields or content diagnostics, and SHALL state the number of further ones found beyond them.

#### Scenario: More than a hundred problems
- **WHEN** a client creates an item whose document has 150 diagnostics
- **THEN** the problem document lists the first 100 and states that 50 more were found

### Requirement: Cursor pagination
Every list endpoint SHALL return results in a stable order and SHALL return a cursor for the next page when more results exist. A resource created during iteration SHALL NOT cause another to be skipped or repeated.

#### Scenario: Iterating to the end
- **WHEN** a client lists the content of kind `item` of a tenant that holds 7 items, with a `limit` of 3 and follows the cursors until none is returned
- **THEN** it receives pages of 3, 3, and 1 items, holding each of the 7 items exactly once, and the third page carries no cursor

#### Scenario: Resource created during iteration
- **WHEN** a client lists the content of kind `item` of a tenant that holds 7 items, with a `limit` of 3, and 2 items are created after it has read the first page
- **THEN** the pages it receives hold each of the 7 items exactly once

### Requirement: Page size
Every list endpoint SHALL return at most 100 results a page, the largest page the list endpoints of Stripe's API return (Stripe API reference, "Pagination"), SHALL accept a `limit` from 1 to 100 that lowers it, and SHALL refuse any other `limit` with 422, naming `limit`.

#### Scenario: Limit too large
- **WHEN** a client lists content of kind `item` with a `limit` of 101
- **THEN** the kernel refuses the request, naming `limit`

#### Scenario: Limit omitted
- **WHEN** a client lists the content of kind `item` of a tenant that holds 120 items, giving no `limit`
- **THEN** the first page holds 100 items and a cursor for the next page

### Requirement: Changes made on what was read
Every `PATCH` of the API SHALL be a conditional request (RFC 9110, section 13.1.1): the answers to a `GET` of a resource a `PATCH` changes and to the `PATCH` SHALL carry an `ETag`, and a `PATCH` SHALL send it back as `If-Match`, compared strongly. One without `If-Match` SHALL be refused with 428 and the code `precondition_required` (RFC 6585, section 3), and one whose `If-Match` names no tag the resource has now with 412 and `precondition_failed`, each changing nothing.

#### Scenario: Two clients change a delivery
- **WHEN** two clients read a delivery, one changes its title with the `If-Match` of the `ETag` read, and the other then changes its review policy with the same `If-Match`
- **THEN** the second change is refused with 412 and `precondition_failed`, and the delivery has the first client's title and the review policy it had

#### Scenario: Change of a delivery without a tag
- **WHEN** a client changes the title of a delivery without `If-Match`
- **THEN** the kernel refuses it with 428 and `precondition_required`, and the title is unchanged

### Requirement: What an entity tag covers
The entity tag of a resource SHALL change when a member that a `PATCH` of it changes does, and not for what the kernel changes of itself, such as a delivery's `state` at its close.

#### Scenario: Delivery closed meanwhile
- **WHEN** a client reads a delivery, the delivery is closed, and the client changes its title with the `If-Match` of the `ETag` read
- **THEN** the title is changed, and the answer's `ETag` is the one a `GET` of the delivery then answers with

### Requirement: Idempotency keys
Every `POST` management and operator endpoint but the export, which changes nothing, SHALL accept an `Idempotency-Key` header of 1 to 255 visible ASCII characters, whose keys are kept apart for each tenant and for the operator, and SHALL refuse with 422 any other. A `PUT`, a `PATCH`, and a `DELETE` take none, since each names the state it leaves.

#### Scenario: Idempotency key with a space
- **WHEN** a client creates an item with the idempotency key `create red planet`
- **THEN** the kernel responds with 422 and the code `invalid_request`, naming `Idempotency-Key`, and creates no item

### Requirement: Idempotent creation
A repeat of a creation with the same key and body SHALL create nothing and return the resource the first request created, except that a secret disclosed only once is omitted, a candidate session token is issued anew, and a resource since deleted is answered as not found.

#### Scenario: Retry after a timeout
- **WHEN** a client repeats a delivery-creation request with the same idempotency key and body
- **THEN** the kernel returns the delivery created by the first request and creates no second delivery

#### Scenario: Repeated API credential issue
- **WHEN** an operator repeats a request that issues an API credential, with the same idempotency key and body
- **THEN** the kernel returns the same API credential without its secret and issues no second one

#### Scenario: Repeated attempt start
- **WHEN** a client repeats an attempt-starting request with the same idempotency key and body
- **THEN** the kernel returns the same attempt with a new candidate session token, different from the first

#### Scenario: Same key from two tenants
- **WHEN** clients of two tenants each create a delivery with the idempotency key `create-1`
- **THEN** each tenant has a delivery of its own

#### Scenario: Repeat after the resource was erased
- **WHEN** a client starts an attempt with an idempotency key, the candidate is erased, and the client repeats the request with the same key before the erasure's data is removed
- **THEN** the kernel answers that the attempt is not found and starts no new attempt

### Requirement: Idempotency key reuse
The kernel SHALL refuse with 422 and the code `idempotency_key_reused` a request that repeats an idempotency key of its tenant, or of the operator, with a different body.

#### Scenario: Key reused with a different body
- **WHEN** a client reuses an idempotency key with a different body
- **THEN** the kernel responds with 422 and the code `idempotency_key_reused`

### Requirement: Idempotent actions
A repeat, with the same `Idempotency-Key` and body, of a request that triggers an action SHALL NOT act again, and SHALL return the resource the action applied to in its current state.

#### Scenario: Repeated suspension
- **WHEN** a client suspends an attempt with an idempotency key, resumes it, and repeats the suspension with the same key and body
- **THEN** the kernel returns the attempt in progress and does not suspend it again

### Requirement: Idempotency window
The kernel SHALL honour an idempotency key for 24 hours after its first use, the age after which Stripe's API prunes a key (Stripe API reference, "Idempotent requests"), and SHALL treat a later request with that key as new, as it does one whose key "Completion of an erasure" in `specs/kernel/attempts` has it forget.

#### Scenario: Repeat after the window
- **WHEN** a client repeats a delivery-creation request with the same idempotency key and body 25 hours after the first
- **THEN** the kernel creates a second delivery

### Requirement: Cross-origin access for candidates
The candidate endpoints SHALL be callable from a browser on any origin using a candidate session token sent in the `Authorization` header, SHALL let the page read the `Retry-After` of their answers (Fetch standard, `Access-Control-Expose-Headers`), and SHALL NOT rely on cookies.

#### Scenario: Player embedded on another origin
- **WHEN** a page on a client's origin calls a candidate endpoint with a valid candidate session token
- **THEN** the browser permits the request, the kernel processes it, and the page may read the answer's `Retry-After`

### Requirement: Answers are neither run nor kept
Every response of the HTTP API but an asset at its asset URL SHALL carry `Cache-Control: no-store`, so that a computer candidates share keeps no question, response, or result of an attempt in its browser's cache, and every response but a file SHALL carry headers with which a browser that opens its address runs no script in it and shows it in no frame. An asset is stored until its URL expires, as "Asset URL lifetime" of `specs/kernel/candidate-session` states.

#### Scenario: Attempt read in a browser
- **WHEN** a candidate's browser reads the item on screen, saves a response, downloads a file of the attempt, ends the attempt, and reads its review
- **THEN** each response carries `Cache-Control: no-store`

#### Scenario: Refusal opened in a browser
- **WHEN** a browser opens the address of an item without an API credential
- **THEN** the response carries `Content-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`, `X-Content-Type-Options: nosniff`, and `Cache-Control: no-store`

#### Scenario: Computer shared after an attempt
- **WHEN** a candidate ends an attempt in a browser, goes back to its page, and closes the browser
- **THEN** the player shows the completed attempt, and the browser's cache on disk holds no response of the HTTP API but assets

### Requirement: Addresses kept from other sites
Every response of the HTTP API SHALL carry `Referrer-Policy: same-origin`, so that a browser that opens an asset names its address, which holds a grant, to no other site (OWASP ASVS 5.0, requirement 3.4.5).

#### Scenario: Asset that loads from another site
- **WHEN** a browser opens the address of an asset
- **THEN** the response carries `Referrer-Policy: same-origin`

### Requirement: Published API description
The kernel SHALL serve at `/v1/openapi.json` an OpenAPI 3.1 description of every endpoint other than the health endpoints, and of every parameter, request body, response, and error code the kernel implements, and of nothing it does not.

#### Scenario: Description matches behaviour
- **WHEN** every response the kernel produces in its test suite is checked against the served description
- **THEN** every response conforms to it

#### Scenario: Description lists every route
- **WHEN** the routes the kernel serves are compared with the paths and methods of `/v1/openapi.json`
- **THEN** every served route other than the health endpoints is described, and every described path and method is served

### Requirement: Client libraries
Provatia SHALL provide a TypeScript client library of every candidate endpoint and a Rust client library of the management endpoints the LTI tool uses: listing tests and retrieving a test's latest version, describing a test version, listing, retrieving, and creating deliveries, listing a delivery's attempts by candidate, starting attempts and issuing candidate session tokens, and reading the event log and results. Both SHALL conform to the API description and report a refusal by its `code`.

#### Scenario: Attempt started through the Rust client library
- **WHEN** a launch tool starts an attempt of a delivery for the candidate `candidate-7f3a` through the Rust client library
- **THEN** the library returns the attempt's identifier and its candidate session token as the kernel's response carries them

#### Scenario: Refusal reported by the TypeScript client library
- **WHEN** a candidate's save sent through the TypeScript client library states an item session revision that is no longer current
- **THEN** the library reports the refusal with the code `stale_revision`

### Requirement: Null characters
The kernel SHALL refuse with 422 and the code `invalid_request` a request whose query gives a parameter a value that holds the control character U+0000, naming the parameter, and one whose JSON body holds it in a string or in the name of a member, naming the member.

#### Scenario: Null character in a query
- **WHEN** a client lists content whose title contains `Mars` followed by U+0000
- **THEN** the kernel responds with 422 and the code `invalid_request`, naming `title`

#### Scenario: Null character in a JSON body
- **WHEN** a client creates a delivery whose title holds U+0000
- **THEN** the kernel responds with 422 and the code `invalid_request`, naming `/title`, and creates no delivery

### Requirement: Names in paths
A path of the HTTP API SHALL name an act on a resource by a noun, the one the specs call the act by, such as `suspension`, `close`, or `release`, and never by a verb whose noun is another word, such as `suspend`, and SHALL create a resource by a `POST` to the plural that names its collection, such as `/v1/deliveries`, and never to its singular, so that one act and one resource each have one name in the kernel's API and in the assessment platform's.

#### Scenario: Path named by a verb
- **WHEN** the paths of either published API description are read
- **THEN** none holds a verb whose noun is another word, and an attempt is suspended at `/v1/attempts/{attempt}/suspension`

#### Scenario: Creation at the singular of a collection
- **WHEN** the paths of either published API description that take a `POST` are read
- **THEN** none is the singular of a collection whose resources other paths name, as `/v1/delivery` would be beside `/v1/deliveries/{delivery}`

### Requirement: Names of path parameters
A path parameter of the HTTP API SHALL be named for what it holds, one name for one kind of value, `{item}` for an item's identifier and `{item_key}` for an item's key within an attempt, in the kernel's API and in the assessment platform's.

#### Scenario: Parameter of two kinds
- **WHEN** the path parameters of either published API description are read
- **THEN** no name holds values of two schemas, and an item's key within an attempt is `{item_key}`, as in `/v1/attempts/{attempt}/result/items/{item_key}`

### Requirement: Names of times
A member of a JSON body that holds a time SHALL be named for what happens at that time, followed by `_at`, such as `created_at` or `ends_at`.

#### Scenario: Member holding a time
- **WHEN** the members of the published API description that hold a time are read
- **THEN** the name of each ends in `_at`

### Requirement: Location of a creation
A `201` that answers a creation SHALL carry in `Location` the path at which a `GET` reads what it created, where there is one, since RFC 9110, section 15.3.2, takes a `201` without it to have created its target, the collection.

#### Scenario: Location of a started attempt
- **WHEN** a client starts an attempt of a delivery
- **THEN** the kernel answers 201 with `Location` naming `/v1/attempts/{attempt}` of the attempt started, at which a `GET` reads it
