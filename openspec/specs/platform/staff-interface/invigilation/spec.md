# platform/staff-interface/invigilation Specification

## Purpose

Defines the screen on which an invigilator admits candidates and watches over their attempts.

## Requirements

### Requirement: Invigilation follows the examination
While its page is shown, the invigilation screen of an examination SHALL show a change within 5 seconds of its taking effect, without a reload, and SHALL have a screen reader announce who has come to need the invigilator. A page that is hidden, as in a tab behind another, SHALL ask for nothing, and SHALL read the examination at once when it is shown again.

#### Scenario: Candidate arrives
- **WHEN** an invigilator has the invigilation screen open on a phone and a candidate enters an access code
- **THEN** within 5 seconds the entry stands at the head of the screen as waiting, with the candidate's name and reference and the controls to admit and to refuse, both in view, and is announced

#### Scenario: Candidate who comes again
- **WHEN** an invigilator refuses a candidate, who enters the access code again 3 seconds later
- **THEN** the candidate is announced again, and the controls to admit and to refuse stand beside them again

#### Scenario: Examination closed meanwhile
- **WHEN** another staff member closes the examination while an invigilator has its invigilation screen open
- **THEN** within 5 seconds the screen says that the examination is over, without a reload

#### Scenario: Incident of a colleague
- **WHEN** another invigilator of the examination records an incident while its invigilation screen is open
- **THEN** within 5 seconds the screen shows the incident, without a reload

#### Scenario: Invigilation screen in a hidden tab
- **WHEN** an invigilator leaves the tab of the invigilation screen for a minute and returns to it
- **THEN** the page makes no request during the minute, and reads the observation as the tab is shown

### Requirement: The invigilation screen reads what it shows
Each reading of the invigilation screen SHALL ask for the counts it shows, for those who need the invigilator, and for the page of entries shown, and for no other entry.

#### Scenario: Room of many
- **WHEN** an invigilator has the invigilation screen open of an examination of 300 entries, of which 2 wait and the rest write
- **THEN** each reading asks for the counts, for those who wait, and for the first 100 entries, and the screen says that 298 of 300 are writing

### Requirement: Entries on the invigilation screen
The invigilation screen SHALL say in its heading how many need the invigilator, and SHALL show each of them first, with the controls for it: those who wait for admission, and for how long, and those whose attempt is suspended. It SHALL show every entry's state, an admitted one with no open attempt as admitted and not started, its attempt's state, and its time remaining, up to 100 entries at a time, found by the start of the name or the reference, by room, and by where they stand.

#### Scenario: Admission of all who wait to start
- **WHEN** three candidates wait for admission and a fourth waits to go on at another computer
- **THEN** the fourth stands apart, to be looked at, and the control that admits everyone stands under the other three and names 3

#### Scenario: Candidate who waits on
- **WHEN** a candidate has waited for 7 minutes while an invigilator has the screen open
- **THEN** the screen says that they have waited for 7 minutes, and not that they just came

#### Scenario: Admitted and not started
- **WHEN** an invigilator admits three waiting entries, and the candidate of one of them presses Start
- **THEN** within 5 seconds the screen shows two entries as admitted and not started, and one with its attempt in progress and its time remaining

#### Scenario: Action whose answer is lost
- **WHEN** an invigilator admits a candidate, pauses another on their screen, or pauses everyone, and the answer is lost on the way
- **THEN** the screen says that there is no connection, and no more so once it reads that it was done

#### Scenario: Candidate left out as everyone is paused
- **WHEN** an invigilator pauses everyone, and the attempt of one who writes cannot be paused
- **THEN** the screen names that candidate, says why, and leads to their screen

#### Scenario: Candidate paused, found by name
- **WHEN** an invigilator who has paused everyone looks for a candidate by their name
- **THEN** the entry stands as paused, and not with a time left as one who writes has

#### Scenario: Paused among the counts
- **WHEN** an invigilator pauses the 12 who write in a room, and presses their count
- **THEN** the counts say that 12 are paused, and the list holds those 12 alone

