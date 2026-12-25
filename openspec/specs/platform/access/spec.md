# platform/access Specification

## Purpose

Defines who may act on what in the assessment platform: the scopes, the six roles of staff members, the assignments that bind an invigilator or a coordinator to an examination or one room of it, platform credentials, and what only an administrator may do.

## Requirements

### Requirement: Scopes
Every operation on an organisation's data, except those of "Administration of staff and platform credentials", "A staff member's own operations", and the public endpoints of `specs/platform/api-conventions`, SHALL require a scope that this spec names for it, and reading a file of a result `content:read` besides `results:read`. The assessment platform SHALL refuse with 403, naming the scope required, a request whose staff session or platform credential lacks it.

#### Scenario: Missing scope
- **WHEN** a platform credential with only `results:read` lists candidate records
- **THEN** the assessment platform refuses with 403 and names `candidates:read`

#### Scenario: Marker reading a recorded answer
- **WHEN** a staff member holding only the marker role takes a response whose file is a recording, and plays it
- **THEN** the taken response gives the file under `marks:write`, with no other scope

#### Scenario: Score board without a scope
- **WHEN** a person who has not signed in reads the score board of an examination while it is on
- **THEN** the board is returned

### Requirement: Read scopes of content, candidates, and examinations
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `content:read` | Reading, listing, exporting, and previewing content |
| `candidates:read` | Reading and listing candidate records and groups |
| `examinations:read` | Reading and listing examinations and their entries |
| `invigilation:read` | Observing the attempts of an examination, and reading its incidents and the record of an entry |

#### Scenario: Record of an entry
- **WHEN** a platform credential with only `examinations:read` requests the record of an entry
- **THEN** the assessment platform refuses with 403 and names `invigilation:read`

### Requirement: Read scopes of marks, results, and records
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `marks:read` | Reading the marks of an examination with their markers |
| `results:read` | Reading and exporting results |
| `events:read` | Reading the event log |
| `audit:read` | Reading the audit trail |

#### Scenario: Audit trail with the events scope
- **WHEN** a platform credential with only `events:read` lists audit records
- **THEN** the assessment platform refuses with 403 and names `audit:read`

### Requirement: Write scopes of content, candidates, and examinations
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `content:write` | Importing, writing, classifying, assembling, and deleting content, with its files |
| `candidates:write` | Creating, changing, and importing candidate records, and changing and deleting groups |
| `examinations:write` | Creating, changing, publishing, and closing examinations, deleting draft ones, changing entries, disclosing and replacing access codes, and listing tests |

#### Scenario: Access codes with a read scope
- **WHEN** a platform credential with only `examinations:read` downloads the access codes of an examination
- **THEN** the assessment platform refuses with 403 and names `examinations:write`

#### Scenario: Question written with a read scope
- **WHEN** a platform credential with only `content:read` creates a question
- **THEN** the assessment platform refuses with 403 and names `content:write`

### Requirement: Write scopes of the conduct of an examination
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `admission:write` | Admitting and refusing waiting entries, and seeing their photos |
| `invigilation:write` | Suspending, resuming, granting time, terminating, recording incidents, reading the quit password of Safe Exam Browser, and signing reports |
| `marks:write` | Listing the examinations to mark, reading marking progress, taking, reading, and returning responses, and recording marks |

#### Scenario: Marking with the invigilation scope
- **WHEN** a platform credential with only `invigilation:write` takes a response to mark
- **THEN** the assessment platform refuses with 403 and names `marks:write`

### Requirement: Write scopes of results and records
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `results:release` | Releasing results, turning score boards on or off, setting `candidates_may_cancel` or `score_reports` to true, or, beyond a practice examination, `results_released` or `solutions_shown` to `at_completion` |
| `results:write` | Correcting scores, giving outcomes, rescoring, computing cohort scores again |
| `records:delete` | Erasing candidate records and deleting closed examinations |

#### Scenario: Releasing with a read scope
- **WHEN** a platform credential with only `results:read` releases the results of an examination
- **THEN** the assessment platform refuses with 403 and names `results:release`

