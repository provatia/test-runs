# platform/assignments Specification

## Purpose

Defines the assignments that bind an invigilator or a coordinator to an examination, or to one room of it, and what they read, change, and enter within them.

## Requirements

### Requirement: Assignments of a staff member
A staff member SHALL hold up to 1,000 assignments, each to an examination or to one room of an examination, which only an administrator gives and removes, as a change of the staff member or in an import (`specs/platform/staff` "Import of staff members"), but for the one that creating an examination gives ("Assignment of who creates an examination"). An assignment SHALL cover the entries of its examination or of its room, and a staff member SHALL be returned with their assignments.

#### Scenario: Invigilator assigned to a room
- **WHEN** an administrator assigns the invigilator "Sari" to the room "Lab 2" of an examination, and retrieves her
- **THEN** she is returned with that assignment, which covers the entries of "Lab 2" in that examination and no other

#### Scenario: Coordinator assigning an invigilator
- **WHEN** a staff member holding the coordinator role assigns an invigilator to a room
- **THEN** the assessment platform refuses with 403 and the code `administrator_required`, and the invigilator holds no new assignment

### Requirement: Assignment of who creates an examination
An invigilator or a coordinator, and no administrator, SHALL be assigned to the whole of each examination they create, in the change that creates it, so that they give it its first room and publish it without asking anyone. The assignment SHALL be recorded, and removed by an administrator, as any other, and a repeat of the creation SHALL not give it again. To a staff member who holds 1,000 assignments the creation SHALL give none.

#### Scenario: Examination with rooms built by who created it
- **WHEN** an invigilator with no assignment creates an examination, enters a candidate in the room "Lab 9", imports a list that names it, moves an entry there, gives an entry it, and then changes the title of the examination
- **THEN** each is accepted, the invigilator is returned with an assignment to the whole examination, and the audit trail holds `examination.create` naming the examination and `staff.update` naming the invigilator

#### Scenario: Assignment of a creator taken back
- **WHEN** an administrator removes that assignment, and the invigilator repeats the creation with its idempotency key, and then changes the title of the examination, one of whose entries is in "Lab 9"
- **THEN** the repeat is answered with the examination and gives no assignment, and the change is refused with 403 and the code `not_assigned`

#### Scenario: Examination created by who is bound by no assignment
- **WHEN** an administrator who is an invigilator too creates an examination, and a platform credential another
- **THEN** no staff member is assigned to either

#### Scenario: Examination created by who holds the most assignments
- **WHEN** a coordinator who holds 999 assignments creates two examinations
- **THEN** both are created, and the coordinator is assigned to the first alone

### Requirement: Operations within the assignments
In an examination one of whose entries states a room (`specs/platform/entries` "Room of an entry"), a staff session whose staff member is an invigilator or a coordinator, and no administrator, SHALL act on an entry, its attempt, and its candidate record, and read them, only where one of their assignments covers the entry, refusing another such request with 403 and the code `not_assigned` and changing nothing; an operation on every entry at once SHALL act on those covered alone.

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
In an examination that "Operations within the assignments" bounds, a staff session that it binds SHALL release or read its start code and read its quit password of Safe Exam Browser only with an assignment that covers one of its entries, and read and sign the report of a room only with one that covers that room, and SHALL be refused otherwise with 403 and the code `not_assigned`.

#### Scenario: Start code of another examination
- **WHEN** a coordinator assigned to the room "Lab 2" of one examination releases the start code of another examination with rooms
- **THEN** the assessment platform refuses with 403 and the code `not_assigned`, and no period of the code starts

#### Scenario: Release repeated once the assignment is removed
- **WHEN** a coordinator releases the start code of their examination, an administrator removes their assignment to it, and the coordinator repeats the release with its idempotency key
- **THEN** the repeat is refused with 403 and the code `not_assigned`

#### Scenario: Report of another room
- **WHEN** the invigilator assigned to "Lab 2" reads the report of "Lab 3", and that of the examination
- **THEN** both are refused with 403 and the code `not_assigned`

