# services/api-conventions Specification

## Purpose

Defines the rules that every endpoint of the two HTTP APIs, the kernel's and the assessment platform's, follows: paths, names, identifiers, representation, bounds on a body, errors, pagination, changes, idempotency, cross-origin access, and the published description. The kinds of endpoint, and what one API does besides, stand in `specs/kernel/api-conventions` and `specs/platform/api-conventions`.

## Requirements

### Requirement: Versioned paths
Every endpoint of an API but the health endpoints SHALL be served under the path prefix `/v1`. To any other path the kernel SHALL respond with 404, and the assessment platform with the pages of the staff interface and of the candidate interface and no endpoint.

#### Scenario: Unversioned path
- **WHEN** a client requests `/deliveries` of the kernel, and `/examinations` of the assessment platform
- **THEN** the kernel responds with 404, and the assessment platform with the staff interface's page, which holds no examination

### Requirement: Names in paths
A path SHALL name an act on a resource by a noun, the one the specs call the act by, such as `suspension`, `close`, or `release`, and never by a verb whose noun is another word, such as `suspend`, and SHALL create a resource by a `POST` to the plural that names its collection, such as `/v1/deliveries`, and never to its singular, so that one act and one resource each have one name in both APIs.

#### Scenario: Path named by a verb
- **WHEN** the paths of either published API description are read
- **THEN** none holds a verb whose noun is another word, and an attempt is suspended at `/v1/attempts/{attempt}/suspension`

#### Scenario: Creation at the singular of a collection
- **WHEN** the paths of either published API description that take a `POST` are read
- **THEN** none is the singular of a collection whose resources other paths name, as `/v1/delivery` would be beside `/v1/deliveries/{delivery}`

### Requirement: Names of path parameters
A path parameter SHALL be named for what it holds, one name for one kind of value in both APIs, such as `{delivery}` for a delivery's identifier and `{item_key}` for an item's key within an attempt.

#### Scenario: Parameter of two kinds
- **WHEN** the path parameters of either published API description are read
- **THEN** no name holds values of two schemas, and an item's key within an attempt is `{item_key}`, as in `/v1/attempts/{attempt}/result/items/{item_key}`

### Requirement: Names of times
A member of a JSON body that holds a time SHALL be named for what happens at that time, followed by `_at`, such as `created_at` or `ends_at`.

#### Scenario: Member holding a time
- **WHEN** the members of either published API description that hold a time are read
- **THEN** the name of each ends in `_at`, as `reservation_ends_at` of a response taken to mark does

### Requirement: Methods of a path
An API SHALL respond with 405 and the code `method_not_allowed` to a request whose method no endpoint at its path takes, and SHALL name in the header `Allow` the methods that one takes.

#### Scenario: Method an endpoint does not take
- **WHEN** a client sends `PUT /v1/deliveries`, a path whose endpoints take `GET` and `POST`
- **THEN** the kernel responds with 405, the code `method_not_allowed`, and an `Allow` header that names those methods

### Requirement: Typed identifiers
Every resource SHALL be identified by an opaque string that begins with a prefix naming its type, and an API SHALL respond with 404, stating the expected identifier type, to an identifier whose prefix does not match the type the endpoint expects.

#### Scenario: Identifier of the wrong type
- **WHEN** a client requests a delivery using an identifier with the attempt prefix, or an examination using that of a candidate record
- **THEN** the answer is 404, with a problem stating the expected identifier type

### Requirement: Representation
Request and response bodies SHALL be JSON with `snake_case` member names and RFC 3339 UTC timestamps, except QTI documents (`application/xml`), packages (`application/zip`), and files, each in its own media type. A QTI or PNP document inside a JSON body, such as an item's markup or the PNP document of an attempt, SHALL be a string member holding its XML.

#### Scenario: Timestamp format
- **WHEN** a client retrieves any resource that carries a creation time
- **THEN** the time is an RFC 3339 string in UTC

#### Scenario: PNP document in a JSON body
- **WHEN** a client starts an attempt whose JSON body carries a PNP document as a string member and later retrieves the attempt
- **THEN** the attempt's PNP document is returned as a string member holding the same XML

### Requirement: Request size
An API SHALL refuse with 413 and the code `body_too_large` a JSON body or a QTI document longer than 2 MiB. What is larger arrives as a package or a file, whose limits the specification of each states.

#### Scenario: Oversized JSON body
- **WHEN** a client sends a body of 3 MiB to create a delivery or a candidate record
- **THEN** the answer is 413 with the code `body_too_large`

