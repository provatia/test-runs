# platform/staff-interface/examinations Specification

## Purpose

Defines the screens on which staff members create an examination, set it, hand out its access codes, and read its record and its report.

## Requirements

### Requirement: What needs someone now stands first
The examinations SHALL be listed by when they need someone: those that are open and those closed that await a mark or a release, then those to come, then those that are done, the latest first. Each SHALL say how many candidates wait for admission, how many responses for a mark, or how many results for a release, as far as the staff member's roles let them act on it, and SHALL lead to that act. While its page is shown, the list SHALL show within 15 seconds what others have changed.

#### Scenario: Candidate waits in one of several examinations
- **WHEN** an invigilator opens the staff interface while one examination is open, with a candidate who waits, and another is a draft
- **THEN** the first stands under "Now", says that 1 waits, and leads to its invigilation screen, and the draft stands under "Next"

#### Scenario: One filled button of the list
- **WHEN** candidates wait in two of the examinations under "Now", and later in none
- **THEN** the one filled button of the list is that of the first of the two, and later the one that creates an examination

#### Scenario: Examination published and closed by a colleague
- **WHEN** a colleague publishes a draft the list shows under "Next", whose window is open, and then closes it
- **THEN** it stands under "Now" within 15 seconds of the first, and under "Done" within 15 seconds of the second, each without a reload

#### Scenario: Responses that await another marker
- **WHEN** a marker has given the first mark of each of the 4 responses of an essay in an examination with 2 markers, and opens its marking
- **THEN** the essay says that 4 await another marker, and no button offers one to mark

### Requirement: Open examinations that need nobody
Under "Now", the list of examinations SHALL show those open whose candidates enter without an invigilator, and of whom none waits, after those that need someone. In the list and on its own screen, each SHALL lead to its access codes until one of them was accepted, for a staff member who may share them, and to its results otherwise.

#### Scenario: Practice test open for months in the list
- **WHEN** a staff member opens the list while a practice test that admits automatically, and that candidates have entered, and an examination in a room are open, and nobody waits in either
- **THEN** the examination in a room stands first and leads to its invigilation, and the practice test stands after it and leads to its results

#### Scenario: Practice test published while it is open
- **WHEN** a coordinator publishes a practice test that is open already for 30 candidates, whom their codes let in, and one of them enters a week later
- **THEN** its one filled button leads to its access codes, beside the words that 30 can enter and nobody has, and from then on to its results

### Requirement: Only what an examination has
The page of an examination SHALL lead to its marking while a response awaits a mark, and to its cohort scores where it states one, and SHALL name neither otherwise.

#### Scenario: Examination of multiple choice alone
- **WHEN** an administrator opens a published examination whose questions are all scored by the platform and which states no cohort score, and later one with 4 responses to mark that states one
- **THEN** the page of the first names neither, and that of the second leads to its marking, with the number 4, and to its cohort scores

### Requirement: Absent after the close
Once an examination is closed, its page SHALL call those of its candidates who never entered their access code absent, SHALL say how many they are, and SHALL name them, the first ten where they are more, to a staff member whose roles let them read candidates.

#### Scenario: Three who never came
- **WHEN** a coordinator opens the page of a closed examination that Dimas Saputra, Eka Putra, and Mega Utami never entered, and later that of one that 22 candidates never entered
- **THEN** the first says that 3 were absent and names them, and the second says 22, names 10, and says that there are 12 others

### Requirement: Make-up examination for the absent
From the page of a closed examination, the staff interface SHALL let whoever may enter candidates enter the absent, all of them or those chosen, in another examination in one step, and SHALL leave them absent from the first. It SHALL offer to create that examination too, like the first but for its time, and SHALL then return to the absent.

#### Scenario: Make-up examination for three
- **WHEN** a coordinator leaves out Dimas of the three who were absent, and enters the others in the make-up examination, whose one room is "Lab 2"
- **THEN** Eka and Mega each have an entry in "Lab 2" of the make-up examination, and all three stay absent from the first

#### Scenario: Make-up examination created for the absent
- **WHEN** a coordinator chooses to create a make-up examination while entering the absent, and creates it with the time of the next Wednesday
- **THEN** the screen of the absent is shown again, and offers the draft created before the examinations of other tests

