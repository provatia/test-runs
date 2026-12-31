# platform/api-conventions Specification

## Purpose

Defines what the assessment platform's HTTP API states beside the rules of both APIs (`specs/services/api-conventions`): its kinds of endpoint and how each is authenticated, the text it takes, its answers when the kernel fails, requests from other origins, and its client library.

## Requirements

### Requirement: Kinds of endpoint
The API SHALL have staff endpoints, which accept a staff session or a platform credential; sign-in endpoints, which accept an email address with its secrets, an invitation link, or a reset link; candidate endpoints, which accept an access code or an entry token; the endpoints of "Public endpoints"; and the health endpoints of `specs/services/operations` "Health reporting".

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
- **THEN** the assessment platform refuses with 422, naming the parameter

### Requirement: Bodies without an account
Signing in, choosing a password or confirming a code through a sign-in link, and entering an access code SHALL take a body of at most 16 KiB, and refuse a longer one with 413 and `body_too_large`, so that nobody without an account or an entry takes the memory of those who have one.

#### Scenario: Long body without an account
- **WHEN** a request without a staff session enters an access code with a body of more than 16 KiB
- **THEN** the assessment platform responds with 413 and the code `body_too_large`

### Requirement: Control characters in text
The assessment platform SHALL refuse with 422, naming the member or the parameter, a name, a title, a reference, an email address, the path and the description of a picture, and a text a list is limited to that hold a control character, one of Unicode's general category Cc, and a comment, a reason, and the text of an incident that hold one other than a tab, a line feed, or a carriage return. A sign-in whose email address holds one other than U+0000 SHALL be answered as one that is not accepted.

#### Scenario: Comment of two lines
- **WHEN** a marker records a mark with a comment of two lines, the second starting with a tab
- **THEN** the mark is recorded with the comment as given

### Requirement: Characters that no document holds
The assessment platform SHALL refuse U+FFFE and U+FFFF, which no XML document holds, as it does a control character ("Control characters in text") in each of the texts named there but an email address.

#### Scenario: Title that no document holds
- **WHEN** an author creates a question whose title holds U+FFFE
- **THEN** the answer is 422 with `invalid_request`, naming `/title`

### Requirement: One spelling of names
The assessment platform SHALL hold a candidate's name and reference, the name of a group, a room, and the display name and the email address of a staff member in Unicode Normalization Form C, count their characters in it, and read a text that limits a list by one of them so too, so that two texts that show the same letters name the same.

#### Scenario: Group named with a combining accent
- **WHEN** a group is named `Café` with the `é` as one code point, and a second is created with the `é` as `e` and a combining acute accent
- **THEN** the assessment platform refuses the second with 409 and `group_name_in_use`

#### Scenario: Room typed with a combining accent
- **WHEN** an invigilator is assigned to the room `Salón 1` with the `ó` as one code point, and an administrator gives an entry the room with the `ó` as `o` and a combining acute accent
- **THEN** the invigilator lists the entry, and the entries of the room written in either way hold it

#### Scenario: Staff member's name in a file of another system
- **WHEN** an organisation has the staff member "Renée", the first `é` as one code point, and an administrator imports a row of theirs with the `é` as `e` and a combining acute accent
- **THEN** the row is accepted as theirs, and a list limited to either spelling holds them

### Requirement: Names as a reader sees them
The assessment platform SHALL hold every name and title, and read a text that limits a list by one, without white space at its ends, with one plain space for that between two words, but for an ideographic space, and without a character that has no width, but for a joiner behind a letter of a script without capitals and a mark of direction between two other characters. It SHALL refuse one of nothing else.

#### Scenario: Blank beside a reference in a list
- **WHEN** an organisation holds `C-1`, and an administrator imports a list whose row holds `C-1` with a space behind it, and the same name and group with a U+200B behind them
- **THEN** no candidate record and no group is created

#### Scenario: Group whose name shows nothing
- **WHEN** a staff member creates a group named by three spaces, and another named by U+200B
- **THEN** the assessment platform refuses both with 422, naming `/name`

#### Scenario: Group named with a no-break space
- **WHEN** an organisation has the group "Year 12", and a staff member creates one whose name has a no-break space before the `12` and a U+200B within it
- **THEN** the assessment platform refuses it with 409 and `group_name_in_use`

#### Scenario: Name in Persian
- **WHEN** a staff member creates a group whose name has a U+200C between two Persian letters, and another of the same letters without it, which is seen otherwise
- **THEN** each group has its name as it was written

### Requirement: References and email addresses of what is seen
The assessment platform SHALL hold a candidate's reference and a staff member's email address, and read a text that limits a list by one, without any character that Unicode names `Default_Ignorable_Code_Point`, and with a plain space for any other white space, so that no two that look the same are held beside each other.