#### Scenario: Score changed with the scope that releases
- **WHEN** a platform credential with `results:read` and `results:release` corrects a score, gives an outcome, rescores an examination, and has its cohort scores computed again, each in its own request
- **THEN** the assessment platform refuses each with 403 and names `results:write`

#### Scenario: Erasure by an invigilator
- **WHEN** a staff member holding only the invigilator role erases a candidate record
- **THEN** the assessment platform refuses with 403 and names `records:delete`

#### Scenario: Cancelling offered by an invigilator
- **WHEN** a staff member holding only the invigilator role creates an examination whose candidates may cancel a result
- **THEN** the assessment platform refuses with 403 and names `results:release`

#### Scenario: Score board turned on by an invigilator
- **WHEN** a staff member holding only the invigilator role turns on the score board of an examination
- **THEN** the assessment platform refuses with 403 and names `results:release`

### Requirement: Roles
A staff session SHALL have the scopes of its staff member's roles:

| Role | Scopes |
|---|---|
| Administrator | All |
| Author | `content:read`, `content:write` |
| Invigilator | `candidates:read`, `candidates:write`, `examinations:read`, `examinations:write`, `admission:write`, `invigilation:read`, `invigilation:write` |
| Coordinator | The invigilator's, and `coordination:write` |
| Marker | `marks:write` |
| Results | `examinations:read`, `marks:read`, `results:read`, `results:release` |

#### Scenario: Invigilator and the content
- **WHEN** a staff member holding only the invigilator role retrieves the XML of an item
- **THEN** the assessment platform refuses with 403 and names `content:read`

#### Scenario: Author and the results
- **WHEN** a staff member holding only the author role lists the results of an examination
- **THEN** the assessment platform refuses with 403 and names `results:read`

#### Scenario: Invigilator and the results
- **WHEN** a staff member holding only the invigilator role exports the results of an examination they admitted candidates to
- **THEN** the assessment platform refuses with 403 and names `results:read`

#### Scenario: Two roles
- **WHEN** a staff member holding the author and marker roles imports a package and then takes a response from a marking queue
- **THEN** both requests are accepted

#### Scenario: Coordinator of an examination
- **WHEN** a staff member holding only the coordinator role releases the start code of an examination, admits a waiting entry, and lists the results
- **THEN** the first two are accepted, and the third is refused with 403, naming `results:read`

#### Scenario: Results read and released, and not changed
- **WHEN** a staff member holding only the results role lists the examinations, reads the results of a closed one with the marks of an essay, releases them, and then corrects the score of the essay
- **THEN** the first three are accepted, and the fourth is refused with 403, naming `results:write`

### Requirement: Tests named without their content
A request with `examinations:write` and without `content:read` SHALL be able to list the tests of the item bank by identifier, title, and version, each with the outcome variables its test declares at test level, with their identifiers, labels, base types, cardinalities, and maxima, the QTI identifiers and titles of its test parts and sections, and whether it declares context variables. It SHALL receive no item, no document, and no other part of a test's description.

#### Scenario: Invigilator choosing a test
- **WHEN** a staff member holding only the invigilator role lists the tests available for an examination
- **THEN** each test is returned with its identifier, title, and versions, and with no item reference

#### Scenario: Invigilator choosing the outcomes to rank by
- **WHEN** a staff member holding only the invigilator role lists the tests, one of which declares the test outcomes `SCORE`, `TWK`, `TIU`, and `TKP` in one test part of three sections
- **THEN** that test is returned with the four outcomes, the labels the test gives them, their base types and maxima, and the identifiers and titles of the part and the three sections, and with no item

### Requirement: Whether a test declares context variables
What a test says of its context variables ("Tests named without their content") SHALL be one yes or no: whether it, or an item of it, declares one that the staff interface has a field for, which are a single string, integer, float, boolean, or identifier, and several identifiers. `QTI_CONTEXT`, which the kernel sets, SHALL NOT count. A request for one test SHALL be able to name a version, and SHALL then be told of that version, its outcomes, and its sections.

