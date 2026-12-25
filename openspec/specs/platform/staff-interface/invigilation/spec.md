# platform/staff-interface/invigilation Specification

## Purpose

Defines the screen on which an invigilator admits candidates and watches over their attempts.

## Requirements

### Requirement: Invigilation follows the examination
While its page is shown, the invigilation screen of an examination SHALL show a change within 5 seconds of its taking effect, without a reload, and SHALL have a screen reader announce who has come to need the invigilator. A page that is hidden, as in a tab behind another, SHALL ask for nothing, and SHALL read the examination at once when it is shown again.

#### Scenario: Candidate arrives
- **WHEN** an invigilator has the invigilation screen open on a phone and a candidate enters an access code
- **THEN** within 5 seconds the entry stands at the head of the screen as waiting, with the candidate's name and reference and the controls to admit and to refuse, both in view, and is announced

#### Scenario: Examination closed meanwhile
- **WHEN** another staff member closes the examination while an invigilator has its invigilation screen open
- **THEN** within 5 seconds the screen says that the examination is over, without a reload

#### Scenario: Incident of a colleague
- **WHEN** another invigilator of the examination records an incident while its invigilation screen is open
- **THEN** within 5 seconds the screen shows the incident, without a reload

#### Scenario: Invigilation screen in a hidden tab
- **WHEN** an invigilator leaves the tab of the invigilation screen for a minute and returns to it
- **THEN** the page makes no request during the minute, and reads the observation as the tab is shown

### Requirement: Entries on the invigilation screen
The invigilation screen of an examination SHALL say in its heading how many need the invigilator, and SHALL show each of them first, those who wait for admission and those whose attempt is suspended, with the controls for it. It SHALL show every entry's state, an admitted entry with no open attempt as admitted and not started, its attempt's state, and its time remaining, up to 100 entries at a time, found by the start of the name or the reference, by room, and by where they stand.

#### Scenario: Admission of all who wait to start
- **WHEN** three candidates wait for admission and a fourth waits to go on at another computer
- **THEN** the fourth stands apart, to be looked at, and the control that admits everyone stands under the other three and names 3

#### Scenario: Admitted and not started
- **WHEN** an invigilator admits three waiting entries, and the candidate of one of them presses Start
- **THEN** within 5 seconds the screen shows two entries as admitted and not started, and one with its attempt in progress and its time remaining

#### Scenario: Candidate left out as everyone is paused
- **WHEN** an invigilator pauses everyone, and the attempt of one who writes cannot be paused
- **THEN** the screen names that candidate, says why, and leads to their screen

#### Scenario: Candidate paused, found by name
- **WHEN** an invigilator who has paused everyone looks for a candidate by their name
- **THEN** the entry stands as paused, and not with a time left as one who writes has

### Requirement: Common end on the invigilation screen
Where an examination states when everyone stops, the invigilation screen and that of a candidate SHALL say when, and that neither a suspension nor a grant of time moves it, and SHALL lead whoever may change the examination to its settings.

#### Scenario: More time before a common end
- **WHEN** an invigilator opens a candidate at 11:40, in an examination whose `ends_at` is 12:30, to give them 5 minutes
- **THEN** the page says that everyone stops at 12:30, paused or given more time or not, and to a coordinator assigned to the whole examination it offers to change that

### Requirement: The invigilation screen reads what it shows
Each reading of the invigilation screen SHALL ask for the counts it shows, for those who need the invigilator, and for the page of entries shown, and for no other entry.

#### Scenario: Room of many
- **WHEN** an invigilator has the invigilation screen open of an examination of 300 entries, of which 2 wait and the rest write
- **THEN** each reading asks for the counts, for those who wait, and for the first 100 entries, and the screen says that 298 of 300 are writing

### Requirement: Invigilation screen of one room
With a room chosen, the invigilation screen SHALL list only that room's entries, and its controls that admit, suspend, resume, or grant time to everyone SHALL act on the entries of that room alone. The tab SHALL keep the room chosen of an examination, as long as an entry is in it. The screen SHALL give the hours of that room, or of the only one a staff member sees, where it has its own.

