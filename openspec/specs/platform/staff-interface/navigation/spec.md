# platform/staff-interface/navigation Specification

## Purpose

Defines which screens of the staff interface a staff member has and how they come to them: signing in, the areas that their roles give, and what a page may ask for and run.

## Requirements

### Requirement: Screens follow the roles
The staff interface SHALL have four areas, examinations, the item bank, candidates, and settings, and SHALL show a staff member those whose scopes their roles give, and no navigation to any other. Everything of an examination, its candidates, its access codes, its invigilation, its marking, its results, and its settings, SHALL be reached from the examination. A staff member SHALL begin with the first area their roles give, and one who has a single area SHALL be shown no navigation.

#### Scenario: Marker signed in
- **WHEN** a staff member holding only the marker role signs in
- **THEN** the interface shows the examinations that have responses to mark or marks of theirs to change, and no link to candidates, results, the item bank, or settings

#### Scenario: Only the results
- **WHEN** a staff member holding only the results role signs in, and opens a closed examination with 2 final results, one of a marked essay
- **THEN** they begin with the examinations and are shown no navigation, the examination leads to its results, which they read with the marks and release, and no screen offers them a correction, a rescoring, an outcome to give, a computation, or a change of the examination

#### Scenario: Examination of someone assigned to one room
- **WHEN** an invigilator assigned to "Lab 2" alone opens a draft with entries in "Lab 2" and "Lab 3", and later the same examination published
- **THEN** its page leads to its candidates, and once published to its access codes and invigilation, and offers neither its settings, its publication, its close, nor its deletion

#### Scenario: Examination of one's own with its first room
- **WHEN** a coordinator creates an examination, and enters its first candidate in the room "Lab 2" without signing in again
- **THEN** its page offers its rooms, its settings, its publication, and its deletion as before

### Requirement: Address that a role does not give
The address of a screen that a staff member's roles do not give SHALL answer that no page of theirs has it, with a way to where they begin. No screen SHALL ask the assessment platform for what their roles refuse, nor lead to a screen they do not have.

#### Scenario: Every address as every role
- **WHEN** an author, an invigilator, a coordinator, a marker, and a staff member holding only the results role each open the address of every screen
- **THEN** each address shows its screen or says that no page of theirs has it, the assessment platform refuses none of their requests for a missing scope, and no link of a screen leads to one that is not theirs

### Requirement: Link made to mislead
Whatever a link holds in the place of an identifier SHALL lead no request of a screen to another address of the assessment platform. An address that holds there what is no identifier, such as a path, SHALL answer that no page has it, and nothing SHALL be asked for by it. What a person or a test named, such as a room, MAY hold any character.

#### Scenario: Path in the place of an identifier
- **WHEN** an administrator opens a link to `/item-bank/..%2Fusers%2Fme`, to `/item-bank/..%2F..%2Fv1%2Forganization`, or to `/examinations/..%2Fcandidates`
- **THEN** the interface answers that no page has the address, and asks the assessment platform for nothing but who is signed in

#### Scenario: Path in the query of a link
- **WHEN** an administrator opens a link to `/examinations/new?like=../users/me`
- **THEN** the screen says that what the link names is not there, and nothing is asked for by it

#### Scenario: Room named with a slash
- **WHEN** a coordinator opens the room "Lab 2/3" from the rooms of an examination
- **THEN** the screen of that room is shown

### Requirement: Way back
The browser's back and forward buttons SHALL lead through the screens a staff member opened, one at each press, however often a link to the screen shown was pressed. A link opened in a new tab SHALL leave the screen it stands on as it is.

#### Scenario: Area pressed twice
- **WHEN** an administrator goes from the item bank to the candidates, presses the area of the candidates twice more, and goes back once
- **THEN** the item bank is shown

#### Scenario: Link opened in a new tab
- **WHEN** a list of candidates is refused with 3 faults, and the administrator opens the link back to the candidates in a new tab
- **THEN** the first tab still shows the 3 faults

### Requirement: List as it was left
The back button of the browser, and the link of a screen back to the list it was opened from, SHALL show the list as it was left, with what was sought and its page, and the focus on the entry that was opened, unless the staff member has moved it meanwhile; on the heading, where the entry is gone. Any other way SHALL show the list from its start, and so SHALL these two once the page was loaded again, or somebody else has signed in.

#### Scenario: Candidates one after another
- **WHEN** an administrator seeks "Bu" in the candidates, turns to the second page, opens a candidate, and goes back
- **THEN** the second page of the candidates whose names begin with "Bu" is shown, with the focus on that candidate

#### Scenario: Candidate that is gone
- **WHEN** a colleague deletes that candidate before the administrator goes back
- **THEN** the same page is shown, with the focus on its heading

#### Scenario: Candidate opened by its address
- **WHEN** an administrator opens the address of a candidate in a new tab, and presses the link back to the candidates
- **THEN** the candidates are shown from their start

#### Scenario: Colleague in the same tab
- **WHEN** an administrator seeks "Budi" in the candidates, opens one, and signs out, and a colleague signs in in the same tab and goes back
- **THEN** the candidates are shown from their start, with nothing sought

### Requirement: First page of what is sought
What is sought in a list after something else SHALL be shown from its first page, also where it was sought before.

#### Scenario: Same sought again
- **WHEN** an administrator seeks "Bu" in the candidates, turns to the second page, empties the field, and seeks "Bu" again
- **THEN** the first page of the candidates whose names begin with "Bu" is shown