#### Scenario: Invigilator and the context variables of two tests
- **WHEN** a staff member holding only the invigilator role lists two tests, one of which has an item that declares the context variable `COHORT`, a single string
- **THEN** that test says that it declares context variables and the other that it does not, and no variable's name, no type, and no item is returned

#### Scenario: Context variables of a later version
- **WHEN** a test declares none in version 1 and `COHORT` in version 2, and an invigilator reads it as of version 1, and then without naming a version
- **THEN** the first answer says that it declares none and the second that it does, and a request that names version 3 is refused with 404

#### Scenario: Context variable without a field
- **WHEN** a test declares `SPAN`, a duration, and `QTI_CONTEXT`, and no other
- **THEN** it says that it declares none

### Requirement: Context variables of the test an examination offers
An examination read alone SHALL say whether the version of the test it offers declares context variables, as "Whether a test declares context variables" counts them, to whoever may read the examination. Where the kernel has not described that version within 1 second, the answer SHALL leave this out and hold the rest.

#### Scenario: Examinations of two tests
- **WHEN** an invigilator reads an examination whose test has an item that declares `COHORT`, a single string, and one whose test declares no context variable
- **THEN** the first says that its test declares context variables, and the second that it does not

#### Scenario: Examination read while the kernel does not answer
- **WHEN** an invigilator reads an examination while the kernel accepts requests and answers none, and has not described its test since the platform started
- **THEN** the examination is returned 1 second later, and does not say whether its test declares context variables

### Requirement: Administration of staff and platform credentials
Only a staff session whose staff member holds the administrator role SHALL create, import, list, retrieve, change, deactivate, activate, or reset a staff member, remove the name of one, or issue, list, retrieve, or revoke a platform credential. A platform credential SHALL do none of these, whatever its scopes.

#### Scenario: Platform credential creating a staff member
- **WHEN** a platform credential carrying every scope creates a staff member, and imports a file of them
- **THEN** the assessment platform refuses each with 403 and the code `administrator_required`

#### Scenario: Invigilator lists staff members
- **WHEN** a staff member holding only the invigilator role lists the staff members of the organisation
- **THEN** the assessment platform refuses with 403 and the code `administrator_required`

### Requirement: Removing the name of a staff member who left
An administrator SHALL be able to remove the display name and the email address of a deactivated staff member for good. Every audit record, mark, and intervention that named them SHALL still name them, by the same identifier, and nothing else that the assessment platform stores of them SHALL hold the name or the address, but for the name in a signature (`specs/platform/invigilation` "Signatures of the report"). Another staff member SHALL then be able to have the address.

#### Scenario: Name of a marker who left
- **WHEN** a staff member suspends an attempt, marks a response, and signs the report, and an administrator deactivates them and removes their name
- **THEN** the audit trail, the mark, and the suspension name the identifier they named before, and of every row of the database only that of the signature holds the name, and none holds the address

#### Scenario: Address given to someone else
- **WHEN** an administrator creates a staff member with the email address that was removed
- **THEN** the new staff member has another identifier, and the audit trail of the earlier one stays theirs alone

### Requirement: Name of an active staff member
The assessment platform SHALL refuse to remove the name of an active staff member with 409 and the code `staff_member_active`, and SHALL leave them as they were. Of a removal and an activation of one staff member at once, one SHALL be carried out whole and the other refused.

#### Scenario: Name of an invigilator at work
- **WHEN** an administrator removes the name of an active invigilator
- **THEN** the assessment platform refuses with 409 and the code `staff_member_active`, and the invigilator is returned with their name and address

#### Scenario: Removed and activated at once
- **WHEN** one administrator removes the name of a deactivated staff member while another activates them
- **THEN** either they are active with their name and address and the removal is refused, or they are deactivated without them and the activation is refused

### Requirement: Former staff member
A staff member whose name is removed SHALL be returned with neither a display name nor an email address, and SHALL stay deactivated: a change, a reset, and an activation of them SHALL be refused with 409 and the code `former_staff_member`. A second removal SHALL change nothing and leave no audit record.

#### Scenario: Former staff member activated
- **WHEN** an administrator changes, resets, and activates a staff member whose name is removed, each in its own request
- **THEN** each is refused with 409 and the code `former_staff_member`