### Requirement: Refused cohort scores stand first
An examination whose last cohort score computation was refused SHALL stand under "Now" for a staff member whose roles let them read its results, SHALL say why in words, and SHALL lead to its cohort scores.

#### Scenario: Cohort scores refused
- **WHEN** an administrator opens the staff interface while a closed examination's last cohort score computation was refused with `score_out_of_range`
- **THEN** the examination stands under "Now", says that its cohort scores could not be computed because one lies beyond the maximum its outcome declares, and leads to its cohort scores

#### Scenario: Refused cohort scores that another must mend
- **WHEN** a staff member holding only the results role opens the examinations, that one, and its cohort scores
- **THEN** each says why they could not be computed, the first two lead on to the cohort scores without a filled button, and the third offers no computation

### Requirement: First examination of an organisation
While an organisation has no examination, its list SHALL say what the first one lacks, a test or candidates, and SHALL lead to it: an author who has no test to the two ways to a new one, with importing one beside it, and anyone else to an author.

#### Scenario: Examinations of a new organisation
- **WHEN** an administrator of an organisation without a test opens the examinations
- **THEN** the page says that an examination needs a test, "New test" leads to the choice between a template and an empty test, and "Import a test" stands beside it

### Requirement: Settings from the creation on
The screen that creates an examination SHALL ask in one sentence for the test, who takes it, when, and what they see, and SHALL offer every other setting one step away, in the order and the words of the settings screen, but for further cohort scores, which need the examination first. A setting that the staff member's roles do not let them change SHALL say so on both screens.

#### Scenario: Practice test released at once, as it is created
- **WHEN** an administrator completes the sentence, chooses under More settings that candidates see their result as soon as they end, and creates the examination
- **THEN** the draft holds that release, without the settings screen being opened

#### Scenario: Practice test open for months
- **WHEN** a coordinator enters 30 June as the last day of a new examination, and then moves its opening by a day
- **THEN** the sentence says that it is open until 30 June, 23:59, before and after the move

#### Scenario: Creation without the role that releases
- **WHEN** an invigilator opens More settings as they create an examination
- **THEN** when candidates see their result is shown as it is usual, with that only who may release results changes it, and that they may too once candidates are let in by their code alone, if those see no solutions or they are also an author

#### Scenario: Practice examination of an invigilator
- **WHEN** an invigilator who creates an examination has candidates let in by their code alone, chooses that they see their result as soon as they end, and then has an invigilator let them in after all
- **THEN** the second choice is offered once the first is made, and the third gives back the usual release by staff, with who may change it

#### Scenario: Practice examination with solutions of an author
- **WHEN** a staff member who is an invigilator and an author prepares an examination whose candidates are let in by their code alone and read the solutions, and has the results and the solutions shown as soon as they end, and then has an invigilator let them in after all
- **THEN** both choices are offered while the code alone lets candidates in, and are then given back as usual, by staff and at the close, with who may change them

### Requirement: Hours of a new examination
The screen that creates an examination SHALL say, before it is created, until when candidates can start, or, where that time has passed, that nobody could.

#### Scenario: Examination of this morning
- **WHEN** at 14:00 a coordinator chooses today, 08:00, for 3 hours
- **THEN** the screen says that the time has passed and that nobody could start, and says until when they can once tomorrow is chosen

### Requirement: Groups of a new examination
The screen that creates an examination SHALL let one group or several be chosen to take it, or nobody yet. It SHALL propose a title that names the test and, where they fit, the groups, and SHALL enter the candidates of each group once the examination is created. Of a group that is not entered it SHALL say so by its name, and SHALL enter the others.

#### Scenario: Try-out for two classes
- **WHEN** a coordinator chooses the groups "Class A" and "Class B" and creates an examination of the test "Try-out 1"
- **THEN** it is titled "Try-out 1, Class A, Class B", and holds the candidates of both classes, each once

#### Scenario: Second of three groups not entered
- **WHEN** the connection is lost while the second of three groups is entered, and is there again for the third
- **THEN** the examination holds the candidates of the first and the third, and the staff interface names the second as the one it is without

### Requirement: Device check of a new examination
The screen that creates an examination SHALL propose the device check that fits the test chosen (`specs/platform/admission` "Device check that fits a test"), until the staff member sets another, which a further choice of a test SHALL leave as it is. An examination made like another SHALL keep the check of that one.