### Requirement: Several who come back admitted at one press
Where several of those who wait to go on have an attempt that staff paused, so that nobody writes at the computers they leave, the invigilation screen SHALL offer under those to be looked at one control that admits all of these and names how many they are. One who cannot be admitted SHALL not keep back the others, and their row SHALL say why. Everyone resumed meanwhile SHALL be resumed once they are admitted.

#### Scenario: Room resumed while it is admitted
- **WHEN** an invigilator presses the control that admits the three who are paused, and at once the one that resumes everyone
- **THEN** all three are admitted, and only then everyone is resumed

#### Scenario: Room that comes back after a power cut
- **WHEN** three candidates whose attempts staff paused wait to go on at other computers, a fourth waits whose attempt is in progress, and the invigilator presses the control that admits those paused
- **THEN** it names 3, those three are admitted, and the fourth still waits

### Requirement: Candidates without a connection
The invigilation screen SHALL count and show among those who need the invigilator each candidate who is cut off (`specs/platform/invigilation` "Candidate who is cut off"), with the time since when and no control of its own. It SHALL say first that a page still open is to be left open, since it holds what they wrote and saves it once the network is back, and then how they go on where it is gone, and that their time goes on. What is done for everyone SHALL reach them.

#### Scenario: Two cables pulled in a lab
- **WHEN** nothing has been heard of two of 30 candidates for 4 minutes, and the CAT engine of one of them fails
- **THEN** the heading says that 2 people need the invigilator, the screen names both, each without a connection since that time, and says what to do, and a pause of everyone is offered for 30

### Requirement: Answers that nobody has yet
Before an examination is closed, an attempt ended, or candidates whose attempt is open are moved, the staff interface SHALL say of how many of those whom it concerns, also of those paused, nothing has been heard (`specs/kernel/attempts` "Attempt that is not heard of"), since when of the first, and that what they wrote since then will be lost.

#### Scenario: Close while one has no connection
- **WHEN** an administrator chooses to close an examination that 41 candidates are taking, of one of whom nothing has been heard since 08:17
- **THEN** the interface says that 1 of them has had no connection since 08:17, and that what they wrote since then will be lost, and no more so once they are heard again

#### Scenario: One without a connection who is paused
- **WHEN** an administrator chooses to close an examination in which one candidate is cut off and another is paused, nothing having been heard of either since 08:17
- **THEN** the interface says that 2 of them have no connection since 08:17, and that what they wrote since then will be lost

#### Scenario: End and move of one without a connection
- **WHEN** an invigilator chooses to end the examination of a candidate of whom nothing has been heard since 08:17, or opens their move to another examination
- **THEN** the interface says since when, and that what they wrote since then will be lost

#### Scenario: Move of several, one without a connection
- **WHEN** a coordinator chooses, among those of a room to be moved, a candidate of whom nothing has been heard since 09:12
- **THEN** the page says that 1 of them has had no connection since 09:12, and that what they wrote since then will be lost, and says nothing of it once that candidate is left out again

### Requirement: Candidates whose CAT engine fails
The invigilation screen SHALL count and show among those who need the invigilator each candidate who waits for a CAT engine that fails, and for how long it has, with no control of its own. It SHALL say that their time stands still, whom to tell, and what happens after 10 minutes.

#### Scenario: Engine that fails for a room
- **WHEN** the CAT engine of an examination has failed for 4 minutes, and two of its 30 candidates wait for their next question
- **THEN** the heading says that 2 people need the invigilator, and the screen names both, each waiting for the CAT engine for 4 minutes, and says whom to tell

### Requirement: Who has not begun, in the heading
Where nobody needs the invigilator, the heading of the invigilation screen SHALL say how many are still to come (`specs/platform/invigilation` "Candidates still to come"), or else how many are admitted and have not started. It SHALL say that all is well once each of them writes, is on a break, or has finished.

#### Scenario: Room that fills
- **WHEN** of 30 candidates 28 write, 1 is admitted and has not started, and 1 enters a code 20 minutes after the opening
- **THEN** the heading says until then that 1 person is not here yet, then that 1 has not started yet, and once both write, that all is well