#### Scenario: Name removed twice
- **WHEN** an administrator removes the name of a deactivated staff member twice
- **THEN** both answers give the staff member without a name, and the audit trail holds one removal

### Requirement: Import of staff members
An administrator SHALL be able to import staff members from UTF-8 comma-separated values with the columns `name`, `email_address`, `roles`, `examination`, and `room`: names of roles separated by `;`, and an assignment, or nothing in the last two. An address that no staff member has, compared without regard to case, SHALL create one, and every row SHALL add its assignment to those its staff member holds, so that several rows with one address are one staff member.

#### Scenario: Invigilator of two rooms
- **WHEN** an administrator imports `Sari Dewi,sari@example.org,invigilator,Final 2027,Lab 2`, `Sari Dewi,Sari@Example.org,invigilator,Final 2027,Lab 3`, and `Budi Santoso,budi@example.org,marker;author,,`
- **THEN** one invigilator "Sari Dewi" is created with an assignment to each room, and "Budi Santoso", a marker and an author, with none

#### Scenario: File imported again with another room
- **WHEN** the same file is imported again with one more row, which assigns Sari to "Lab 4"
- **THEN** Sari holds three assignments under the identifier she had, nobody is created, and the audit trail gains one record, `staff.update` naming Sari

#### Scenario: File sent twice at once
- **WHEN** two requests import the same file of 100 new staff members at the same time
- **THEN** both succeed, and the organisation has 100 staff members more

### Requirement: Import of staff members, whole or not at all
An import of staff members SHALL keep to "Import is atomic and bounded" of `specs/platform/candidates`, and SHALL refuse, naming the row and the column, a row that would leave its staff member with more than 1,000 assignments, one that names a room and no examination, and a cell that starts as a formula, since the file of the links holds it again.

#### Scenario: Unknown role in one row
- **WHEN** an administrator imports 200 rows of which row 57 has the role `proctor`
- **THEN** the assessment platform refuses with 422, naming row 57 and `roles`, and nobody is created or assigned

#### Scenario: Name that is a formula
- **WHEN** an administrator imports a row with the name `=HYPERLINK("https://elsewhere.example")`
- **THEN** the assessment platform refuses with 422, naming the row and `name`

### Requirement: Rows that differ from the staff member
An import SHALL change no name, no role, and no deactivation, since an address given to someone else would else hand them a colleague's access: it SHALL refuse a row whose name or roles are not those of the staff member with its address, or of an earlier row with it, naming the column, and one whose address a deactivated staff member has, or one of another organisation, naming `email_address`. Of the latter, the log SHALL say who sent them and in how many rows, and name none.

#### Scenario: Another name and another role
- **WHEN** an administrator imports a row that names the invigilator `sari@example.org` "Sari Lestari" in place of "Sari Dewi", and one that gives the marker `budi@example.org` the role `administrator`
- **THEN** the assessment platform refuses with 422, naming the first row and `name`, and the second and `roles`, and both staff members are as they were

#### Scenario: Deactivated staff member in a file
- **WHEN** an administrator imports a row for a deactivated staff member, and one for a former staff member's address
- **THEN** the first is refused, naming `email_address`, and without it the second creates a staff member with another identifier

#### Scenario: Address of another organisation in a file
- **WHEN** an administrator imports two rows, the second with the address of a staff member of another organisation
- **THEN** the assessment platform refuses with 422, naming row 2 and `email_address`, and creates nobody, and its log holds the identifier of the administrator and that the file had 1 such row, without the address

### Requirement: Examination named in a file
A row of an import SHALL name an examination of the organisation that is not closed, by its title, or by its identifier where several of them have the title. A row that names none, or a title that several have, SHALL be refused, naming `examination`.

#### Scenario: Two examinations of one title
- **WHEN** an administrator imports a row that names the title of two examinations, neither of them closed, and then one that names the identifier of the second
- **THEN** the first import is refused, naming `examination`, and the second assigns the staff member to the second examination