#### Scenario: Listening test chosen
- **WHEN** a coordinator chooses a test that plays a recording, and creates the examination without opening its further settings
- **THEN** its candidates check their sound before Start

#### Scenario: Check turned off
- **WHEN** a coordinator chooses a listening test, sets that nothing is checked, and then chooses another listening test
- **THEN** the examination is created without a check

#### Scenario: Like an examination without a check
- **WHEN** a coordinator makes another like an examination of a listening test that checks nothing
- **THEN** the examination is created without a check

### Requirement: Another like an examination
The page of an examination SHALL offer to make another like it, which opens the creation with its settings, cohort scores included, and asks for its time and who takes it anew. It SHALL copy no entry, no access code, and no time, and SHALL leave as usual what the staff member's roles do not let them state. Given another test, it SHALL state no cohort scores, since those it had name the outcomes of the first.

#### Scenario: Make-up examination after a wrong setting
- **WHEN** a coordinator closes an examination published with a wrong attempt limit, presses Make another like this, corrects the limit, chooses the group, and creates it
- **THEN** the draft has every other setting of the first, and none of its entries, codes, or times

#### Scenario: Another examination of another test
- **WHEN** an author who may create examinations makes another like an examination that states a cohort score, and chooses another test
- **THEN** the creation states every other setting and no cohort scores, and the examination holds those of that test's template, if it has one

### Requirement: Cohort scores that go with their test
Where another test is chosen for a draft that holds cohort scores, or for an examination made like one whose cohort scores it was to state, the staff interface SHALL say beside the test, before anything is saved, how many cohort scores the examination loses, and that it takes those of the template of the test chosen, if there are any. It SHALL say so no more once the first test is chosen again.

#### Scenario: Another test for a draft whose cohort scores were changed
- **WHEN** a coordinator chooses another test in the settings of a draft whose seven cohort scores an author changed
- **THEN** the settings say that the examination loses the seven with this test, and nothing is changed until the coordinator presses Save

### Requirement: Examinations told apart
Where a staff member chooses one of several examinations, as for a move or an assignment, the staff interface SHALL give when each opens beside its title, which a make-up examination may share. For a candidate who goes on to another examination, it SHALL name the test of each too, SHALL offer those of the same test first, and SHALL leave out those that are closed or whose hours have passed.

#### Scenario: Make-up examination of the same title
- **WHEN** a coordinator moves a candidate, and two examinations that open on two days have the title "Mars"
- **THEN** the choice names each with its day and time

#### Scenario: Make-up examination among those of a term
- **WHEN** a coordinator enters the absent of a mathematics examination on 12 January, while a physics examination opens on 18 January, make-up examinations of the same test open on 20 and 28 January, and one of 4 January was never closed
- **THEN** the choice offers the two of the same test in order of their days, then the physics examination, each with its test, and not the one of 4 January

### Requirement: Settings of an examination by when they act
The staff interface SHALL show the settings of an examination in groups, in the order in which they act on a candidate: where it is taken; admission, with the start code and the device check; the question screen, its supports, schedule, and final answers; forms; results, rank, cancelling, and reports; cohort scores and their recomputation; and the score board. A setting that may no longer change SHALL be shown with the reason (`specs/platform/examinations` "Changes to a published examination").

#### Scenario: Score board switch
- **WHEN** an administrator opens the score board of an examination whose results are released at completion
- **THEN** the switch stands beside the board's address and a warning that anyone with the address reads the released results by entry number, and that a row appearing soon after a known person finishes can tell whose it is

#### Scenario: Board of results released by staff
- **WHEN** an administrator opens the score board of an examination whose results are released by staff
- **THEN** no switch is offered, and the group says that a board needs results released as each attempt ends

#### Scenario: Settings that release results, read by an invigilator
- **WHEN** a staff member holding only the invigilator role opens the results settings of a draft examination
- **THEN** cancelling, and, unless `specs/platform/examinations` "Practice examination" lets them, release and solutions at completion, are shown with who may change them, and no control changes them

#### Scenario: Admission of a published examination
- **WHEN** an administrator opens the settings of a published examination
- **THEN** its admission is shown with the reason that it cannot change after the publication, and its title can be changed