#### Scenario: Room whose hours are later
- **WHEN** an invigilator of every room opens the invigilation screen at 08:20, while the 28 of "Bandung 1" write and the 40 of "Bandung 2" may start from 13:00
- **THEN** the heading says that all is well

### Requirement: Examination that can be closed
The invigilation screen SHALL say that an examination can be closed once each of its entries is completed or withdrawn, none may start again, and none has a result to keep or cancel (`specs/platform/invigilation` "Candidates still to come"), and only to who sees every entry. Of the entries of a room, or of the rooms a staff member is assigned to, it SHALL say no more than that everyone there has finished. Where some may start again, or have yet to choose, it SHALL say how many, and until when.

#### Scenario: Room that is done first
- **WHEN** the one candidate of "Lab 1" has finished, one of "Lab 2" writes, and a coordinator chooses the room "Lab 1"
- **THEN** the screen says that everyone here has finished, and not that the examination can be closed

#### Scenario: Everyone after the first of two attempts
- **WHEN** 3 candidates, who may take an examination twice until 02:09, have each finished once
- **THEN** the screen says that everyone has finished, and that 3 may take it again until 02:09 at the latest, and not that the examination can be closed

#### Scenario: Results not chosen yet
- **WHEN** both candidates of an examination that closes at 08:05, who may cancel their result, have ended at 05:05, and have not chosen
- **THEN** the screen says that everyone has finished, and that 2 may still keep or cancel their result until 08:05 at the latest, and not that the examination can be closed

### Requirement: Photo beside the waiting entry
Where the organisation holds photos, the invigilation screen SHALL show, during the window, each waiting entry's photo beside its candidate's name and reference and the controls to admit and to refuse, with a text alternative that names the photo as the candidate's.

#### Scenario: Candidate checked against the photo
- **WHEN** a candidate waits at 08:03, and the invigilator looks at the invigilation screen in a viewport 360 CSS pixels wide and 640 high
- **THEN** the entry stands at the head with the candidate's photo, name, and reference, and the controls to admit and to refuse, all in view

### Requirement: Photo that is not beside the waiting entry
In the place of the photo of a waiting entry the invigilation screen SHALL say where none is held, and SHALL then ask for none. Of one that is held and does not load it SHALL say so in other words, and SHALL offer there to load it again, so that no candidate whose photo is held is taken for one without.

#### Scenario: Entry without a photo
- **WHEN** a candidate whose record holds no photo waits
- **THEN** the screen says beside the entry that no photo is held, and asks the assessment platform for none

#### Scenario: Photo that does not load
- **WHEN** a candidate whose record holds a photo waits, the photo does not load, and the invigilator loads it again
- **THEN** the screen says beside the entry that the photo did not load, and not that none is held, and then shows the photo, which has the focus

### Requirement: Invigilation screen of one room
Of two rooms or more with entries that a staff member sees, the invigilation screen SHALL let them choose one, and SHALL then list only that room's entries, and its controls that admit, suspend, resume, or grant time to everyone SHALL act on the entries of that room alone. The tab SHALL keep the room chosen of an examination, as long as an entry is in it. The screen SHALL give the hours of that room, or of the only one they see, where it has its own.

#### Scenario: Screen of one room
- **WHEN** the invigilator of "Lab 2" chooses that room while entries of "Lab 2" and "Lab 3" wait
- **THEN** the screen lists only the entries of "Lab 2", and the control that admits everyone names the number of those waiting in "Lab 2"

#### Scenario: Every room chosen again
- **WHEN** Ani waits in "Lab 2" since 08:00 and Budi in "Lab 3" since 08:04, and an invigilator who has "Lab 3" shown chooses every room
- **THEN** Ani stands before Budi, and a screen reader does not announce that Ani has come

#### Scenario: Screen of a room with hours of its own
- **WHEN** the invigilator of "Bandung 2", whose hours are 13:00 to 13:30, opens the invigilation screen of an examination from 08:00 to 17:00
- **THEN** the screen says that candidates here may start from 13:00 to 13:30