#### Scenario: Closed examination in a file
- **WHEN** an administrator imports a row for an examination that is closed, one for an examination of another organisation by its identifier, and one for a title no examination has
- **THEN** the assessment platform refuses with 422, naming each of the rows and `examination`, and says of all three the same

### Requirement: Invitation links of an import
An import SHALL answer, as comma-separated values, with each row whose staff member it gave an invitation link, the link in a sixth column `invitation_link`, disclosed in that response only, and when it expires in a seventh, `expires_at`. It SHALL give one to each staff member it creates and, when the request asks for new links, to each of the file who has not enrolled, in place of any link of theirs; any other link SHALL stay usable.

#### Scenario: Links handed out before a second import
- **WHEN** a file is imported again, with another room for a staff member whose invitation link awaits use
- **THEN** the answer holds the first line alone, and the link handed out still sets a password

#### Scenario: Answer that was lost
- **WHEN** the answer to an import of 3 staff members is lost, one of them being enrolled already, and the administrator imports the file again and asks for new links
- **THEN** the answer holds the 2 who have not enrolled, each with a link that sets a password, the links of the first answer are refused, and nobody is created

### Requirement: A staff member's own operations
A staff session SHALL, whatever its roles, retrieve its own staff member with its roles and scopes, set its own locale to `en` or `id`, change its own password, confirm who its staff member is, and list and end their staff sessions, as `specs/platform/staff` states, and sign out. A platform credential SHALL perform none of these.

#### Scenario: Marker reads their own roles
- **WHEN** a staff member holding only the marker role retrieves their own staff member
- **THEN** the response holds the marker role, the scope `marks:write`, and their locale

#### Scenario: Marker sets a locale
- **WHEN** a staff member holding only the marker role sets their locale to `id`
- **THEN** their staff member is returned with the locale `id`

### Requirement: Platform credentials
An administrator SHALL be able to issue a platform credential with a name of 1 to 200 characters, a set of scopes, and an optional expiry. Its secret SHALL be disclosed in the response that issues it and in no other, and a request carrying it SHALL act within its organisation with its scopes.

#### Scenario: Platform credential for a proctoring service
- **WHEN** an administrator issues a platform credential named "Proctoring" with `examinations:read`, `admission:write`, `invigilation:read`, and `invigilation:write`
- **THEN** a request carrying its secret admits a waiting entry, and one that lists candidate records is refused, naming `candidates:read`

#### Scenario: Secret after issue
- **WHEN** an administrator retrieves a platform credential issued earlier
- **THEN** the response holds its name, scopes, and expiry, and no secret

### Requirement: Revoked and expired platform credentials
The assessment platform SHALL refuse as unauthenticated a request carrying a platform credential that an administrator has revoked or whose expiry has passed.

#### Scenario: Revoked platform credential
- **WHEN** an administrator revokes a platform credential and a client then lists examinations with it
- **THEN** the assessment platform refuses with 401

#### Scenario: Expired platform credential
- **WHEN** a client makes a request with a platform credential 1 second after its expiry
- **THEN** the assessment platform refuses with 401

### Requirement: Platform credential lifetime bound
The assessment platform SHALL refuse to issue a platform credential whose expiry is in the past, naming `expires_at`.

#### Scenario: Expiry in the past
- **WHEN** an administrator issues a platform credential on 2027-01-11 with the expiry 2027-01-10T00:00:00Z
- **THEN** the assessment platform refuses with 422 and names `expires_at`

### Requirement: Cohort scores stated with the content
A request that states cohort scores (`specs/platform/examinations` "Cohort scoring settings"), which name items of the test, SHALL need `content:read` besides `examinations:write`.

#### Scenario: Cohort scores stated by an invigilator
- **WHEN** a staff member holding only the invigilator role states a cohort score for an examination
- **THEN** the assessment platform refuses with 403 and names `content:read`

### Requirement: Write scope of coordination
The scope `coordination:write` SHALL authorise releasing an examination's start code.

#### Scenario: Start code released by an invigilator
- **WHEN** a staff member holding only the invigilator role releases the start code of an examination
- **THEN** the assessment platform refuses with 403 and names `coordination:write`