#### Scenario: Support offered through the API
- **WHEN** a coordinator turns high contrast on in the settings of a draft examination whose `offered_supports`, stated through the API, offer larger text at 24 points and a line reader
- **THEN** the examination offers the three, the text still at 24 points, and another made like it does too

#### Scenario: Settings after the first release
- **WHEN** an administrator opens the settings of a closed examination one of whose results is released
- **THEN** what its candidates read, its rank, and its cohort scores are shown with the reason that results are released, and no control changes them

### Requirement: Context variables only where questions read them
The form of an examination, and the row of an entry in a control of its own, SHALL offer fields for context variables only where the version of the test that the examination offers declares any (`specs/platform/access` "Whether a test declares context variables") or cannot be read, or where the examination or the entry holds a value, so that it can be taken out.

#### Scenario: Test without context variables
- **WHEN** an invigilator opens the settings and the entries of an examination whose test declares no context variable
- **THEN** neither the form nor the row of an entry speaks of what questions read

#### Scenario: Context variables in the next version alone
- **WHEN** an examination offers version 1 of a test, which declares none, and version 2 declares `COHORT`
- **THEN** the entries offer no field for context variables, and the form offers it once version 2 is chosen

#### Scenario: Value of a test that declares none any more
- **WHEN** an entry holds a value for `COHORT`, and its examination's test declares no context variable
- **THEN** the row of the entry offers the control in which the value is taken out

### Requirement: What depends on the test shown with the rest
The entries SHALL be shown without asking for the test: the examination says whether it declares context variables, and where it does not say, each row SHALL offer their fields. The form of an examination SHALL be shown once the test is read or refused, with all that depends on it, so that nothing moves what is about to be pressed; a refusal SHALL be said where the scores to rank by would stand. The sections of a result that were cut short SHALL take their place before their titles are read.

#### Scenario: Entries of a test that declares a context variable
- **WHEN** an invigilator opens the entries of an examination that says that its test declares context variables
- **THEN** each row has the control of what questions read since it was shown, and no test is asked for

#### Scenario: Entries while the kernel is out of reach
- **WHEN** an invigilator opens the entries of an examination that does not say whether its test declares context variables
- **THEN** each row has the control of its room and that of what questions read since it was shown

#### Scenario: Settings shown whole
- **WHEN** the examination is read, and its test, which declares a context variable, 2 seconds later
- **THEN** the screen says after 1 second that it is loading, and the form is shown once the test is read, with what questions read of the place in it

#### Scenario: Settings of a test that cannot be read
- **WHEN** the test is refused with 503
- **THEN** the form is shown, says where the scores to rank by would stand that the service cannot be reached, and offers to read them again

### Requirement: Supports for every candidate in the same words
The settings of an examination SHALL offer supports to every candidate by the fields and in the words of the form of access needs, without time, breaks, and the language of the interface.

#### Scenario: Same words in the settings
- **WHEN** an administrator opens the supports offered to every candidate in the settings of an examination
- **THEN** each support the form of a candidate offers stands there in the same words, and no field for time, breaks, or the language of the interface does

### Requirement: Limit of breaks on the examination's form
The form of an examination SHALL offer the limit of breaks beside its times, saying whom it concerns, and the page of a draft, which publishes it, SHALL show what "Breaks that do not fit before the end" of `specs/platform/attempt-settings` tells, with the earliest end that would be enough.

#### Scenario: Later end taken
- **WHEN** staff are told that 1 entry may not finish before 11:00 and would by 11:15, and take the end offered
- **THEN** the examination ends at 11:15, and the notice is gone

### Requirement: Consequence of the limit of breaks
Beside the limit of breaks, the form of an examination SHALL say, while none is stated, that breaks then have no limit but the end of the attempt, and that a candidate may leave the room's sight during one; and, while one is stated, that the test goes on by itself once the limit is used up, whether or not the candidate is back. The text SHALL be the description of the field, so that a screen reader reads it with the field.

#### Scenario: No limit stated
- **WHEN** staff open the form of an examination that states no limit of breaks
- **THEN** the text beside the field says that breaks have no limit and that a candidate may leave the room's sight during one

#### Scenario: Limit stated
- **WHEN** staff enter a limit of 10 minutes
- **THEN** the text says instead that the test goes on by itself after 10 minutes of breaks in all