### Requirement: Time for a body
An API SHALL refuse with 408 and the code `request_timeout` a body of which nothing has arrived for 1 minute, and a JSON body, a QTI document, or a list that is not whole within 1 minute: the client may send it again. It SHALL refuse with 413 and the code `body_too_slow` a package or another file that is not whole within 10 minutes, or the time that its specification gives: it is too long for the client's connection. A client sending slowly holds no more of an instance's time.

#### Scenario: Body that stops arriving
- **WHEN** a client sends half of a JSON body and then nothing
- **THEN** the request is refused with 408 and `request_timeout` 1 minute after the reading of the body began

#### Scenario: Package that stops arriving
- **WHEN** a client sends half of a content package and then nothing
- **THEN** the request is refused with 408 and `request_timeout` 1 minute after the last of it arrived

#### Scenario: Package over a slow line
- **WHEN** a client sends a content package that goes on arriving for more than 10 minutes
- **THEN** the request is refused with 413 and `body_too_slow` 10 minutes after the reading of the package began

### Requirement: Answer before the end of a body
An API SHALL give an answer that needs no more of the request's body, such as a refusal for a credential, at once and whole, before the rest of the body has arrived. It SHALL then read and drop the rest until the body ends, for at most 30 seconds, and until 5 seconds pass without a byte, so that a client that reads only once it has sent the body still reads the answer. It SHALL serve the next request of a connection whose body has ended, and close any other.

#### Scenario: Long upload refused at once
- **WHEN** a client whose session has ended sends a package of 30 MB
- **THEN** the answer 401 is whole at the client before the rest of the package has arrived, and once it has, the next request on the connection is answered

#### Scenario: Refused body without an end
- **WHEN** a client goes on sending one byte of a refused body each second
- **THEN** the connection is closed 30 seconds after the answer

#### Scenario: Refused body that stops arriving
- **WHEN** a client sends part of a refused body and then nothing
- **THEN** the connection is closed 5 seconds after its last byte

#### Scenario: Refusal in place of 100 Continue
- **WHEN** a client waits for `100 Continue` before it sends the body of a request that is refused
- **THEN** it is given the refusal, and is not asked for the body

### Requirement: JSON nesting
An API SHALL refuse with 400 and the code `malformed_request` a JSON body whose arrays and objects nest more than 32 levels deep, deeper than any body its description defines, or that holds more than 30,000 values, each array, each object, and each entry and member of them counted as one. It SHALL refuse either before it holds the values in memory, of which they take about 100 times that of the body.

#### Scenario: JSON body nested too deep
- **WHEN** a client sends a JSON body whose arrays nest 33 levels deep
- **THEN** the answer is 400 with the code `malformed_request`

#### Scenario: JSON body of very many values
- **WHEN** a client sends a JSON body of 2 MiB that holds 250,000 objects of one member each
- **THEN** the answer is 400 with the code `malformed_request`

### Requirement: What an endpoint does not take
An API SHALL refuse with 422 and the code `invalid_request` a request whose query gives a parameter, or whose JSON body a member, that its description does not name for the endpoint, naming each: a misspelt filter is not answered with everything, nor a misspelt setting left out in silence. An endpoint that serves a file of content at its path SHALL ignore a query, since a stylesheet beside the file may refer to it with one.

#### Scenario: Misspelt filter
- **WHEN** a client lists content with the parameter `titel`, or candidate records with `start_with`
- **THEN** the answer is 422 with the code `invalid_request`, naming the parameter

#### Scenario: Misspelt member
- **WHEN** a client creates a delivery whose body holds the member `titel`
- **THEN** the answer is 422 with the code `invalid_request`, naming `/titel`, and nothing is created

#### Scenario: File of content with a query
- **WHEN** a content stylesheet refers to a font as `icons.woff2?v=4.7`
- **THEN** the font is served

### Requirement: Secret typed as a parameter
The refusal of a parameter that an endpoint does not take SHALL NOT repeat its value, and SHALL cut its name, with `…`, where it is longer than any that the API has, since somebody may have typed a secret there.

#### Scenario: Credential in the place of a parameter
- **WHEN** a client lists examinations with a platform credential as the whole query
- **THEN** the answer is 422, naming no more of the credential than its first characters

### Requirement: Null characters
An API SHALL refuse with 422 and the code `invalid_request` a request whose query gives a parameter a value that holds the control character U+0000, naming the parameter, and one whose JSON body holds it in a string or in the name of a member, naming the member.

#### Scenario: Null character in a query
- **WHEN** a client lists content whose title contains `Mars` followed by U+0000, or candidate records whose name or reference starts with a text that holds it
- **THEN** the answer is 422 with the code `invalid_request`, naming `title` or `starts_with`