### Requirement: Assignments of a staff member
A staff member SHALL hold assignments, each to an examination or to one room of an examination, which only an administrator gives and removes, as a change of the staff member or in an import ("Import of staff members"). An assignment SHALL cover the entries of its examination or of its room, and a staff member SHALL be returned with their assignments.

#### Scenario: Invigilator assigned to a room
- **WHEN** an administrator assigns the invigilator "Sari" to the room "Lab 2" of an examination, and retrieves her
- **THEN** she is returned with that assignment, which covers the entries of "Lab 2" in that examination and no other

#### Scenario: Coordinator assigning an invigilator
- **WHEN** a staff member holding the coordinator role assigns an invigilator to a room
- **THEN** the assessment platform refuses with 403 and the code `administrator_required`, and the invigilator holds no new assignment

### Requirement: Operations within the assignments
In an examination one of whose entries states a room (`specs/platform/examinations` "Room of an entry"), a staff session whose staff member is an invigilator or a coordinator, and no administrator, SHALL act on an entry, its attempt, and its candidate record, and read them, only where one of their assignments covers the entry, refusing another such request with 403 and the code `not_assigned` and changing nothing; an operation on every entry at once SHALL act on those covered alone.

#### Scenario: Entry of another room
- **WHEN** the invigilator assigned to "Lab 2" admits, refuses, terminates, and moves an entry of "Lab 3", and reads its access code, photo, and PNP document, each in its own request
- **THEN** each is refused with 403 and the code `not_assigned`, and the entry is as it was

#### Scenario: Every waiting entry admitted from one room
- **WHEN** 20 entries of "Lab 2" and 20 of "Lab 3" wait, and the invigilator assigned to "Lab 2" admits every waiting entry of the examination, naming no room
- **THEN** the 20 entries of "Lab 2" are `admitted`, and the 20 of "Lab 3" still wait

#### Scenario: Attempts of another room suspended
- **WHEN** the invigilator assigned to "Lab 2" suspends the attempts of the room "Lab 3", and then those of the examination, naming no room, while attempts are in progress in both rooms
- **THEN** the first suspends none, the second suspends those of "Lab 2" alone, and the attempts of "Lab 3" stay in progress

### Requirement: Operations on an examination within the assignments
In an examination that "Operations within the assignments" bounds, a staff session that it binds SHALL release or read its start code, read its quit password of Safe Exam Browser, and sign its report only with an assignment that covers one of its entries, and SHALL refuse it otherwise with 403 and the code `not_assigned`.

#### Scenario: Start code of another examination
- **WHEN** a coordinator assigned to the room "Lab 2" of one examination releases the start code of another examination with rooms
- **THEN** the assessment platform refuses with 403 and the code `not_assigned`, and no period of the code starts

### Requirement: Operations on the whole of an examination
In an examination that "Operations within the assignments" bounds, a staff session that it binds SHALL change, publish, close, or delete the examination only with an assignment to it that names no room, and SHALL be refused otherwise with 403 and the code `not_assigned`, before the kernel is asked for anything.

#### Scenario: Examination closed from one room
- **WHEN** the invigilator assigned to "Lab 2" changes the title of an examination with entries in "Lab 2" and "Lab 3", publishes it as a draft, closes it, and deletes it as a draft, each in its own request
- **THEN** each is refused with 403 and the code `not_assigned`, the examination is as it was, and the kernel received no request

#### Scenario: Examination of every room deleted
- **WHEN** an invigilator assigned to an examination without a room, a draft with entries in "Lab 2" and "Lab 3", changes its title and then deletes it
- **THEN** both are accepted

### Requirement: Last room of an examination
In an examination that "Operations within the assignments" bounds, a staff session that it binds SHALL, without an assignment to the examination that names no room, neither remove the room of the only entry that states one nor delete that entry, being refused with 403 and the code `not_assigned`, so that no one frees themselves of their assignments.

#### Scenario: Last room removed
- **WHEN** a draft has one entry in "Lab 2" and one that states no room, and the invigilator assigned to "Lab 2" removes the room of the first, and then deletes it
- **THEN** both are refused with 403 and the code `not_assigned`, and the second entry stays outside their list