### Requirement: Scores of a rank by their labels
The settings of an examination SHALL name each score a rank compares, and the outcome its cut asks for, by the label the test gives it, with its identifier where two have the same label, and by its identifier alone where it has none.

#### Scenario: Outcomes of a rank by their labels
- **WHEN** a test declares `TOTAL` labelled "Total score", `MATH_1` and `MATH_2` both labelled "Mathematics", and `SCORE` without a label
- **THEN** the settings offer "Total score", "Mathematics (MATH_1)", "Mathematics (MATH_2)", and "SCORE"

### Requirement: Quit password in the staff interface
The invigilation screen of an examination taken in Safe Exam Browser, and its settings beside the configuration, SHALL show the quit password (`specs/platform/safe-exam-browser` "Reading the quit password") to a staff member whose roles give `invigilation:write`, once they ask for it, and SHALL say before that that the audit trail names who reads it. It SHALL be shown as the browser takes it, and SHALL be hidden again at a press.

#### Scenario: Password read on the invigilation screen
- **WHEN** an invigilator opens the invigilation screen of an examination taken in Safe Exam Browser, and presses the control that shows the quit password
- **THEN** no request asked for the password before the press, and the screen shows it after, with where the browser asks for it

#### Scenario: Password hidden again
- **WHEN** the invigilator presses the control again
- **THEN** the screen no longer holds the password

### Requirement: What a publication fixes
Before Publish, the page of a draft SHALL name with its value each setting that the publication fixes: always the test, the attempts, who lets candidates in, when they see their result, and who marks, and any other that is not as usual; and SHALL lead from there to the settings.

#### Scenario: Wrong admission seen before the publication
- **WHEN** a coordinator opens the page of a draft that nobody has to let candidates into, and that they meant to be invigilated
- **THEN** the list above Publish says that a code alone lets candidates in, and a link beside it opens the settings

### Requirement: Shared items before the publication
The page of a draft examination, and the confirmation of its publication, SHALL name each examination with which it shares items not listed for linking (`specs/platform/examinations` "Items shared with another examination"), with their number, and, to a staff member who reads the item bank, with their QTI identifiers, as the setting that lists items for linking takes them.

#### Scenario: Afternoon examination about to be published
- **WHEN** an administrator publishes the afternoon examination that shares 2 items not listed for linking with the morning examination
- **THEN** the confirmation names the morning examination and 2 items before the administrator confirms

### Requirement: Examination without a candidate
While an examination that is not closed has no entry, its page SHALL say to a staff member who may add entries that nobody takes it yet, and SHALL lead them to do so first. The page of such a draft SHALL also offer to publish it without candidates, saying that they can be added until it closes.

#### Scenario: Draft without a candidate
- **WHEN** an invigilator opens a draft with no entry
- **THEN** its page says that nobody takes it yet, its one filled button leads to adding candidates, and another publishes it without them

#### Scenario: Open examination without a candidate
- **WHEN** an invigilator opens a published examination with no entry, before it opens and once it is open
- **THEN** its page says each time that nobody takes it yet and leads to adding candidates, and says of no candidate that they have a code

### Requirement: Access codes are handed out
The staff interface SHALL print the access codes of an examination as slips, one for each candidate whose access code the staff member receives, with their name and reference, the title of the examination, from when they may enter and until when they may start, with the weekday, the date, and the time zone, the entry's room where it states one, the code, the address at which it is entered, and a QR code of that address with the code in its fragment, which reaches no server.

#### Scenario: Slips for a class
- **WHEN** an invigilator prints the access codes of an examination with 3 candidates, whose entries state rooms
- **THEN** the printed pages hold 3 slips, each with those facts of one candidate, its room included, and no control of the screen

#### Scenario: Slip of a room with hours of its own
- **WHEN** the slips are printed of an examination from 08:00 to 17:00 with an entry in "Bandung 2", whose hours are 13:00 to 13:30
- **THEN** its slip says to come at 13:00 and to start by 13:30

#### Scenario: Slips of one room
- **WHEN** the invigilator assigned to the room "Lab 2" prints the slips of an examination with 20 entries in "Lab 2" and 20 in "Lab 3"
- **THEN** the printed pages hold the 20 slips of "Lab 2", and say that the slips of the other rooms are printed by their staff