#### Scenario: Null character in a JSON body
- **WHEN** a client creates a delivery whose title holds U+0000, or a candidate record whose name does
- **THEN** the answer is 422 with the code `invalid_request`, naming `/title` or `/name`, and nothing is created

### Requirement: Problem details for errors
Every error response to a request whose head the service has read, but the 416 of an asset's range, SHALL be an RFC 9457 problem details document with a `code` that is the same wherever the condition occurs. A validation failure SHALL be answered with 422, `invalid_request`, and one entry for each invalid field or content diagnostic, and a request the database did not serve in time, for want of a connection, a lock, or within the statement timeout, with 503 and `temporarily_unavailable`.

#### Scenario: Validation failure
- **WHEN** a client creates a delivery, or an examination, with two invalid fields
- **THEN** the answer is 422 with a problem document listing both fields

#### Scenario: Faults within an object and beside it
- **WHEN** a client changes a delivery with an empty title and a `config_key` that is no hash, or a candidate record with an empty name and a time multiplier that is no number
- **THEN** the answer is 422 with a problem document listing both fields

#### Scenario: Same condition on two endpoints
- **WHEN** a client lists deliveries with a `limit` of 101 and lists content of kind `item` with a `limit` of 101
- **THEN** both responses carry the code `invalid_request`

#### Scenario: Database too busy
- **WHEN** a request waits for a lock past the lock timeout
- **THEN** the answer is 503 with `temporarily_unavailable`

### Requirement: Capped problem lists
A problem document SHALL list at most 100 invalid fields or content diagnostics, and SHALL state the number of further ones found beyond them.

#### Scenario: More than a hundred problems
- **WHEN** a client creates an item whose document has 150 diagnostics
- **THEN** the problem document lists the first 100 and states that 50 more were found

### Requirement: Challenge of a 401
Every 401 SHALL carry in `WWW-Authenticate` a challenge whose realm names the credential its endpoint takes (RFC 9110, section 15.5.2), with the scheme `Bearer`, or `Cookie` where an endpoint takes a staff session.

#### Scenario: Request without a credential
- **WHEN** a request lists the kernel's content without an `Authorization` header
- **THEN** the answer is 401 with the challenge `Bearer realm="api_credential"`

#### Scenario: Challenge of a staff session
- **WHEN** a request reads the staff member of a staff session that has ended
- **THEN** the answer is 401 with the challenge `Cookie realm="staff_session"`, for which a browser opens no dialog

### Requirement: Wait after a 503
Every 503 of an API SHALL carry a `Retry-After` (RFC 9110, section 10.2.3): 10 seconds where the request waited that long for a turn, such as one to read content or to check a password, and otherwise, but in a crowd (`specs/kernel/candidate-session` "Wait of a crowd after a 503"), 1 second, since neither service can foresee when what failed it answers again.

#### Scenario: Database too busy for a while
- **WHEN** a request waits for a lock past the lock timeout
- **THEN** the 503 carries `Retry-After: 1`

### Requirement: Cursor pagination
Every list endpoint SHALL return results in a stable order and SHALL return a cursor for the next page when more results exist. A resource created during iteration SHALL NOT cause another to be skipped or repeated. An export answers with a file the whole of what it exports, such as the results of an examination.

#### Scenario: Iterating to the end
- **WHEN** a client lists the 7 items of a tenant with a `limit` of 3, or the 250 entries of an examination without one, and follows the cursors until none is returned
- **THEN** it receives pages of 3, 3, and 1 items, or of 100, 100, and 50 entries, holding each exactly once, and the last page carries no cursor

#### Scenario: Resource created during iteration
- **WHEN** a client lists the content of kind `item` of a tenant that holds 7 items, with a `limit` of 3, and 2 items are created after it has read the first page
- **THEN** the pages it receives hold each of the 7 items exactly once

### Requirement: Page size
Every list endpoint SHALL return at most 100 results a page, the largest page the list endpoints of Stripe's API return (Stripe API reference, "Pagination"), SHALL accept a `limit` from 1 to 100 that lowers it, and SHALL refuse any other `limit` with 422, naming `limit`.

#### Scenario: Limit too large
- **WHEN** a client lists content of kind `item`, or candidate records, with a `limit` of 101
- **THEN** the request is refused with 422, naming `limit`

#### Scenario: Limit omitted
- **WHEN** a client lists the content of kind `item` of a tenant that holds 120 items, giving no `limit`
- **THEN** the first page holds 100 items and a cursor for the next page