#### Scenario: Only one room to see
- **WHEN** the invigilator assigned to "Lab 1" alone opens the invigilation screen of an examination with entries in three rooms
- **THEN** the screen names "Lab 1", and offers no choice of a room

#### Scenario: Whole room paused
- **WHEN** the invigilator chooses the room "Lab 2" and pauses the whole room while candidates write in "Lab 2" and "Lab 3"
- **THEN** the attempts of "Lab 2" alone are suspended

#### Scenario: Room kept while a candidate is looked at
- **WHEN** the invigilator of "Lab 2" chooses that room, opens one of its candidates, and goes back
- **THEN** the screen lists only the entries of "Lab 2"

### Requirement: Room that is not read yet
While the room chosen on the invigilation screen is awaited, the screen SHALL let nothing be done with the room before, and SHALL NOT say that all is well. Where it is refused, the screen SHALL show nothing of the room before.

#### Scenario: Room chosen on a slow connection
- **WHEN** an invigilator who has "Lab 2" shown chooses "Lab 3", and the answer takes 2 seconds and is a refusal
- **THEN** meanwhile nobody of "Lab 2" can be admitted, and the whole room cannot be paused, and then nobody of "Lab 2" is shown, and every room can be chosen again

### Requirement: Invigilation in an outage
While the invigilation screen, or that of one candidate, has had no answer for 8 seconds, or a server fails, it SHALL say that it keeps trying by itself, that candidates go on with their pages open, and where it is told afterwards whether their time stood still. It SHALL NOT say that the time stands still, which it cannot know: without the kernel it does, and not where only the platform or the staff's network is away.

#### Scenario: Invigilation opened while the kernel is away
- **WHEN** an invigilator opens the invigilation of an examination, or a candidate of it, while the platform refuses each reading since the kernel does not answer
- **THEN** the screen says so after 8 seconds and until the kernel is back, and then shows who is writing with nothing pressed

### Requirement: Invigilator without an assignment
The invigilation screen SHALL say to a staff member whose assignments cover no entry of an examination with entries that no candidate there is theirs, and who assigns them to a room, and not that all is well. To one whose assignments cover the whole of an examination without an entry it SHALL say that nobody takes it yet.

#### Scenario: Assignment forgotten
- **WHEN** an invigilator with no assignment opens the invigilation screen of an open examination of 40 entries in "Lab 2" and "Lab 3"
- **THEN** its heading says that no candidate here is theirs, and that an administrator assigns them to a room

#### Scenario: Examination published before its candidates are entered
- **WHEN** an administrator opens the invigilation screen of an open examination without an entry
- **THEN** its heading says that nobody takes it yet

### Requirement: Start code on the invigilation screen
In an examination that states a start code, the invigilation screen SHALL show, once it is released, the current code in text of at least 48 CSS pixels and the time it changes, replacing it as it changes without a reload, and SHALL offer the control that releases it to a staff member whose roles give `coordination:write`, and to no other. While one that nobody has released keeps those admitted from starting, its heading SHALL say so.

#### Scenario: Candidates who wait for the start code
- **WHEN** 3 candidates are admitted while nobody has released the start code, and a coordinator and an invigilator each open the invigilation screen
- **THEN** the coordinator reads in the heading that 3 people wait for the start code, and the one filled button releases it, and the invigilator reads there that the coordinator has not released it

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

### Requirement: Break that a pause took over
Of an entry paused during its break the invigilation screen SHALL say, wherever it offers to resume that entry alone, that this ends the break and has the candidate's time run, and that resuming everyone gives the break back. Once everyone was resumed it SHALL say how many are on their break again.

#### Scenario: Entry paused during its break
- **WHEN** an invigilator opens the invigilation screen, or the page of the entry, after everyone was paused while its candidate was on a break
- **THEN** each says beside the control that resumes the entry, and as its description to assistive technology, that its candidate was on a break, that the control ends the break and starts their time, and that resuming everyone gives it back

#### Scenario: Everyone resumed after a pause in a break
- **WHEN** an invigilator resumes everyone, 4 attempts being paused, one of them during a break, and in another examination that is paused as a whole
- **THEN** the screen says each time that 3 go on and that 1 is on a break again