### Requirement: Uses only the assessment platform's API
The staff interface SHALL make every request to the endpoints of the assessment platform's published API description, and to the kernel only as the player does during a preview and when it shows a response to mark.

#### Scenario: Requests of a whole examination
- **WHEN** staff members hold an examination in the staff interface from the import of a package to the release of results
- **THEN** every request the browser made, other than those of the player in a preview and in a response to mark, is to an endpoint the published description names

### Requirement: Complete for an examination
The staff interface SHALL offer every operation of the API a staff session may perform, so that staff members hold an examination without any other client. It MAY leave out an operation that serves programs alone, as the reading of the event log does, whose events a staff member reads in the audit trail and in the record of an entry.

#### Scenario: From a package to released results
- **WHEN** an author imports a package and assembles a test, an invigilator registers 3 candidates, creates and publishes an examination, discloses the access codes, and admits the candidates, a marker marks their essays, and an administrator releases the results, each in the staff interface
- **THEN** each of the 3 candidates reads a released result

#### Scenario: Operation new in the API
- **WHEN** the published description names an operation of a staff session that no screen offers
- **THEN** a test of the staff interface fails, until a screen offers the operation or the test states why none does

### Requirement: Sign-in that is not accepted
When a sign-in is not accepted, the staff interface SHALL say that the values were not accepted and that sign-ins are refused for 15 minutes after repeated failures, and SHALL say nothing that tells one reason from another.

#### Scenario: Wrong password
- **WHEN** a staff member enters a wrong password
- **THEN** the sign-in screen shows that message, keeps the email address entered, and does not say which value was wrong

### Requirement: Set-up of a sign-in
The page of a sign-in link SHALL ask for a password, and then for the code of an authenticator app, naming one as an example, beside the name of the organisation, the staff member's roles, and the address at which they sign in from then on. The code that completes the enrolment SHALL lead to their first screen without another sign-in.

#### Scenario: First administrator of a tutoring centre
- **WHEN** the first administrator of "Bimbel Cendekia" opens their invitation at `ujian.example`, sets a password, and enters the code their app shows
- **THEN** the page has named "Bimbel Cendekia", `ujian.example`, their role, and an app that they can install, and the interface shows the examinations

### Requirement: Key for the app of the same phone
On a device used by touch, which cannot scan its own screen, the page of a sign-in link SHALL lead first to the authenticator app with the key, then offer to copy the key, and SHALL show the QR code to scan with another device on request. On any other it SHALL show the QR code and the key at once.

#### Scenario: Invitation opened on a phone
- **WHEN** a staff member opens their invitation on a phone and sets a password
- **THEN** the page leads to their authenticator app with the key, offers to copy it, and shows the QR code once they ask to scan it with another device

#### Scenario: Browser that copies nothing
- **WHEN** they press to copy the key in the browser of a messaging app, which refuses
- **THEN** the page says so, and where the key stands to be typed

### Requirement: Enrolment that is confirmed twice
When a sign-in link is refused for a code sent again after one that got no answer, or a failure for an answer, the staff interface SHALL go on as if its answer had come, since the link ended with the enrolment that code confirmed, and SHALL ask for a sign-in where the staff session was lost with the answer.

#### Scenario: Enrolment whose answer is lost
- **WHEN** a staff member enters the code of their authenticator, the enrolment completes, its answer is lost, once with the connection and once behind a proxy that answers 502 in its place, and they send the code again
- **THEN** the interface asks them to sign in, and does not say that their link cannot be used

### Requirement: Ended staff session
When a request is refused because the staff session has ended, the staff interface SHALL ask the staff member to sign in again and SHALL then return them to the screen they were on, with what they had entered. When a staff member signs out, or another signs in, in one tab of a browser, every other tab SHALL do the same at once, and SHALL show its screen as it was when its own staff member returns to it, signed in again in any tab.

#### Scenario: Session ended while marking
- **WHEN** a marker's staff session ends while a taken response is open, and the marker signs in again within its reservation
- **THEN** the interface shows that response again

#### Scenario: Connection lost while signing in again
- **WHEN** a staff member whose staff session ended in the middle of a form signs in again, and the connection is lost before the interface has read who signed in
- **THEN** the interface offers to try again, and then shows the form as it was

#### Scenario: Signed out in another tab
- **WHEN** an author signs out in one tab while a new passage is half written in another
- **THEN** the other tab asks them to sign in again and shows nothing of the passage, and the browser asks before that tab is closed

#### Scenario: Signed in again in another tab
- **WHEN** that author signs in again in the first tab, and returns to the other
- **THEN** the other tab shows the passage as it was

#### Scenario: Colleague signed in, in another tab
- **WHEN** a colleague signs in, in one tab, while another tab shows an author's screen
- **THEN** the other tab shows neither the author's screen nor the colleague's, and asks the author to sign in again

### Requirement: Content of the page is restricted
The pages of the staff interface SHALL be served with a content security policy that allows scripts and styles from the assessment platform's origin and, for the player of a preview and of a response to mark, only what `specs/player/portable-custom-interactions` "Host page policy" names for the organisation's kernel, and that forbids every other site from framing them.

#### Scenario: Staff interface in a frame
- **WHEN** a page of another origin loads the staff interface in a frame
- **THEN** the browser refuses to show it

#### Scenario: Script of another origin
- **WHEN** a page of the staff interface is made to load a script from `https://elsewhere.example`
- **THEN** the browser blocks the request

#### Scenario: Preview of a portable custom interaction
- **WHEN** an author previews an item that holds a portable custom interaction and changes its response
- **THEN** the interaction runs and the kernel records the response