### Requirement: Operations on the whole of an examination
In an examination that "Operations within the assignments" bounds, a staff session that it binds SHALL change, publish, close, or delete the examination, give the entries of a room, or those without one, other rooms at once, and read or sign the report of the whole only with an assignment to it that names no room, and SHALL be refused otherwise with 403 and the code `not_assigned`, before the kernel is asked for anything.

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

### Requirement: Room given within the assignments
A staff session whose staff member is an invigilator or a coordinator, and no administrator, SHALL give an entry without a room, such as a new one, only a room they are assigned to, the first of an examination included, and SHALL change the room of another entry only where one of their assignments covers it, refusing another request with 403 and the code `not_assigned`, so that no one reads an entry's photo and access code, or shuts themselves out of an examination, by a room they give.

#### Scenario: Entry taken into another room
- **WHEN** the invigilator assigned to "Lab 2" gives an entry of "Lab 3" the room "Lab 2"
- **THEN** the assessment platform refuses with 403 and the code `not_assigned`, and the entry stays in "Lab 3"

#### Scenario: Candidate sent to another room
- **WHEN** the invigilator assigned to "Lab 2" gives an entry of "Lab 2" the room "Lab 3"
- **THEN** the entry is in "Lab 3"

#### Scenario: First room of an examination
- **WHEN** an invigilator enters a candidate in the room "Lab 9" of an examination that an administrator created, which has no room and to which nobody is assigned, imports a list that names it, moves an entry there, gives an entry it, and gives 5 entries it at once, each in its own request
- **THEN** each is refused with 403 and the code `not_assigned`, and they still change the examination

#### Scenario: First room given by who is assigned to the examination
- **WHEN** an administrator assigns that invigilator to the examination, naming no room, and they give an entry the room "Lab 9" and then change the examination
- **THEN** both are accepted

### Requirement: Lists within the assignments
For a staff session whose staff member is an invigilator or a coordinator, and no administrator, a list of the entries of an examination that "Operations within the assignments" bounds and its access codes SHALL hold only the entries their assignments cover, and a list of candidate records SHALL leave out each record whose every entry is in such an examination and is not covered.

#### Scenario: Entries of one room
- **WHEN** the invigilator assigned to "Lab 2" lists the entries of an examination with 20 entries in "Lab 2" and 20 in "Lab 3", and downloads its access codes
- **THEN** the list holds the 20 entries of "Lab 2", and the file has their 20 rows

#### Scenario: Candidate records of another room
- **WHEN** the invigilator assigned to "Lab 2" lists the candidate records, among them one whose only entry is in "Lab 3" of that examination, and one with no entry
- **THEN** the list holds the second and not the first

#### Scenario: First rooms given at once
- **WHEN** a candidate record has an entry in each of two examinations none of whose entries states a room, and both entries are given the room "Lab 3" at the same moment
- **THEN** the list of the invigilator assigned to "Lab 2" of another examination, which held the record before, leaves it out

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

### Requirement: Staff bound by no assignment
An administrator, a staff member who is neither an invigilator nor a coordinator, and, but for the first room ("Room given within the assignments"), every staff member in an examination none of whose entries states a room, SHALL be bound by no assignment. Results SHALL be read and released of the whole examination, whatever the assignments.

#### Scenario: Administrator with no assignment
- **WHEN** an administrator with no assignment admits a waiting entry of "Lab 3", reads its photo during the window, and downloads the access codes of an examination with 20 entries in "Lab 2" and 20 in "Lab 3"
- **THEN** each is accepted, the file has 40 rows, and the audit trail holds an `entry.view_photo` record naming the administrator and the entry

#### Scenario: Results of every room
- **WHEN** a staff member holding only the results role, with no assignment, and one holding the invigilator and results roles, assigned to "Lab 2", each list the entries and the results of an examination with 20 entries in "Lab 2" and 20 in "Lab 3", all of which were taken
- **THEN** both read the results of 40 entries, the first lists the 40 entries, and the second the 20 of "Lab 2"

#### Scenario: Examination without rooms
- **WHEN** an invigilator with no assignment publishes an examination that an administrator created, of 30 entries that state no room, downloads its access codes, and admits its waiting entries
- **THEN** each request is accepted, the file has 30 rows, and the entries are `admitted`