### Requirement: Location of a creation
A `201` that answers a creation SHALL carry in `Location` the path at which a `GET` reads what it created, where there is one, since RFC 9110, section 15.3.2, takes a `201` without it to have created its target, the collection.

#### Scenario: Location of what a request created
- **WHEN** a client starts an attempt of a delivery, or creates a candidate record
- **THEN** the answer is 201 with `Location` naming `/v1/attempts/{attempt}` or `/v1/candidate-records/{record}` of what was created, at which a `GET` reads it

### Requirement: Changes by merge patch
The body of every `PATCH` SHALL be a JSON merge patch (RFC 7396), made as its section 2 states, within an object too: a member given takes the place of the one held, and one left out stays. `null` SHALL remove a member where the API description takes it, and SHALL be refused elsewhere, as for a delivery's `safe_exam_browser`. A change that leaves an object without a member it needs, or with one that does not go with its others, SHALL be refused with 422, naming the member, and change nothing.

#### Scenario: One member of an object
- **WHEN** a client changes the `config_key` alone of a delivery's `safe_exam_browser`, `shown_to_candidates` alone of an examination's `rank`, or `breaks` alone of a candidate record's `access_needs`
- **THEN** the delivery keeps its Browser Exam Keys, the rank its outcomes and its cut, and the candidate record its additional testing time

#### Scenario: Member of an object removed
- **WHEN** a client changes an examination with `{"rank": {"cut": null}}`, or an entry that has additional seconds for `P1` and `P2` with `{"additional_seconds": {"P1": null}}`
- **THEN** the rank has no cut and keeps its outcomes, and the entry keeps the seconds for `P2` alone

#### Scenario: Null for a member that stays
- **WHEN** a client changes a delivery that has keys of Safe Exam Browser with `{"safe_exam_browser": null}`
- **THEN** the change is refused with 422, naming `/safe_exam_browser`, and the delivery keeps its keys

#### Scenario: Object without a member it needs
- **WHEN** a client gives a `config_key` alone to a delivery without keys of Safe Exam Browser
- **THEN** the change is refused with 422 and the code `invalid_request`, naming `/safe_exam_browser/browser_exam_keys`, and the delivery has no keys

### Requirement: Changes made on what was read
Every `PATCH` SHALL be a conditional request (RFC 9110, section 13.1.1): the answers to a `GET` of a resource a `PATCH` changes and to the `PATCH` SHALL carry an `ETag`, and a `PATCH` SHALL send it back as `If-Match`, compared strongly. One without `If-Match` SHALL be refused with 428 and the code `precondition_required` (RFC 6585, section 3), and one whose `If-Match` names no tag the resource has now with 412 and `precondition_failed`, each changing nothing.

#### Scenario: Another's change first
- **WHEN** two clients read a delivery, or two administrators a staff member, one changes it with the `If-Match` of the `ETag` read, and the other then changes another member of it with the same `If-Match`
- **THEN** the second change is refused with 412 and `precondition_failed`, and the resource holds the first change alone

#### Scenario: Change without a tag
- **WHEN** a client changes the title of a delivery, or of an examination, without `If-Match`
- **THEN** the change is refused with 428 and `precondition_required`, and the title is unchanged

### Requirement: What an entity tag covers
The entity tag of a resource SHALL change when a member that a conditional request changes does, and that of an examination with its state and, once closed, a release, since its deletion takes results along. It SHALL change for nothing else, such as a delivery's `state`, an examination's number of entries, or an entry's state, so that no change is refused for a candidate's progress. It serves no cache, since no answer is stored ("Answers a browser does not keep" in `specs/services/operations`).

#### Scenario: Delivery closed meanwhile
- **WHEN** a client reads a delivery, the delivery is closed, and the client changes its title with the `If-Match` of the `ETag` read
- **THEN** the title is changed, and the answer's `ETag` is the one a `GET` of the delivery then answers with

#### Scenario: Candidate's progress meanwhile
- **WHEN** an invigilator reads an entry, its candidate enters the access code, so that the entry waits, and the invigilator changes the entry's room with the `If-Match` of the `ETag` read
- **THEN** the room is changed

#### Scenario: Tag of a change
- **WHEN** a `PATCH` changes an examination
- **THEN** its answer's `ETag` is the one a `GET` of the examination then answers with, and a second `PATCH` with it as `If-Match` is carried out

### Requirement: Idempotency keys
Every `POST` of the kernel's management endpoints but the export, and of the assessment platform's staff endpoints but those of "Requests that take no key" in `specs/platform/api-conventions`, SHALL accept an `Idempotency-Key` header of 1 to 255 visible ASCII characters and refuse any other with 422. Keys SHALL be kept apart for each tenant and each organisation. A `PUT`, a `PATCH`, and a `DELETE` take none, since each names the state it leaves.

