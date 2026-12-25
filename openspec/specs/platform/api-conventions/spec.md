# platform/api-conventions Specification

## Purpose

Defines the rules common to every endpoint of the assessment platform's HTTP API: its kinds of endpoint and how each is authenticated, the conventions it shares with the kernel's API, requests from other origins, its published description, and its client library.

## Requirements

### Requirement: Kinds of endpoint
The API SHALL have staff endpoints, which accept a staff session or a platform credential; sign-in endpoints, which accept an email address with its secrets, an invitation link, or a reset link; candidate endpoints, which accept an access code or an entry token; the endpoints of "Public endpoints"; and the health endpoints of `specs/platform/operations` "Health reporting".

#### Scenario: Entry token on a staff endpoint
- **WHEN** a request lists examinations with an entry token
- **THEN** the assessment platform refuses with 401

#### Scenario: Platform credential on a candidate endpoint
- **WHEN** a request reads an entry's state for a candidate with a platform credential in place of an entry token
- **THEN** the assessment platform refuses with 401

### Requirement: Platform credentials are sent as bearer tokens
A platform credential and an entry token SHALL be accepted only in the `Authorization` header, as `Bearer` followed by the secret, and never in a path or a query.

#### Scenario: Platform credential in the query
- **WHEN** a request carries a platform credential in a query parameter and no `Authorization` header
- **THEN** the assessment platform refuses with 401

### Requirement: Representation and errors shared with the kernel
The API SHALL follow, with the assessment platform in the kernel's place and the organisation in the tenant's, the requirements "Versioned paths", "Typed identifiers", "Representation", "Request size", "JSON nesting", "Null characters", "Problem details for errors", "Methods of a path", and "Capped problem lists" of `specs/kernel/api-conventions`. Outside `/v1` and the health endpoints it SHALL serve the pages of the staff interface and of the candidate interface and no endpoint.

#### Scenario: Unversioned path
- **WHEN** a request lists examinations at `/examinations`
- **THEN** the answer is the staff interface's page and holds no examination, and the same request at `/v1/examinations` is answered with the examinations

#### Scenario: Identifier of another type
- **WHEN** a request retrieves an examination with the identifier of a candidate record
- **THEN** the assessment platform responds with 404

#### Scenario: Validation failure
- **WHEN** a request creates an examination with an empty title and an attempt limit of 0
- **THEN** the assessment platform responds with 422, the code `invalid_request`, and a problem document naming `/title` and `/attempt_limit`

#### Scenario: Oversized JSON body
- **WHEN** a request creates a candidate record with a body of 3 MiB
- **THEN** the assessment platform responds with 413 and the code `body_too_large`

### Requirement: Challenge of a 401
The API SHALL follow "Challenge of a 401" of `specs/kernel/api-conventions`, with the scheme `Cookie` where an endpoint takes a staff session.

#### Scenario: Challenge of a staff session
- **WHEN** a request reads the staff member of a staff session that has ended
- **THEN** the assessment platform responds with 401 and the challenge `Cookie realm="staff_session"`, for which a browser opens no dialog

### Requirement: Changes made on what was read
Every `PATCH` of the API SHALL be a conditional request (RFC 9110, section 13.1.1): the answers to a `GET` of a resource a `PATCH` changes and to the `PATCH` SHALL carry an `ETag`, and a `PATCH` SHALL send it back as `If-Match`, compared strongly. One without `If-Match` SHALL be refused with 428 and the code `precondition_required` (RFC 6585, section 3), and one whose `If-Match` names no tag the resource has now with 412 and `precondition_failed`, each changing nothing.

#### Scenario: Colleague's change first
- **WHEN** two administrators read a staff member, one changes their display name with the `If-Match` of the `ETag` read, and the other then changes their roles with the same `If-Match`
- **THEN** the second change is refused with 412 and `precondition_failed`, and the staff member has the first administrator's name and the roles they had

#### Scenario: Change without a tag
- **WHEN** a request changes the title of an examination without `If-Match`
- **THEN** the assessment platform refuses it with 428 and `precondition_required`, and the title is unchanged