### Requirement: Who paused a candidate
Where a candidate is paused, the invigilation screens SHALL say when and by whom, and whether alone, with their room, or with everyone. A resumption of everyone SHALL say how many it left paused (`specs/platform/invigilation` "Suspension that a wider one took over"), and the page of one who is paused with others SHALL offer to keep them paused as these go on. The pause of a room SHALL say how many who are admitted can still start.

#### Scenario: Everyone resumed beside one paused alone
- **WHEN** an administrator presses "Resume for everyone" while one candidate is paused with everyone, one was paused alone at 08:12, and one with their room
- **THEN** the screen says that 1 goes on and that 2 stay paused, and their rows say who paused each, at 08:12, and whether alone or with their room

#### Scenario: Candidate kept paused
- **WHEN** an invigilator opens the pages of a candidate who is paused with everyone and of one who is paused alone
- **THEN** the first alone offers to keep them paused, which says that they stay paused once the others go on

#### Scenario: Room paused beside one admitted
- **WHEN** an invigilator pauses the two who write in their room, while two others are admitted and have not started
- **THEN** the screen says that 2 are paused, and that 2 who are admitted can still start

### Requirement: Everyone resumed but who is paused alone
Where the invigilation screen shows somebody paused with others, or the examination paused as a whole, its control that resumes everyone SHALL leave paused whoever was paused with fewer, also where a colleague has resumed everyone since. Where it shows each paused alone, it SHALL resume those it shows, in one request that names them (`specs/platform/invigilation` "Resumption of those named"), and nobody paused since.

#### Scenario: Everyone resumed once more by a colleague
- **WHEN** one candidate is paused alone and then everyone, and two invigilators press the control that resumes everyone, the second after the first and before their screen shows it
- **THEN** the candidate stays paused, and the second is told so

#### Scenario: Room paused as those paused alone are resumed
- **WHEN** an invigilator presses "Resume all 2" while the screen shows two candidates, each paused alone, and a colleague has paused a room since
- **THEN** the two go on, and those of the room stay paused

#### Scenario: Last of those paused with others gone
- **WHEN** two candidates are paused alone and one with the room, a colleague ends the attempt of the third, and an invigilator presses "Resume all 2"
- **THEN** the two go on

#### Scenario: Everyone resumed beside one paused alone in a break
- **WHEN** an invigilator presses "Resume all 2" while two candidates are paused alone, one of them during a break
- **THEN** the screen says that 1 goes on and that 1 is on a break again

### Requirement: Pause that is not taken back
The invigilation screen SHALL NOT offer to take back the pause of everyone where somebody was paused with others before it, also one who waits for admission, or the examination as a whole, nor the pause of a candidate on a break: resuming would let the first go on and candidates start, and would end the break. Offered all the same where the page had not read of the break, it SHALL resume nobody, and say so.

#### Scenario: Everyone paused beside one who was paused before
- **WHEN** an invigilator pauses everyone while one candidate is paused with their room already, and in two other examinations while one is paused alone and while one is on a break
- **THEN** the screen says each time how many are paused, and offers to take back the last two pauses alone

#### Scenario: Everyone paused beside one paused who waits
- **WHEN** an invigilator pauses everyone while a candidate who was paused with their room before waits to be admitted at another computer
- **THEN** the screen says how many are paused, and does not offer to take it back

#### Scenario: Everyone paused once each was resumed in a paused examination
- **WHEN** an examination is paused as a whole, each attempt is resumed by itself, and an invigilator pauses everyone
- **THEN** the screen says how many are paused, and does not offer to take it back

#### Scenario: Break that began a moment before the pause
- **WHEN** an invigilator pauses one candidate who has begun a break since the page was last read, and presses "Undo"
- **THEN** the candidate stays paused, and the page says that resuming them alone ends their break, and that resuming everyone gives it back