#### Scenario: Number copied from a web page
- **WHEN** an organisation holds the reference `8002`, and a staff member enters a list in an examination whose row has it with a U+200B between its zeros, and then lists the candidate records of the reference written so, and those that start with it
- **THEN** no candidate record is created, and both lists hold the one there is

#### Scenario: Email address with a soft hyphen
- **WHEN** an organisation has the staff member `rina@example.org`, and an administrator creates one with the address with a U+00AD in it
- **THEN** the assessment platform refuses it with 409 and `email_address_in_use`

### Requirement: Comparison without regard to case
Where the assessment platform compares names, references, or email addresses without regard to case, it SHALL do so for the letters of every alphabet, whatever the locale of its database.

#### Scenario: Capital letters outside ASCII
- **WHEN** in a database of the locale `C` an administrator creates a staff member with the email address `RENÉE@example.org` while another has `renée@example.org`, and lists the staff members that start with `RENÉE`
- **THEN** the creation is refused with 409 and the code `email_address_in_use`, and the list holds the other

### Requirement: Resources named in one request
The assessment platform SHALL refuse with 422, naming the member, a request that names more than 1,000 candidate records to enter in an examination or to add to a group, more than 1,000 entries to admit or to release, or more than 1,000 item versions to export, the kernel's bound.

#### Scenario: A thousand and one named
- **WHEN** a request enters 1,001 candidate records in an examination, adds them to a group, admits 1,001 entries, releases them, or exports 1,001 item versions
- **THEN** the assessment platform refuses it, naming the member, and changes nothing

### Requirement: Requests that take no key
An export, an import of candidate records, of staff members, or of the candidates of an examination, the adding of members to a group, the end of a preview, and a staff member's own operations SHALL take no idempotency key, since a repeat changes nothing more. The start of a preview SHALL take none either: each request starts another, which is removed as "Previews are removed" in `specs/platform/item-bank` states.

#### Scenario: Operations that take a key
- **WHEN** a client reads the published description
- **THEN** every `POST` operation of a staff endpoint names the parameter `Idempotency-Key`, but for those of this requirement and the sign-in, the sign-in link, and the sign-out

### Requirement: Requests made on what was read
A request to a staff endpoint that changes or deletes something that stands SHALL take an `If-Match` (`specs/services/api-conventions` "Changes made on what was read"), except an act of the moment, such as a pause or a close, one that itself names all that it changes, such as the release of named entries, and a staff member's own operations but the change of their settings.

#### Scenario: Operations made on what was read
- **WHEN** a client reads the published description
- **THEN** every operation of a staff endpoint that changes or deletes something that stands names the parameter `If-Match`, but for those of this requirement

### Requirement: Kernel failures
When the kernel does not answer a request the assessment platform makes for a staff or candidate request that acts on one resource, or answers with a failure of its own, the assessment platform SHALL respond with 503 and the code `kernel_unavailable`, and SHALL leave its own data as it was before the request, but for the move of an entry, which stands (`specs/platform/entries` "Move through a kernel failure").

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

### Requirement: No cross-origin access for staff
The staff and sign-in endpoints SHALL grant no cross-origin access.

#### Scenario: Staff endpoint from another origin
- **WHEN** a page of `https://exams.example` requests the list of candidate records with a platform credential
- **THEN** the response carries no `Access-Control-Allow-Origin` header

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

### Requirement: Requests the kernel is too busy for
Where the kernel answers with 503, the assessment platform SHALL send a read, a deletion, a change of a delivery or an attempt's review policy, a request with an idempotency key, the start of an attempt, and the issue of a candidate session token that revokes the earlier ones again, after the answer's `Retry-After` and a random pause of at most 1 second, doubling to 8, while the repeat begins within 30 seconds of the first request, before "Kernel failures" applies. It SHALL repeat no other.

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

### Requirement: Kernel's answer lost on its way
Where the connection breaks before the kernel's answer has come whole, or a proxy answers with 502 or 504 in its place, the assessment platform SHALL send a request that it would send again after a 503 ("Requests the kernel is too busy for") once more, after such a random pause and within the same 30 seconds. One for which no connection comes about SHALL NOT be sent again, or every screen would wait while the kernel is down, and SHALL count as not carried out.

#### Scenario: Answer lost once
- **WHEN** the kernel suspends an attempt for an invigilator, and a proxy that lost the connection to it answers with 502 in its place
- **THEN** the invigilator's request is answered with the entry, and the audit trail and the kernel's activity trail each hold one suspension

#### Scenario: Kernel that accepts no connection
- **WHEN** an administrator rescores a closed examination that ranks its entries while the kernel accepts no connection
- **THEN** the assessment platform responds with 503 and `kernel_unavailable`, and each entry keeps its rank