### Requirement: What an entity tag covers
The entity tag of a resource SHALL change when a member that a `PATCH` of it changes does, and not for a member derived from other resources, such as an examination's number of entries or an entry's state, so that a change is refused for another change of the same members and not for a candidate's progress. No answer of the API is stored ("Answers are neither run nor kept"), so the tag serves no cache.

#### Scenario: Candidate's progress meanwhile
- **WHEN** an invigilator reads an entry, its candidate enters the access code, so that the entry waits, and the invigilator changes the entry's room with the `If-Match` of the `ETag` read
- **THEN** the room is changed

#### Scenario: Tag of a change
- **WHEN** a `PATCH` changes an examination
- **THEN** its answer's `ETag` is the one a `GET` of the examination then answers with, and a second `PATCH` with it as `If-Match` is carried out

### Requirement: Bodies without an account
Signing in, choosing a password or confirming a code through a sign-in link, and entering an access code SHALL take a body of at most 16 KiB, and refuse a longer one with 413 and `body_too_large`, so that nobody without an account or an entry takes the memory of those who have one.

#### Scenario: Long body without an account
- **WHEN** a request without a staff session enters an access code with a body of more than 16 KiB
- **THEN** the assessment platform responds with 413 and the code `body_too_large`

### Requirement: Control characters in text
The assessment platform SHALL refuse with 422, naming the member or the parameter, a name, a title, a reference, an email address, the path and the description of a picture, and a text a list is limited to that hold a control character, one of Unicode's general category Cc, and a comment, a reason, and the text of an incident that hold one other than a tab, a line feed, or a carriage return. A sign-in whose email address holds one other than U+0000 SHALL be answered as one that is not accepted.

#### Scenario: Null character in a name
- **WHEN** an invigilator creates a candidate record whose name holds U+0000
- **THEN** the assessment platform refuses with 422, naming `/name`, and no candidate record is created

#### Scenario: Null character in a filter
- **WHEN** an invigilator lists candidate records whose name or reference starts with a text that holds U+0000
- **THEN** the assessment platform refuses with 422, naming `starts_with`

#### Scenario: Comment of two lines
- **WHEN** a marker records a mark with a comment of two lines, the second starting with a tab
- **THEN** the mark is recorded with the comment as given

### Requirement: One spelling of names
The assessment platform SHALL hold a candidate's name and reference, the name of a group, a room, and the email address of a staff member in Unicode Normalization Form C, count their characters in that form, and bring to it a text a list of candidate records, entries, or results is limited to, so that two texts that show the same letters name the same.

#### Scenario: Group named with a combining accent
- **WHEN** a group is named `Café` with the `é` as one code point, and a second is created with the `é` as `e` and a combining acute accent
- **THEN** the assessment platform refuses the second with 409 and `group_name_in_use`

#### Scenario: Room typed with a combining accent
- **WHEN** an invigilator is assigned to the room `Salón 1` with the `ó` as one code point, and an administrator gives an entry the room with the `ó` as `o` and a combining acute accent
- **THEN** the invigilator lists the entry, and the entries of the room written in either way hold it

### Requirement: Answers are neither run nor kept
Every response of the API SHALL carry headers with which a browser that opens its address runs no script in it, reads it as no other media type than its own, shows it in no frame of any page, and stores no copy of it.

#### Scenario: Answer opened in a browser
- **WHEN** a browser opens the address of any answer of the API
- **THEN** the response carries `Content-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`, `X-Content-Type-Options: nosniff`, and `Cache-Control: no-store`

### Requirement: Addresses kept from other sites
Every response of the assessment platform, of the API and of its pages, SHALL carry `Referrer-Policy: same-origin`, so that a browser tells no other site, the kernel included, which page it comes from: an address may hold the number of a score report (OWASP ASVS 5.0, requirement 3.4.5).

#### Scenario: Request to the kernel from a page
- **WHEN** a browser opens the page of a score report, or the address of an answer of the API
- **THEN** the response carries `Referrer-Policy: same-origin`