### Requirement: Examination paused as a whole
While an examination is suspended as a whole (`specs/platform/invigilation` "Attempt started in a suspension"), the invigilation screen SHALL say that nobody can start, and not that all is well, also once every attempt was resumed by itself. It SHALL offer to resume the examination for everyone, whichever room is chosen, to a staff member who may act on every room, and SHALL say to any other who may.

#### Scenario: Attempts resumed one by one
- **WHEN** a coordinator assigned to every room pauses an examination in which 28 write, resumes each of the 28 by itself, and chooses the room "Lab 2"
- **THEN** the screen says that the examination is paused and that nobody can start, and its control that resumes for everyone ends the pause in every room

#### Scenario: Invigilator of one room of a paused examination
- **WHEN** the invigilator of "Lab 2" looks at the invigilation screen while the whole examination is suspended
- **THEN** it says that nobody can start, and that an administrator or whoever is assigned to every room can resume it, and offers no control that does

### Requirement: End of admission on the invigilation screen
While somebody waits, has not started, or is still to come, the invigilation screen SHALL say until when candidates can start: by the hours of the room in view where it has its own, and otherwise by the examination's.

#### Scenario: End of admission in the lead
- **WHEN** an examination admits candidates until 10:20, and 2 are still to come
- **THEN** the screen says that candidates can start until 10:20 at the latest, and says so no more once nobody is still to come

### Requirement: End of admission in a paused examination
While an examination is suspended as a whole and somebody has not started, the invigilation screen SHALL say that the end of admission moves with the pause, unless it is more than a day away (`specs/platform/invigilation` "End of admission in a suspension"). To whoever resumes it, it SHALL say until when candidates can start.

#### Scenario: Paused past the end of admission
- **WHEN** an invigilator pauses at 09:50 an examination whose admission ends at 10:00, with 3 candidates still to come, and looks at the screen at 10:05
- **THEN** it says that candidates can start until 10:00 at the latest and that the pause moves that time, and not that nobody starts any more

#### Scenario: Resumed past the end of admission
- **WHEN** the invigilator resumes that examination for everyone at 10:10
- **THEN** the screen says that candidates can start until 10:20 at the latest

### Requirement: What more time is added to
The invigilation screen and that of a candidate SHALL add the time given to the whole test where that has a limit, and otherwise to the test part, the section, or the question whose time runs. Where the time of several runs, they SHALL offer each, and that of the candidate SHALL show what is left of each. They SHALL name a unit by the title the test gives it. They SHALL offer to add time also while whoever it is for is paused.

#### Scenario: Test whose parts alone have a limit
- **WHEN** an invigilator gives 5 minutes to a candidate, or to everyone, in a test that limits the time of each part and not of the whole
- **THEN** the part whose time runs lasts 5 minutes longer

#### Scenario: Time of the whole test and of a section
- **WHEN** an invigilator opens what gives more time while the time of the test "Physics" and that of its section "Mechanics" both run
- **THEN** the screen offers "Physics" and "Mechanics", and adds the minutes to "Physics" unless "Mechanics" is chosen

#### Scenario: More time while everyone is paused
- **WHEN** an invigilator has paused all 3 candidates after a power cut, and gives everyone 5 minutes before anybody goes on
- **THEN** each has 5 minutes more, and all 3 are still paused

### Requirement: Whom more time reaches
Where more time is offered, the interface SHALL say that time given cannot be taken back, and where it is for everyone, that it goes to those who have begun and that whoever starts later has the usual time.

#### Scenario: More time before everyone has begun
- **WHEN** an invigilator opens what gives everyone more time, while some have begun and others have yet to start
- **THEN** the screen says that it goes to those who have begun, and that it cannot be taken back

### Requirement: Time given told as it was given
The record of an entry and the report of its examination SHALL say in minutes how much time was given, to the second, and alike.

#### Scenario: Time of seven minutes and a half
- **WHEN** an invigilator has given a candidate 7.5 minutes more, and staff read the record of the entry and the report of the examination
- **THEN** each says 7.5 minutes, and neither 8

### Requirement: Scores from elsewhere in the record
The record of an entry SHALL show each score from elsewhere that the candidate was given, with its outcome, the reason, and who gave it, or that they have none, and the examination from which it was taken along, if from one.