### Requirement: Link of one candidate
Beside each access code, the staff interface SHALL offer to copy the link that enters with it, as for a buyer who is handed theirs at once, and SHALL say whose link was copied, or that the browser did not let it.

#### Scenario: Link handed to a buyer
- **WHEN** an invigilator copies the link beside the access code of Budi, and pastes it into a message
- **THEN** the message holds the address that the QR code of Budi's slip holds

### Requirement: Photo on the slip
Where the organisation holds photos, a slip printed by a staff member whose roles give `admission:write`, in the time of `specs/platform/candidates` "When a photo is shown", SHALL hold the candidate's photo, and one printed otherwise SHALL say from when the photo is printed.

#### Scenario: Slips the day before
- **WHEN** an invigilator prints at 15:00 the slips of an examination that opens at 07:00 the next day, in an organisation that holds photos
- **THEN** each slip holds the candidate's photo

#### Scenario: Slips printed two days before
- **WHEN** an invigilator prints the same slips two days before
- **THEN** each slip says that the photo is printed from 07:00 the day before the examination, and holds none

### Requirement: Own time of a candidate in the entries
The row of an entry SHALL offer, until the examination is closed, a control named for the candidate's own time, which takes additional time for each part and section of the test (`specs/platform/entries` "Additional time of an entry") and asks for nothing else. Once the attempt has started, it SHALL show the time given and SHALL take no other.

#### Scenario: Seven and a half minutes more for one candidate
- **WHEN** an invigilator presses Time of their own in the row of Ani, enters 7:30 for the part "Moons", and saves it
- **THEN** the entry has 450 additional seconds in that part, and no context variable was asked for

#### Scenario: Own time once the attempt has started
- **WHEN** an invigilator presses Time of their own in the row of a candidate whose attempt started with 7:30 more in the part "Moons"
- **THEN** "Moons: 7:30" is shown with that their attempt has started with this time, and there is no field

### Requirement: Rooms of an examination
Until the close, the page of an examination SHALL lead whoever may change it to its rooms: those of its entries, those with hours of their own, and those staff are assigned to, in the order they open, each with the number of its candidates, its hours, and, for an administrator, who watches over it. A room with candidates that nobody watches over SHALL stand out, and so SHALL how many candidates have no room where others have one.

#### Scenario: Rooms of two sessions
- **WHEN** an administrator opens the rooms of an examination of 340 candidates, where "Bandung 2" has 158 of them, the hours 13:00 to 13:30, and nobody assigned, and "Bandung 1" 180, the hours 08:00 to 08:30, and "Ani"
- **THEN** "Bandung 1" stands first with 180, 08:00 – 08:30, and "Ani", and "Bandung 2" after it with 158, 13:00 – 13:30, and that it has no invigilator yet, and 2 candidates are said to have no room yet

### Requirement: Page of a room
The page of a room SHALL change its hours, saying when the last of its candidates finishes by the time of the test, and, for an administrator, who is assigned to it, leaving their other assignments as they are. Once it has changed the hours of a room with candidates in a published examination, it SHALL say what the slips printed before say, and lead to printing that room's again.

#### Scenario: Session moved to the afternoon
- **WHEN** the hours of "Bandung 1", a room of 180 candidates, are changed from 08:00 and 08:30 to 14:00 and 14:30, in a published examination whose test takes 100 minutes
- **THEN** the page says that the last one finishes at 16:10 and, once that is saved, that the slips printed before say 08:00, and leads to printing 180

#### Scenario: Invigilator assigned on the page of a room
- **WHEN** an administrator ticks "Joko", who is assigned to a room of another examination, on the page of "Bandung 1", and saves it
- **THEN** "Joko" is assigned to "Bandung 1" and to the other room

#### Scenario: Assignment refused after the hours are changed
- **WHEN** an administrator changes the hours of "Bandung 1" from 08:00 to 14:00 and ticks "Joko", and the assessment platform takes the hours and refuses the assignment
- **THEN** the page says why it was refused and that the slips printed before say 08:00, and saving again sends the assignment alone

#### Scenario: Room with one time alone
- **WHEN** an administrator gives a room the time it opens, not the one after which nobody starts, and saves it
- **THEN** the page refuses it beside the time that is missing, and changes nothing