### Requirement: HTTPS alone
Every response of the assessment platform, of the API and of its pages, SHALL carry `Strict-Transport-Security: max-age=31536000; includeSubDomains`, so that a browser that has reached it once over HTTPS sends it no request over HTTP for a year, on which a person on the network would read a password typed into the sign-in page (OWASP ASVS 5.0, requirement 3.4.1).

#### Scenario: Page and answer read over HTTPS
- **WHEN** a browser opens the sign-in page of the staff interface, and the address of an answer of the API
- **THEN** each response carries `Strict-Transport-Security: max-age=31536000; includeSubDomains`

### Requirement: Pagination shared with the kernel
Every list endpoint of the API SHALL follow "Cursor pagination" and "Page size" of `specs/kernel/api-conventions`, but for an export, which answers with a file the whole of what it exports, such as the access codes as comma-separated values (`specs/platform/examinations` "Disclosing access codes") or the results of an examination.

#### Scenario: Iterating to the end
- **WHEN** a client lists the 250 entries of an examination without a `limit` and follows the cursors until none is returned
- **THEN** it receives pages of 100, 100, and 50 entries, holding each entry exactly once

#### Scenario: Limit too large
- **WHEN** a client lists candidate records with a `limit` of 101
- **THEN** the assessment platform refuses with 422, naming `limit`

### Requirement: Resources named in one request
The assessment platform SHALL refuse with 422, naming the member, a request that names more than 1,000 candidate records to enter in an examination or to add to a group, or more than 1,000 entries to admit or to release, and an export that names more than 100 item versions, the kernel's bound.

#### Scenario: A thousand and one named
- **WHEN** a request enters 1,001 candidate records in an examination, adds them to a group, admits 1,001 entries, or releases them
- **THEN** the assessment platform refuses it, naming the member, and changes nothing

### Requirement: Idempotency shared with the kernel
Every staff endpoint that creates a resource or triggers an action, but those of "Requests that take no key", SHALL follow "Idempotency keys", "Idempotent creation", "Idempotency key reuse", "Idempotent actions", and "Idempotency window" of `specs/kernel/api-conventions`, with keys kept apart for each organisation.

#### Scenario: Repeated admission
- **WHEN** a client admits a waiting entry with an idempotency key and repeats the request with the same key and body
- **THEN** the entry is admitted once, with one `entry.admitted` event, and both responses return the entry

#### Scenario: Repeated staff member creation
- **WHEN** an administrator repeats the creation of a staff member with the same idempotency key and body
- **THEN** one staff member exists, and the second response holds no invitation link

### Requirement: Requests that take no key
An export, an import of candidate records or of staff members, the adding of members to a group, the end of a preview, and a staff member's own operations SHALL take no idempotency key, since a repeat changes nothing more. The start of a preview SHALL take none either: each request starts another, which is removed as "Previews are removed" in `specs/platform/item-bank` states.

#### Scenario: Operations that take a key
- **WHEN** a client reads the published description
- **THEN** every `POST` operation of a staff endpoint names the parameter `Idempotency-Key`, but for those of this requirement and the sign-in, the sign-in link, and the sign-out

### Requirement: Kernel failures
When the kernel does not answer a request the assessment platform makes for a staff or candidate request that acts on one resource, or answers with a failure of its own, the assessment platform SHALL respond with 503 and the code `kernel_unavailable`, and SHALL leave its own data as it was before the request, but for the move of an entry, which stands (`specs/platform/examinations` "Move through a kernel failure").

#### Scenario: Admission while the kernel is down
- **WHEN** an invigilator admits a waiting entry while the kernel accepts no connection, and its candidate presses Start
- **THEN** the entry is `admitted`, since an admission asks nothing of the kernel, and the start is answered with 503 and `kernel_unavailable`, the entry still `admitted` with no attempt

### Requirement: Request repeated after a kernel failure
A request that "Kernel failures" refused, repeated within the kernel's idempotency window, SHALL have the effect of one request, whether or not the kernel acted on the first.

#### Scenario: Failure after the kernel acted
- **WHEN** the kernel starts an attempt for a candidate's Start, the assessment platform fails before it records the start, and the candidate presses Start again
- **THEN** the entry has that attempt and has made 1 attempt, and the kernel holds one attempt of the candidate in the delivery