#### Scenario: Objection to a score from elsewhere
- **WHEN** a candidate was given 350.25 for `SKD`, then that they have no such score with "Mistyped", and staff read the record of the entry
- **THEN** it names both, with who gave them, the second with its reason

#### Scenario: Score that came from another examination
- **WHEN** a candidate who was given 398 for `SKD` in the examination "TKA, day 1" is moved to a make-up examination, and staff read the record of the entry there
- **THEN** it says that the 398 was taken along from "TKA, day 1"

### Requirement: Time given once though the answer is lost
More time for everyone that is asked for again since its answer was lost SHALL be given once, and the invigilation screen SHALL say that it was given already.

#### Scenario: Time asked for again after a lost answer
- **WHEN** an invigilator gives everyone 5 minutes, the answer is lost, and they press the same button again
- **THEN** everyone has 5 minutes more, and the screen says that it was given already, and not that it was given to nobody

### Requirement: What happened to a room, written down once
From what is done for a whole room, from the list of what was written down, and, while everyone is paused, from its top, the invigilation screen SHALL lead to a page that records an incident of the room chosen there, of another, or, for whoever covers every entry, of the whole examination. The page SHALL ask that what concerns one candidate be written down at that candidate. That list, the report, and the record of an entry SHALL name the room, or the whole examination, at such an incident.

#### Scenario: Power cut written down for a room
- **WHEN** an administrator has chosen "Lab 2" on the invigilation screen, opens the page from what is done for the whole room, and records that the power was out
- **THEN** one incident of "Lab 2" is recorded, and the list of what was written down names "Lab 2" at it

#### Scenario: Everyone paused
- **WHEN** an invigilator has paused everyone who writes
- **THEN** the way to write down what happened stands beside the control that resumes them

#### Scenario: Two rooms, and none chosen
- **WHEN** an invigilator assigned to "Lab 2" and "Lab 3" records what happened without having chosen a room
- **THEN** nothing is recorded, the page asks for the room, and the whole examination is not among the choices

#### Scenario: Fire alarm in the report and in a record
- **WHEN** staff read the report, and the record of an entry, after the fire alarm was recorded of the whole examination
- **THEN** both say once that the alarm rang, for the whole examination

### Requirement: Common end on the invigilation screen
Where an examination states when everyone stops, the invigilation screen and that of a candidate SHALL say when, and that neither a suspension nor a grant of time moves it, and SHALL lead whoever may change the examination to its settings. Where that end cuts time short that candidates have (`specs/platform/invigilation` "Time left before a common end"), the former SHALL say of how many, and the latter of whom.

#### Scenario: More time before a common end
- **WHEN** an invigilator opens a candidate at 11:40, in an examination whose `ends_at` is 12:30, to give them 5 minutes
- **THEN** the page says that everyone stops at 12:30, paused or given more time or not, and to a coordinator assigned to the whole examination it offers to change that

#### Scenario: More time than the common end leaves
- **WHEN** an invigilator gives Ani 10 minutes more at 11:40, who then has 55 minutes in an examination whose `ends_at` is 12:30
- **THEN** Ani's page says that this end cuts the time of Ani short, and the invigilation screen that it cuts that of 1 candidate short

### Requirement: Termination confirmed as the measure for misconduct
The confirmation of a termination (`specs/platform/invigilation` "Terminating an attempt") SHALL say that termination is the measure for misconduct and leaves the attempt without a score report and without a rank until whoever may release results clears the candidate, and SHALL offer in its place, for a candidate who cannot go on for another cause, such as illness, to move the entry to a make-up examination. It SHALL ask for the reason, and SHALL terminate nothing without one.

#### Scenario: Termination without a reason
- **WHEN** an invigilator confirms a termination and has entered no reason
- **THEN** the field asks for one in its place, the attempt goes on, and it is terminated once the invigilator has entered "A second telephone on the desk" and confirms again

