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

### Requirement: Open examinations that need nobody
Under "Now", the list of examinations SHALL show those open whose candidates enter without an invigilator, and of whom none waits, after those that need someone, and each SHALL lead, in the list and on its own screen, to its results.

#### Scenario: Practice test open for months in the list
- **WHEN** a staff member opens the list while a practice test that admits automatically and an examination in a room are open, and nobody waits in either
- **THEN** the examination in a room stands first and leads to its invigilation, and the practice test stands after it and leads to its results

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
Where a staff member chooses one of several examinations, as for a move or an assignment, the staff interface SHALL give when each opens beside its title, which a make-up examination may share.

#### Scenario: Make-up examination of the same title
- **WHEN** a coordinator moves a candidate, and two examinations that open on two days have the title "Mars"
- **THEN** the choice names each with its day and time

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
The form of an examination SHALL offer the limit of breaks beside its times, saying whom it concerns, and the page of a draft, which publishes it, SHALL show what "Breaks that do not fit before the end" of `specs/platform/examinations` tells, with the earliest end that would be enough.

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
The staff interface SHALL print the access codes of an examination as slips, one for each candidate whose access code the staff member receives, with their name and reference, the title of the examination, its weekday, date, and time with the time zone, the entry's room where it states one, the code, the address at which it is entered, and a QR code of that address with the code in its fragment, which reaches no server.

#### Scenario: Slips for a class
- **WHEN** an invigilator prints the access codes of an examination with 3 candidates, whose entries state rooms
- **THEN** the printed pages hold 3 slips, each with those facts of one candidate, its room included, and no control of the screen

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
The row of an entry SHALL offer, until the examination is closed, a control named for the candidate's own time, which takes additional time for each part and section of the test (`specs/platform/examinations` "Additional time of an entry") and asks for nothing else. Once the attempt has started, it SHALL show the time given and SHALL take no other.

#### Scenario: Seven and a half minutes more for one candidate
- **WHEN** an invigilator presses Time of their own in the row of Ani, enters 7:30 for the part "Moons", and saves it
- **THEN** the entry has 450 additional seconds in that part, and no context variable was asked for

#### Scenario: Own time once the attempt has started
- **WHEN** an invigilator presses Time of their own in the row of a candidate whose attempt started with 7:30 more in the part "Moons"
- **THEN** "Moons: 7:30" is shown with that their attempt has started with this time, and there is no field

### Requirement: Staff of the rooms
The screen of a staff member SHALL offer the rooms an examination has when it assigns one, beside every room and another that is typed. The screen of an examination with rooms that is not closed SHALL show an administrator who watches over each room, and SHALL name a room that nobody is assigned to.

#### Scenario: Room of an assignment
- **WHEN** an administrator chooses an examination with the rooms "Lab 2" and "Lab 3" for a staff member, chooses another room, and assigns it without typing one
- **THEN** the screen refuses it beside the field, and assigns no room, and "Lab 3" is then chosen without being typed

#### Scenario: Room without an invigilator
- **WHEN** an administrator opens an examination whose room "Lab 3" no active invigilator or coordinator is assigned to
- **THEN** the screen says beside "Lab 3" that nobody is assigned, and leads to the staff members

### Requirement: A move is an action of its own
The screen of an entry neither waiting nor withdrawn, of a published examination, SHALL offer a staff member whose roles give `examinations:write` to move it to another examination (`specs/platform/examinations` "Moving an entry to another examination") as an action of its own, beside pausing and ending its attempt, whether or not an attempt is open, so that a candidate taken ill is moved without first choosing to end their attempt.

#### Scenario: Candidate taken ill moved from their screen
- **WHEN** an invigilator opens the screen of a candidate taken ill during their attempt and chooses to move them
- **THEN** the move opens without the confirmation of an ending, and once confirmed the candidate has an entry in the make-up examination and their attempt is completed, not terminated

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