#### Scenario: Idempotency key with a space
- **WHEN** a client creates an item with the idempotency key `create red planet`
- **THEN** the answer is 422 with the code `invalid_request`, naming `Idempotency-Key`, and no item is created

#### Scenario: Same key from two tenants
- **WHEN** clients of two tenants each create a delivery with the idempotency key `create-1`
- **THEN** each tenant has a delivery of its own

### Requirement: Idempotent creation
A repeat of a creation with the same key and body SHALL create nothing and return the resource the first request created, except that a secret disclosed only once is omitted, a candidate session token is issued anew, and a resource since deleted is answered as not found.

#### Scenario: Retry after a timeout
- **WHEN** a client repeats a delivery-creation request with the same idempotency key and body
- **THEN** the kernel returns the delivery created by the first request and creates no second delivery

#### Scenario: Repeated issue of a secret
- **WHEN** an administrator repeats the creation of a staff member with the same idempotency key and body
- **THEN** the same staff member is returned without an invitation link, and no second one exists

#### Scenario: Repeated attempt start
- **WHEN** a client repeats an attempt-starting request with the same idempotency key and body
- **THEN** the kernel returns the same attempt with a new candidate session token, different from the first

#### Scenario: Repeat after the resource was erased
- **WHEN** a client starts an attempt with an idempotency key, the candidate is erased, and the client repeats the request with the same key before the erasure's data is removed
- **THEN** the kernel answers that the attempt is not found and starts no new attempt

### Requirement: Idempotency key reuse
An API SHALL refuse with 422 and the code `idempotency_key_reused` a request that repeats an idempotency key with a different body.

#### Scenario: Key reused with a different body
- **WHEN** a client reuses an idempotency key with a different body
- **THEN** the answer is 422 with the code `idempotency_key_reused`

### Requirement: Idempotent actions
A repeat, with the same `Idempotency-Key` and body, of a request that triggers an action SHALL NOT act again, and SHALL return the resource the action applied to in its current state.

#### Scenario: Repeated suspension
- **WHEN** a client suspends an attempt with an idempotency key, resumes it, and repeats the suspension with the same key and body
- **THEN** the kernel returns the attempt in progress and does not suspend it again

#### Scenario: Repeated admission
- **WHEN** a client admits a waiting entry with an idempotency key and repeats the request with the same key and body
- **THEN** the entry is admitted once, with one `entry.admitted` event, and both responses return the entry

### Requirement: Idempotency window
An API SHALL honour an idempotency key for 24 hours after its first use, the age after which Stripe's API prunes a key (Stripe API reference, "Idempotent requests"), and SHALL treat a later request with that key as new, as the kernel does one whose key "Completion of an erasure" in `specs/kernel/attempts` has it forget.

#### Scenario: Repeat after the window
- **WHEN** a client repeats a delivery-creation request with the same idempotency key and body 25 hours after the first
- **THEN** the kernel creates a second delivery

### Requirement: Cross-origin access for candidates
The candidate endpoints of both APIs SHALL be usable from a page of any origin, with a token sent in the `Authorization` header and without a cookie, and SHALL let the page read the `Retry-After` of their answers (Fetch standard, `Access-Control-Expose-Headers`).

#### Scenario: Player embedded on another origin
- **WHEN** a page on a client's origin calls a candidate endpoint of the kernel with a valid candidate session token
- **THEN** the browser permits the request, the kernel processes it, and the page may read the answer's `Retry-After`

#### Scenario: Candidate page of another origin
- **WHEN** a page of `https://exams.example` sends an access code to a candidate endpoint of the assessment platform
- **THEN** the browser lets the page read the response

### Requirement: Published API description
Each API SHALL serve at `/v1/openapi.json`, without a credential, an OpenAPI 3.1 description of every endpoint other than the health endpoints, and of every parameter, request body, response, and error code it implements, and of nothing it does not.

#### Scenario: Description retrieved
- **WHEN** a client requests `/v1/openapi.json` of the assessment platform without a credential
- **THEN** the description names every endpoint of the API

#### Scenario: Description matches behaviour
- **WHEN** every response an API produces in its test suite is checked against the served description
- **THEN** every response conforms to it

#### Scenario: Description lists every route
- **WHEN** the routes an API serves are compared with the paths and methods of its `/v1/openapi.json`
- **THEN** every served route other than the health endpoints is described, and every described path and method is served