#### Scenario: Candidate taken ill
- **WHEN** an invigilator chooses to terminate the attempt of a candidate taken ill, in an examination whose `score_reports` is true
- **THEN** the confirmation says that termination is for misconduct and gives no report and no rank, and offers to move the entry to a make-up examination, which the invigilator chooses in its place

### Requirement: Who took the examination
The report of an examination SHALL begin with how many of its candidates did not take it, or that all did, and SHALL count among them nobody who was withdrawn, or moved to another examination, before they began. The attendance list SHALL hold each of these too. Both SHALL say "Refused" only of whom an invigilator refused last, and of one who waited until admission ended that they had not started.

#### Scenario: Candidate withdrawn before the examination
- **WHEN** one of 40 candidates is withdrawn the day before, and the others take the examination
- **THEN** its report says that 39 of 39 took it, and its attendance list holds 40, one as withdrawn

#### Scenario: Nobody there to admit
- **WHEN** an invigilator has refused Ani, and Budi still waits to be admitted as the examination closes
- **THEN** its report says of Ani "Refused" and of Budi "Had not started", among those who did not take it and in the attendance list

### Requirement: Failures of a CAT engine in the report read
The report SHALL say, before what else happened, which sections a failure of their CAT engine cut short, and for which candidates.

#### Scenario: Section cut short for two of a room
- **WHEN** a failure of the CAT engine cut the section "Planets" short for two candidates, and nothing else was recorded
- **THEN** the report names the section and both, and does not say that nothing was recorded

### Requirement: Lost connections read afterwards
The report of an examination SHALL say of each time in which a candidate was cut off when it began and when it ended, as one line for those who were from one minute to another. The record of an entry SHALL say since when they had been at their return, or at the pause or the end that came first.

#### Scenario: Network gone in the report and in a record
- **WHEN** Ani and Budi were cut off from 09:12 to 09:21, and Citra from 09:12 to 09:24
- **THEN** the report says so in two lines, the first with 2 people, which opens to the names, and Ani's record says at 09:21 that Ani is connected again, without a connection since 09:12

### Requirement: Report that says who did what
The report of an examination on the screen SHALL name who did each thing that happened, but for a candidate, whom the line is about. What a staff member did to several candidates within a minute, such as a grant of time, SHALL be one line with how many, which opens to their names and stands open as it is printed. A close on request SHALL be one line with how many it found writing. The record of an entry SHALL tell an attempt ended by that close from one terminated for misconduct.

#### Scenario: Power cut in a room of three
- **WHEN** an invigilator suspends the 3 attempts of a room at once and gives each 5 minutes, and an administrator later closes the examination while 2 write
- **THEN** the report says so in three lines, the first two with the 3 names and the invigilator's, the third with 2 names and the administrator's

#### Scenario: Closed while nobody writes
- **WHEN** an administrator closes an examination whose candidates have finished
- **THEN** the report says that it was closed, and by whom

#### Scenario: Record of a candidate cut off by the close
- **WHEN** an invigilator ends one attempt for misconduct, an administrator closes the examination while a second candidate writes, and staff read both records
- **THEN** the first says that the attempt was ended for misconduct, with the invigilator, and the second that the examination was closed, with the administrator

### Requirement: Lines of the report
What a staff member did to a candidate a second time within a minute SHALL be a line of the report of its own, after the first. The lines of a termination and of its lifting SHALL each give the reason.

#### Scenario: Done again within a minute
- **WHEN** an invigilator gives Ani 5 minutes twice, pauses and resumes Ani, and then pauses Ani and Budi, all within one minute
- **THEN** the report says twice that Ani was given 5 minutes, then that Ani was paused, that Ani was no longer paused, and that 2 people were paused

### Requirement: Report signed as it was read
Where a report has changed since the screen read it, the control that signs it SHALL sign nothing, and the screen SHALL show the report as it is now and say so. The next press SHALL sign that.

#### Scenario: Incident recorded while the report is read
- **WHEN** a colleague records an incident while an invigilator reads the report, and the invigilator presses the control that signs it
- **THEN** nothing is signed, and the screen shows the incident and asks the invigilator to read the report again, which the next press signs