#### Scenario: Room whose name is taken
- **WHEN** an administrator adds a room by the name "Bandung 1", which the examination has
- **THEN** the page refuses it beside the name, and "Bandung 1" keeps its hours and its invigilators

### Requirement: Rooms that move with their examination
Where the settings of an examination move its opening and its closing by the same time, the hours of its rooms SHALL move by as much. Where they leave out a time of a room otherwise, the field SHALL name that room, and nothing SHALL be saved.

#### Scenario: Examination put off by a week
- **WHEN** a coordinator moves an examination, open on 16 January from 08:00 to 17:00, to the same times of 23 January, with "Bandung 2" from 13:00 to 13:30
- **THEN** "Bandung 2" is open on 23 January from 13:00 to 13:30

#### Scenario: Room left out by an earlier end
- **WHEN** the coordinator lets that examination end at 12:00 on 16 January instead
- **THEN** the field of that time says that the room "Bandung 2" has times outside it, and the examination ends at 17:00

### Requirement: Room that is not used
The page of a room with candidates SHALL offer to give all of them another room of the examination that is not over, saying once more how many go where before it does, and then how many went and how many stay, since they have begun.

#### Scenario: Session cancelled on its page
- **WHEN** an administrator moves the 176 candidates of "Bandung 2" to "Bandung 1", which has 180, and 2 of them have begun
- **THEN** the page asks once more, naming 176, "Bandung 1", and its 180, and then says that 174 were moved and 2 stay in "Bandung 2"

#### Scenario: Session cancelled once the other is over
- **WHEN** an administrator opens the page of "Bandung 2" at 10:00, and nobody starts in "Bandung 1", the only other room, after 08:30
- **THEN** the page does not offer to move the candidates of "Bandung 2"

### Requirement: Report of a room on the screens
The invigilation screen SHALL lead to the report of a room once everyone in it has finished, and the page of an examination SHALL lead a staff member who covers rooms alone to the report of each. That report SHALL begin with its date and, by name, who did not come and who was refused, SHALL open the whole attendance list on request and as it is printed, and SHALL say that a signature is for that room alone.

#### Scenario: Room over before the others
- **WHEN** the last candidate of "Bandung 1" finishes after the end of its hours, while "Bandung 2" still writes
- **THEN** the invigilation screen of its invigilator says that everyone has finished, and leads to the report of "Bandung 1"

#### Scenario: Room signed on a phone
- **WHEN** the invigilator of "Bandung 1" opens its report once its last candidate has finished, 2 of 180 not having come
- **THEN** it begins with the date and the names of those 2, opens the list of 180 on request and as it is printed, and its one filled button signs the report of "Bandung 1"

### Requirement: Rooms offered for an assignment
The screen of a staff member SHALL offer the rooms an examination has when it assigns one, beside every room and another that is typed.

#### Scenario: Room of an assignment
- **WHEN** an administrator chooses an examination with the rooms "Lab 2" and "Lab 3" for a staff member, chooses another room, and assigns it without typing one
- **THEN** the screen refuses it beside the field, and assigns no room, and "Lab 3" is then chosen without being typed

### Requirement: A move is an action of its own
The screen of an entry neither waiting nor withdrawn, of a published examination, SHALL offer a staff member whose roles give `examinations:write` to move it to another examination (`specs/platform/entries` "Moving an entry to another examination") as an action of its own, beside pausing and ending its attempt, whether or not an attempt is open, so that a candidate taken ill is moved without first choosing to end their attempt.

#### Scenario: Candidate taken ill moved from their screen
- **WHEN** an invigilator opens the screen of a candidate taken ill during their attempt and chooses to move them
- **THEN** the move opens without the confirmation of an ending, and once confirmed the candidate has an entry in the make-up examination and their attempt is completed, not terminated

### Requirement: Several candidates moved at once
From the invigilation of a room, or of every room, a staff member whose roles give `examinations:write` SHALL be able to move those whose attempt is open to another examination at once, as when the ministry held the TKA of 27 October 2026 again after a fault (circular 22/2026). The page SHALL tick those paused, say where each stands and what time is left, say that each attempt ends with its saved answers and is not taken up again, and name on its button how many go where, and when.