#### Scenario: Room removed while another entry states one
- **WHEN** the invigilator assigned to "Lab 2" removes the room of one of the 20 entries of "Lab 2"
- **THEN** that entry states no room, and the invigilator no longer lists it

### Requirement: Staff bound by no assignment
An administrator, a staff member who is neither an invigilator nor a coordinator, and every staff member in an examination none of whose entries states a room, SHALL be bound by no assignment. Results SHALL be read and released of the whole examination, whatever the assignments.

#### Scenario: Administrator with no assignment
- **WHEN** an administrator with no assignment admits a waiting entry of "Lab 3", reads its photo during the window, and downloads the access codes of an examination with 20 entries in "Lab 2" and 20 in "Lab 3"
- **THEN** each is accepted, the file has 40 rows, and the audit trail holds an `entry.view_photo` record naming the administrator and the entry

#### Scenario: Results of every room
- **WHEN** a staff member holding only the results role, with no assignment, and one holding the invigilator and results roles, assigned to "Lab 2", each list the entries and the results of an examination with 20 entries in "Lab 2" and 20 in "Lab 3", all of which were taken
- **THEN** both read the results of 40 entries, the first lists the 40 entries, and the second the 20 of "Lab 2"

#### Scenario: Examination without rooms
- **WHEN** an invigilator with no assignment creates and publishes an examination of 30 entries that state no room, downloads its access codes, and admits its waiting entries
- **THEN** each request is accepted, the file has 30 rows, and the entries are `admitted`

### Requirement: Lists within the assignments
For a staff session whose staff member is an invigilator or a coordinator, and no administrator, a list of the entries of an examination that "Operations within the assignments" bounds, its access codes, and the attendance list of its report SHALL hold only the entries their assignments cover, and a list of candidate records SHALL leave out each record whose every entry is in such an examination and is not covered.

#### Scenario: Entries of one room
- **WHEN** the invigilator assigned to "Lab 2" lists the entries of an examination with 20 entries in "Lab 2" and 20 in "Lab 3", and downloads its access codes
- **THEN** the list holds the 20 entries of "Lab 2", and the file has their 20 rows

#### Scenario: Candidate records of another room
- **WHEN** the invigilator assigned to "Lab 2" lists the candidate records, among them one whose only entry is in "Lab 3" of that examination, and one with no entry
- **THEN** the list holds the second and not the first

### Requirement: Entering candidates within the assignments
A staff session whose staff member is an invigilator or a coordinator, and no administrator, SHALL enter in an examination no candidate record that "Lists within the assignments" leaves out of their list, but one it holds an entry of already, and SHALL be refused otherwise with 403 and the code `not_assigned`, so that nobody comes to read another room's candidate through an examination of their own.

#### Scenario: Candidate of another room entered in one's own draft
- **WHEN** the invigilator assigned to "Lab 2" creates an examination without rooms, and enters in it the candidate record of an entry of "Lab 3" by its identifier
- **THEN** the request is refused with 403 and the code `not_assigned`, the draft has no entry, and the record stays unread

### Requirement: Entering a group within the assignments
A group with a member that "Entering candidates within the assignments" refuses SHALL be refused whole, entering nobody: the refusal SHALL name `group` and say that it holds candidate records the staff member may not enter, and SHALL name none of them.

#### Scenario: Group with a candidate of another room
- **WHEN** the invigilator assigned to "Lab 2" enters in an examination of their own a group of one candidate of "Lab 2" and one of "Lab 3"
- **THEN** the request is refused with 403 and the code `not_assigned`, naming `group` and neither candidate record, and the examination has no entry

### Requirement: Reading the tests
Listing and reading the tests of the item bank, with their outlines, SHALL require `examinations:write` or `content:read`, either of which this spec names for it, and a refusal SHALL name `examinations:write`.

#### Scenario: Test read by its author
- **WHEN** a staff member holding only the author role assembles a test and reads the path its creation names in `Location`
- **THEN** the test is returned with its title, its version, and its outline, as the list of tests shows it to an invigilator