#### Scenario: Screen of one room
- **WHEN** the invigilator of "Lab 2" chooses that room while entries of "Lab 2" and "Lab 3" wait
- **THEN** the screen lists only the entries of "Lab 2", and the control that admits everyone names the number of those waiting in "Lab 2"

#### Scenario: Screen of a room with hours of its own
- **WHEN** the invigilator of "Bandung 2", whose hours are 13:00 to 13:30, opens the invigilation screen of an examination from 08:00 to 17:00
- **THEN** the screen says that candidates here may start from 13:00 to 13:30

#### Scenario: Whole room paused
- **WHEN** the invigilator chooses the room "Lab 2" and pauses the whole room while candidates write in "Lab 2" and "Lab 3"
- **THEN** the attempts of "Lab 2" alone are suspended

#### Scenario: Room kept while a candidate is looked at
- **WHEN** the invigilator of "Lab 2" chooses that room, opens one of its candidates, and goes back
- **THEN** the screen lists only the entries of "Lab 2"

### Requirement: Invigilator without an assignment
The invigilation screen SHALL say to a staff member whose assignments cover no entry of an examination with entries that no candidate there is theirs, and who assigns them to a room, and not that all is well.

#### Scenario: Assignment forgotten
- **WHEN** an invigilator with no assignment opens the invigilation screen of an open examination of 40 entries in "Lab 2" and "Lab 3"
- **THEN** its heading says that no candidate here is theirs, and that an administrator assigns them to a room

### Requirement: Photo beside the waiting entry
Where the organisation holds photos, the invigilation screen SHALL show, during the window, each waiting entry's photo beside its candidate's name and reference and the controls to admit and to refuse, with a text alternative that names the photo as the candidate's, and SHALL say where an entry has no photo.

#### Scenario: Candidate checked against the photo
- **WHEN** a candidate waits at 08:03, and the invigilator looks at the invigilation screen in a viewport 360 CSS pixels wide and 640 high
- **THEN** the entry stands at the head with the candidate's photo, name, and reference, and the controls to admit and to refuse, all in view

#### Scenario: Entry without a photo
- **WHEN** a candidate whose record holds no photo waits
- **THEN** the screen says beside the entry that no photo is held

### Requirement: Start code on the invigilation screen
In an examination that states a start code, the invigilation screen SHALL show, once it is released, the current code in text of at least 48 CSS pixels and the time it changes, replacing it as it changes without a reload, and SHALL offer the control that releases it to a staff member whose roles give `coordination:write`, and to no other.

#### Scenario: Code changed while shown
- **WHEN** an invigilator keeps the invigilation screen open as the start code changes at 08:05
- **THEN** by 08:05:05 the screen shows the new code and when it changes next

#### Scenario: Invigilator without the release
- **WHEN** a staff member holding only the invigilator role opens the invigilation screen before the release
- **THEN** the screen says that the coordinator releases the code, and offers no control that releases it

### Requirement: Breaks on the invigilation screen
The invigilation screen SHALL show an entry on a break as such, with how long it has lasted and what is left where breaks are limited, and controls that end the break or hold the candidate. It SHALL NOT count the entry among those who need the invigilator, and SHALL NOT offer to end a break with the control that resumes everyone.

#### Scenario: Break seen as it starts
- **WHEN** a candidate starts a break while an invigilator has the screen open, and nobody waits or is suspended
- **THEN** within 5 seconds the entry stands as on a break, and the heading still says that nobody needs the invigilator

#### Scenario: Break ended or held by the invigilator
- **WHEN** an invigilator opens an entry that has been on a break for 4 minutes, with 6 minutes of breaks left
- **THEN** the page says both times, and offers to end the break and to pause the candidate

### Requirement: Termination confirmed as the measure for misconduct
The confirmation of a termination (`specs/platform/invigilation` "Terminating an attempt") SHALL say that termination is the measure for misconduct and leaves the attempt without a score report and without a rank, and SHALL offer in its place, for a candidate who cannot go on for another cause, such as illness, to move the entry to a make-up examination.

#### Scenario: Candidate taken ill
- **WHEN** an invigilator chooses to terminate the attempt of a candidate taken ill, in an examination whose `score_reports` is true
- **THEN** the confirmation says that termination is for misconduct and gives no report and no rank, and offers to move the entry to a make-up examination, which the invigilator chooses in its place