### Requirement: Requests with a staff session from another origin
The assessment platform SHALL refuse with 403 and the code `cross_origin_request` every request that carries a staff session and whose method is not `GET` or `HEAD`, unless its `Origin` header names the assessment platform's own origin.

#### Scenario: Form on another site
- **WHEN** a page of `https://elsewhere.example` posts a request to close an examination from the browser of a signed-in administrator
- **THEN** the assessment platform refuses with 403 and `cross_origin_request`, and the examination is unchanged

### Requirement: Cross-origin access for candidates
The candidate endpoints SHALL be usable from a page of any origin, and the staff and sign-in endpoints SHALL grant no cross-origin access.

#### Scenario: Candidate page of another origin
- **WHEN** a page of `https://exams.example` sends an access code to a candidate endpoint
- **THEN** the browser lets the page read the response

#### Scenario: Staff endpoint from another origin
- **WHEN** a page of `https://exams.example` requests the list of candidate records with a platform credential
- **THEN** the response carries no `Access-Control-Allow-Origin` header

### Requirement: Published API description
The assessment platform SHALL serve an OpenAPI description of its API, without a credential, and every response of the API SHALL conform to it.

#### Scenario: Description retrieved
- **WHEN** a client requests `/v1/openapi.json` without a credential
- **THEN** the assessment platform returns the description, which names every endpoint of the API

### Requirement: Client library
The assessment platform's API SHALL have a TypeScript client library whose types are generated from the published description, and which the staff interface and the candidate interface use for every request they make to it.

#### Scenario: Refusal reported by the client library
- **WHEN** the assessment platform refuses a request sent through the client library
- **THEN** the library reports the problem document of the refusal, with its code

### Requirement: Public endpoints
The API SHALL have public endpoints, which accept no token and read a score board, a score report and its keys, or the configuration and quit page of Safe Exam Browser.

#### Scenario: Report keys read without a token
- **WHEN** a request with no token and no sign-in reads the report keys of an organisation
- **THEN** the assessment platform returns them

### Requirement: Names shared with the kernel
The API SHALL follow "Names of times" and "Location of a creation" of `specs/kernel/api-conventions`, with the assessment platform in the kernel's place.

#### Scenario: Member holding a time
- **WHEN** the members of the published API description that hold a time are read
- **THEN** the name of each ends in `_at`, as `reservation_ends_at` of a response taken to mark does

#### Scenario: Location of a candidate record
- **WHEN** a request creates a candidate record
- **THEN** the assessment platform answers 201 with `Location` naming `/v1/candidate-records/{record}` of the record created, at which a `GET` reads it

### Requirement: Requests the kernel is too busy for
Where the kernel answers with 503, as when it is overloaded, the assessment platform SHALL send a read, a request with an idempotency key, the start of an attempt, and the issue of a candidate session token that revokes the earlier ones again, after the answer's `Retry-After` and a random pause of at most 1 second, doubling to 8, while the repeat begins within 30 seconds of the first request, before it responds as "Kernel failures" states. It SHALL send no other request again.

#### Scenario: Kernel busy for a moment
- **WHEN** the kernel answers a candidate's Start with 503 and `temporarily_unavailable`, and then is no longer busy
- **THEN** the candidate's Start is answered with the attempt, and the kernel holds one attempt of the candidate

#### Scenario: Time the kernel asks to wait
- **WHEN** the kernel answers a start of an attempt with 503 and `Retry-After: 1`
- **THEN** the assessment platform sends the start again more than 1.5 seconds later, and less than 2.5

#### Scenario: Kernel busy past the time of a request
- **WHEN** the kernel answers a start of an attempt with 503 and `Retry-After: 30`
- **THEN** the assessment platform sends it once, and responds with 503 and `kernel_unavailable`

#### Scenario: Request that changes something answered with 503
- **WHEN** the kernel answers with 503 the issue of a candidate session token that keeps the earlier ones
- **THEN** the assessment platform sends it once