#### Scenario: Power cut in one room
- **WHEN** Ani and Budi are paused in "Lab 2" with 40 minutes and with 52 minutes 10 seconds left, Citra goes on writing there, and a coordinator opens the move of that room and chooses the make-up examination of 20 January with the reason "Power cut, 09:10"
- **THEN** Ani and Budi are ticked and Citra is not, the button names 2 candidates, the make-up examination, and its day, and once it is pressed both have an entry there with a new code, and Citra writes on

#### Scenario: One who waits with the test open
- **WHEN** a coordinator opens that move while Eka, who has entered the code at another computer, waits for admission with the attempt open
- **THEN** the page says that 1 candidate with a test open is to be admitted first

### Requirement: Those left out of a move of several
Of several candidates moved at once, whoever has ended the test before their turn SHALL not be moved, and keep the result, and one refused for a cause of their own SHALL not keep the others back; the screen SHALL name each with the cause. After an answer that never came, the screen SHALL say how many are moved, and the next press SHALL move the rest, and nobody twice.

#### Scenario: One who ended the test before the move
- **WHEN** Budi ends the test after the page has listed Ani and Budi, and a coordinator then moves both
- **THEN** Ani alone is moved, and the screen names Budi, who has ended the test and keeps the result

#### Scenario: One of three who is in the make-up examination
- **WHEN** a coordinator moves Ani, Budi, and Citra to an examination that Ani is in already
- **THEN** Budi and Citra are moved, and the screen names Ani, who is in that examination already

#### Scenario: Answer lost half-way
- **WHEN** the answer to the second of three moves is lost, and the coordinator presses the button again
- **THEN** the screen has said that 1 of 3 is moved and kept the reason, each of the three then has one entry in the make-up examination, and the screen names the second, whose code stands with the others of it

### Requirement: Room of those who go on
Where the examination that a candidate goes on to has several rooms, the staff interface SHALL ask for the room before it enters or moves anybody, and SHALL take its only room without asking.

#### Scenario: Make-up examination in two rooms
- **WHEN** a coordinator enters the absent in a make-up examination with the rooms "Lab 2" and "Lab 3"
- **THEN** the screen asks which of the two, and enters nobody until one is chosen

### Requirement: New codes shown at once
After candidates are entered in or moved to another examination from the first, the staff interface SHALL show from when they may enter, and the new access code of each, to be copied as a link or printed as a slip, and the slips of these alone. Where the answer holds no code, since the examination is a draft or the request was sent again after its answer was lost, it SHALL say so, naming whose is missing among others, and SHALL lead to the examination that has it.

#### Scenario: Codes of those entered
- **WHEN** a coordinator has entered Eka and Mega in the make-up examination
- **THEN** the screen names each with their new code, and a print holds two slips, of the make-up examination and "Lab 2"

#### Scenario: Code of a moved candidate
- **WHEN** an invigilator moves Ani, who was taken ill, to the room "Lab 3" of the make-up examination, which opens at 08:00, and that room at 13:00
- **THEN** the screen shows 13:00 and Ani's new code, says that the former one no longer works, and offers to copy its link and to print its slip

#### Scenario: Answer lost on the way
- **WHEN** the answer to the entering of three candidates is lost, and the coordinator presses the button again
- **THEN** each has one entry in the make-up examination, and the screen says that their codes stand with the others of it and leads there

#### Scenario: Make-up examination not published
- **WHEN** a coordinator enters the three absent in a draft that two of them were entered in before
- **THEN** the screen says that one was added, that two had an entry there already, and that the code comes once the draft is published

### Requirement: A move is told of afterwards
The record of an entry and the report of its examination SHALL name the examination the entry was moved to, and say why.

#### Scenario: Move read afterwards
- **WHEN** a coordinator opens the screen of an entry moved to "Mars, make-up" with the reason "Taken ill, 09:20", and then the report of its examination
- **THEN** each names "Mars, make-up" and gives the reason

### Requirement: Breaks in the record and the report shown
The record of an entry SHALL call the start and the end of a break by that name, and not a pause, and the report of an examination SHALL show each break with when it started, when it ended, and whether the candidate, the assessment platform by itself, or a staff member ended it.

#### Scenario: Breaks read afterwards
- **WHEN** staff open the report of an examination in which one break was ended by its candidate, one by the limit, and one by an invigilator
- **THEN** the report says of each when it ended and which of the three ended it
