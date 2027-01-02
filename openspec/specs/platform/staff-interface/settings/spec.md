# platform/staff-interface/settings Specification

## Purpose

Defines the screens of an organisation's staff members, of its audit trail and its retentions, and of a staff member's own account.

## Requirements

### Requirement: Former staff members are told apart
Where the staff interface names a staff member whose name is removed, it SHALL call them a former staff member with the last 4 characters of their identifier, alike on every screen, and their own screen SHALL offer no change of them.

#### Scenario: Former staff member in the audit trail
- **WHEN** an administrator removes the name of a staff member and opens the audit trail of what they did
- **THEN** each record names the former staff member as the list of staff members does, and leads to a screen that offers what they did and nothing to change

### Requirement: Staff members named to others
Wherever the staff interface says who did something, it SHALL name each staff member to an administrator, to whom alone the assessment platform lists them (`specs/platform/staff` "Listing staff members"). To anyone else it SHALL name themselves, and everybody else as a colleague. A signature of a report SHALL show its name to whoever reads the report.

#### Scenario: Result read by someone with the results role alone
- **WHEN** a staff member holding only the results role opens how a result came about, which they released themselves, and whose mark an administrator corrected
- **THEN** it names them beside the release, and "A colleague" beside the correction, and asks the assessment platform for no list of staff members

### Requirement: Staff member found by name or address
The list of staff members SHALL offer a search by the start of a display name or an email address, and SHALL say when it finds nobody.

#### Scenario: Staff member of a large organisation
- **WHEN** an administrator of an organisation with 300 staff members enters "sit" in the search of their list
- **THEN** the list shows Siti Aminah and whoever else has a name or an address that starts so, and nobody else

### Requirement: File of invitation links
After an import of staff, the staff interface SHALL save the file of their invitation links to the staff member's computer, SHALL say how many staff members it holds, that each link works once and until when, and that the file is not given again, and SHALL offer to save it once more until they leave that screen. It SHALL say how many of the list were given a link before and have not enrolled, and SHALL give them alone new ones at one press. An import that gives no link SHALL save no file.

#### Scenario: Staff members imported
- **WHEN** an administrator imports a file of 3 staff members, saves the links once more, and leaves the screen and returns
- **THEN** the file is saved twice, the interface says that it holds the links of 3 staff members, and the screen returned to offers none

#### Scenario: Links given before
- **WHEN** an administrator imports a file of 3 staff members, of whom 2 were given a link before and have not enrolled, and then has new links given
- **THEN** the interface saves the link of the third and says that 2 were given one before, and then saves a file of 3 links, that of the third unchanged

### Requirement: Secrets are shown once
The staff interface SHALL show an invitation link, a reset link, and a platform credential's secret when it is issued, with a control that copies it and the statement that it will not be shown again, and SHALL keep none of them after the staff member leaves that screen.

#### Scenario: Platform credential issued
- **WHEN** an administrator issues a platform credential, copies its secret, and returns to the list of platform credentials
- **THEN** the list shows its name and scopes, and no screen shows the secret

### Requirement: Own staff sessions shown
The staff interface SHALL show a staff member, beside their password, each of their staff sessions with the browser and system, its start, and its last request, saying which is this one, and SHALL offer to end each other one and all others at once.

#### Scenario: Others ended at once
- **WHEN** a staff member with three staff sessions ends all others
- **THEN** the page lists the one in use alone, and says that two were ended

### Requirement: The audit trail is shown first
The screen of the audit trail SHALL open on the records of the day, and SHALL show them before anything else is chosen. It SHALL limit them to an actor, to an action, and to a first and a last day, at once as each is chosen.

#### Scenario: Audit trail of the day
- **WHEN** an administrator opens the audit trail in a window of 1280 by 720 CSS pixels, and on a phone
- **THEN** the first records of the day are in view without scrolling

### Requirement: The trail says what a change changed
Where an audit record names the fields it changed (`specs/platform/audit` "Changes named by their fields"), the screen of the audit trail SHALL name each as the settings of an examination name it, with the room or the part it is of, and SHALL say its value after and before the change where the record holds them, but no identifier. It SHALL fold all but the first 5.

#### Scenario: End moved by a colleague
- **WHEN** an administrator reads the record of a colleague who moved the end of an examination from 10:00 to 10:30 and changed its title
- **THEN** it says that everyone stops at 10:30, instead of 10:00, and names the title

#### Scenario: More time given by a colleague
- **WHEN** an administrator opens the record in which a colleague gave a candidate an hour more in a test assembled with one time limit for the whole
- **THEN** it says "Additional time in the whole test: 1 hour, instead of none"

#### Scenario: Room removed by a colleague
- **WHEN** an administrator reads the record of a colleague who removed the first of three rooms, which had hours of its own, and added one without
- **THEN** it says that room 1 was removed, with the hours it had, and that room 3 is new, and nothing of the hours of the two that stayed

#### Scenario: Administrator for an hour
- **WHEN** an administrator reads the record of a colleague who gave an invigilator the role of an administrator too
- **THEN** it says that what they do is Administrator and Invigilator, instead of Invigilator

#### Scenario: Hours of forty rooms changed at once
- **WHEN** an administrator reads the record of a change that gave each of 40 rooms another hour of closing
- **THEN** the first 5 rooms stand with their hours, and one press shows the 35 others

### Requirement: Who changed one thing is found from that thing
The screens of an examination, a candidate record, and a staff member SHALL lead a staff member with `audit:read` to the audit records of that resource alone, and no other staff member. The screen of these records SHALL name the resource, and SHALL lead to the whole audit trail. That of a candidate record SHALL say that what was done to a result stands with the result, and lead to the page that lists the candidate's.

#### Scenario: Examination changed by a colleague
- **WHEN** an administrator opens an examination whose title a colleague changed, and chooses "Who changed this"
- **THEN** the audit trail is headed by the examination's title and shows its records alone, the colleague's change among them, and one press shows every record of the organisation

#### Scenario: Who touched the result of a candidate
- **WHEN** an administrator chooses "Who changed this" on a candidate, whose mark a colleague corrected
- **THEN** the page says that what was done to their results stands with each, under "How this result came about", and leads to the page that lists them

### Requirement: Deletions by a retention are foreseen
Where closed examinations have a retention, the page of a closed examination SHALL say the day it is deleted, and the settings SHALL name the first to be deleted, with the day, and how many more follow within a day. Beside the retention, given or not, the settings SHALL say that the results and the candidates left in no other examination and no group go for good, that results still needed are downloaded before, and that whoever checks a score report of such an examination no longer finds it.

#### Scenario: Retention about to be given
- **WHEN** an administrator opens the settings of closed examinations in an organisation that keeps them
- **THEN** the screen says what a deletion takes with it for good, to download the results before, and that its score reports can no longer be checked, above the button that gives a retention

#### Scenario: Retention shortened
- **WHEN** an administrator shortens the retention to 365 days on 1 March 2027, with 3 examinations closed more than 365 days before, "Planets 2024" the first of them
- **THEN** the screen says that "Planets 2024" is deleted on 8 March 2027, and 2 more within a day, and one press keeps them all

#### Scenario: Page of a closed examination
- **WHEN** a staff member with the role "Results" opens an examination that closed on 1 March 2027, in an organisation whose retention is 90 days
- **THEN** its page says that it is deleted on 30 May 2027
