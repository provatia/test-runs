# platform/staff-interface Specification

## Purpose

Defines the staff interface, the screens with which the staff members of an organisation do their work in a browser: what it offers, how it follows a staff member's roles, and its accessibility, screen sizes, and interface strings.

## Requirements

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

### Requirement: Screens follow the roles
The staff interface SHALL have four areas, examinations, the item bank, candidates, and settings, and SHALL show a staff member those whose scopes their roles give, and no navigation to any other. Everything of an examination, its candidates, its access codes, its invigilation, its marking, its results, and its settings, SHALL be reached from the examination. A staff member SHALL begin with the first area their roles give, and one who has a single area SHALL be shown no navigation.

#### Scenario: Marker signed in
- **WHEN** a staff member holding only the marker role signs in
- **THEN** the interface shows the examinations that have responses to mark, and no link to candidates, results, the item bank, or settings

#### Scenario: Only the results
- **WHEN** a staff member holding only the results role signs in, and opens a closed examination with 2 final results, one of a marked essay
- **THEN** they begin with the examinations and are shown no navigation, the examination leads to its results, which they read with the marks and release, and no screen offers them a correction, a rescoring, an outcome to give, a computation, or a change of the examination

#### Scenario: Examination of someone assigned to one room
- **WHEN** an invigilator assigned to "Lab 2" alone opens a draft with entries in "Lab 2" and "Lab 3", and later the same examination published
- **THEN** its page leads to its candidates, and once published to its access codes and invigilation, and offers neither its settings, its publication, its close, nor its deletion

### Requirement: Address that a role does not give
The address of a screen that a staff member's roles do not give SHALL answer that no page of theirs has it, with a way to where they begin. No screen SHALL ask the assessment platform for what their roles refuse, nor lead to a screen they do not have.

#### Scenario: Every address as every role
- **WHEN** an author, an invigilator, a coordinator, a marker, and a staff member holding only the results role each open the address of every screen
- **THEN** each address shows its screen or says that no page of theirs has it, the assessment platform refuses none of their requests for a missing scope, and no link of a screen leads to one that is not theirs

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

### Requirement: Cohort scores that go with their test
Where another test is chosen for a draft that holds cohort scores, or for an examination made like one whose cohort scores it was to state, the staff interface SHALL say beside the test, before anything is saved, how many cohort scores the examination loses, and that it takes those of the template of the test chosen, if there are any. It SHALL say so no more once the first test is chosen again.

#### Scenario: Another test for a draft whose cohort scores were changed
- **WHEN** a coordinator chooses another test in the settings of a draft whose seven cohort scores an author changed
- **THEN** the settings say that the examination loses the seven with this test, and nothing is changed until the coordinator presses Save

### Requirement: What a publication fixes
Before Publish, the page of a draft SHALL name with its value each setting that the publication fixes: always the test, the attempts, who lets candidates in, when they see their result, and who marks, and any other that is not as usual; and SHALL lead from there to the settings.

#### Scenario: Wrong admission seen before the publication
- **WHEN** a coordinator opens the page of a draft that nobody has to let candidates into, and that they meant to be invigilated
- **THEN** the list above Publish says that a code alone lets candidates in, and a link beside it opens the settings

### Requirement: Examination without a candidate
While an examination that is not closed has no entry, its page SHALL say to a staff member who may add entries that nobody takes it yet, and SHALL lead them to do so first. The page of such a draft SHALL also offer to publish it without candidates, saying that they can be added until it closes.

#### Scenario: Draft without a candidate
- **WHEN** an invigilator opens a draft with no entry
- **THEN** its page says that nobody takes it yet, its one filled button leads to adding candidates, and another publishes it without them

#### Scenario: Open examination without a candidate
- **WHEN** an invigilator opens a published examination with no entry, before it opens and once it is open
- **THEN** its page says each time that nobody takes it yet and leads to adding candidates, and says of no candidate that they have a code

### Requirement: Another like an examination
The page of an examination SHALL offer to make another like it, which opens the creation with its settings, cohort scores included, and asks for its time and who takes it anew. It SHALL copy no entry, no access code, and no time, and SHALL leave as usual what the staff member's roles do not let them state. Given another test, it SHALL state no cohort scores, since those it had name the outcomes of the first.

#### Scenario: Make-up examination after a wrong setting
- **WHEN** a coordinator closes an examination published with a wrong attempt limit, presses Make another like this, corrects the limit, chooses the group, and creates it
- **THEN** the draft has every other setting of the first, and none of its entries, codes, or times

#### Scenario: Another examination of another test
- **WHEN** an author who may create examinations makes another like an examination that states a cohort score, and chooses another test
- **THEN** the creation states every other setting and no cohort scores, and the examination holds those of that test's template, if it has one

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

### Requirement: Breaks on the invigilation screen
The invigilation screen SHALL show an entry on a break as such, with how long it has lasted and what is left where breaks are limited, and controls that end the break or hold the candidate. It SHALL NOT count the entry among those who need the invigilator, and SHALL NOT offer to end a break with the control that resumes everyone.

#### Scenario: Break seen as it starts
- **WHEN** a candidate starts a break while an invigilator has the screen open, and nobody waits or is suspended
- **THEN** within 5 seconds the entry stands as on a break, and the heading still says that nobody needs the invigilator

#### Scenario: Break ended or held by the invigilator
- **WHEN** an invigilator opens an entry that has been on a break for 4 minutes, with 6 minutes of breaks left
- **THEN** the page says both times, and offers to end the break and to pause the candidate

### Requirement: The invigilation screen reads what it shows
Each reading of the invigilation screen SHALL ask for the counts it shows, for those who need the invigilator, and for the page of entries shown, and for no other entry.

#### Scenario: Room of many
- **WHEN** an invigilator has the invigilation screen open of an examination of 300 entries, of which 2 wait and the rest write
- **THEN** each reading asks for the counts, for those who wait, and for the first 100 entries, and the screen says that 298 of 300 are writing

### Requirement: A press on a row that has just moved
The staff interface SHALL leave out a press of a pointer on a row or a button that came to where another could be pressed 0.5 seconds before or less, as the second of two. The invigilation screen SHALL carry out a press on one that came where none could. Once a candidate is admitted, refused, or resumed there, it SHALL move the focus to the name of the next who needs the invigilator, whom the invigilator looks at before admitting, and SHALL have a screen reader told what was done.

#### Scenario: Row that stays under the thumb
- **WHEN** the invigilator admits the first of two candidates who wait, and a third enters while the pointer is on the control that admits the second
- **THEN** that control stays where it is, the third is shown after it, and the first leaves the list once it has been left alone

#### Scenario: First press on a row that has just come
- **WHEN** a candidate's row comes into the list of those who wait, where no other row stood, and the invigilator presses its Admit as it appears
- **THEN** the candidate is admitted

#### Scenario: Notice that moves the rows
- **WHEN** a notice appears above those who wait, and the invigilator's press falls on the row that it moved under their thumb
- **THEN** nobody is admitted by that press, and the same press is carried out once the row has stood there for longer than 0.5 seconds

#### Scenario: Pause pressed twice
- **WHEN** the invigilator taps twice on Pause on a candidate's screen, where Resume then stands
- **THEN** the candidate is paused, and is not resumed by the second tap

#### Scenario: Admit pressed twice
- **WHEN** the invigilator taps Admit on the first of three candidates who wait twice at once, and again where it stood once the first is admitted, and then presses Enter twice on the control that admits the second
- **THEN** the first and the second alone are admitted, each row stays where it was saying so, the focus goes after each admission to the name of the next who waits, and a screen reader is told who was admitted

### Requirement: A key on what the screen gave the focus
Where a second press could do what has no way back, or answer what nobody has read yet, the staff interface SHALL leave out Enter and the space bar for 0.5 seconds, and while held down since before, on what it has itself given the focus: the next who needs the invigilator, a dialog and what opened it, a heading, the next question to remove, and a choice without an undo. Any other key pressed there SHALL end that. What else has the focus, as the first of a menu, SHALL take a key at once.

#### Scenario: Enter pressed once more as the focus moves on
- **WHEN** an invigilator presses Enter on the control that admits the first of two candidates who wait, once more as the focus has come to the name of the second, and again more than 0.5 seconds later
- **THEN** the second press does nothing, and the third opens the page of the second candidate

#### Scenario: Dialog opened by a key pressed twice
- **WHEN** a staff member presses Enter twice on a control that asks for a confirmation
- **THEN** the dialog stays open and unanswered, and Enter pressed later presses the control that has the focus

#### Scenario: Removal by a key pressed twice
- **WHEN** an author presses Enter twice on the control that removes the first of three questions of a test
- **THEN** that question is removed, and the one whose control has the focus then is not

#### Scenario: Whole room opened by a key pressed twice
- **WHEN** an invigilator presses Enter twice at once on the control that opens what acts on the whole room
- **THEN** its entries are shown, with the focus on the first, which pauses everyone, and nobody is paused

#### Scenario: Menu gone through by keys pressed at once
- **WHEN** a staff member presses Enter twice at once on the control that opens a menu
- **THEN** the first entry of the menu is carried out

#### Scenario: Control reached by the Tab key
- **WHEN** a staff member presses the Tab key as a dialog opens, and Enter at once
- **THEN** the control that the Tab key reached is pressed

### Requirement: Times in the browser's time zone
The staff interface SHALL show every time, and take every time a staff member enters, in the time zone of the browser, SHALL name that time zone on each screen of a staff session, and SHALL send times to the API in UTC.

#### Scenario: Opening time entered in Jakarta
- **WHEN** an invigilator whose browser's time zone is `Asia/Jakarta` enters 2027-01-11 15:00 as an examination's `opens_at`
- **THEN** the request carries `2027-01-11T08:00:00Z`, and the page names the time zone `Asia/Jakarta`

### Requirement: Sign-in that is not accepted
When a sign-in is not accepted, the staff interface SHALL say that the values were not accepted and that sign-ins are refused for 15 minutes after repeated failures, and SHALL say nothing that tells one reason from another.

#### Scenario: Wrong password
- **WHEN** a staff member enters a wrong password
- **THEN** the sign-in screen shows that message, keeps the email address entered, and does not say which value was wrong

### Requirement: Enrolment that is confirmed twice
When a sign-in link is refused for a code sent again after one that got no answer, the staff interface SHALL say that the sign-in is ready, since the link ended with the enrolment that code confirmed.

#### Scenario: Enrolment whose answer is lost
- **WHEN** a staff member enters the code of their authenticator, the enrolment completes, its answer is lost, and they confirm the code again
- **THEN** the screen says that the sign-in is ready, and leads to it

### Requirement: Actions that cannot be undone are confirmed
Before it terminates an attempt, closes an examination, releases results, erases a candidate record, deletes an examination or content, deactivates a staff member, removes their name, or revokes a platform credential, the staff interface SHALL name what the action does and to what, and SHALL act only on a second, explicit choice, whose control names the action, and how many it concerns where that is known. An admission is carried out at once, since a candidate waits, and says that it is done.

#### Scenario: Releasing results
- **WHEN** an administrator chooses to release the results of an examination with 29 final results and 1 awaiting marking
- **THEN** the interface states that 29 results will be released, that 1 will not, and that they cannot be taken back, and releases only when the administrator confirms

#### Scenario: Removing the name of someone who left
- **WHEN** an administrator chooses to remove the name and the address of the deactivated staff member "Budi Santoso"
- **THEN** the interface names Budi Santoso, says that nothing brings the name and the address back and that Budi Santoso can never be activated again, and removes them only when the administrator confirms

### Requirement: Former staff members are told apart
Where the staff interface names a staff member whose name is removed, it SHALL call them a former staff member with the last 4 characters of their identifier, alike on every screen, and their own screen SHALL offer no change of them.

#### Scenario: Former staff member in the audit trail
- **WHEN** an administrator removes the name of a staff member and opens the audit trail of what they did
- **THEN** each record names the former staff member as the list of staff members does, and leads to a screen that offers what they did and nothing to change

### Requirement: An act is on what was shown
An admission or a release of several entries SHALL be of those its control counted as it was shown, and of none that came to be of them since. Pausing everyone, resuming everyone, and giving everyone time SHALL reach every open attempt of the room in view, or of every room, as it is carried out, and the staff interface SHALL then say how many it reached. A confirmation SHALL stay as it was asked, and SHALL carry out that and nothing else, when what the screen shows has changed meanwhile.

#### Scenario: Candidate who comes as everyone is admitted
- **WHEN** a third candidate enters an access code while the screen shows 2 who wait, and the invigilator presses "Admit all 2"
- **THEN** the 2 are admitted and the third waits

#### Scenario: Candidate who begins as everyone is paused
- **WHEN** a third candidate begins while the screen counts 2 who write, and the invigilator presses "Pause all 2" in a power cut
- **THEN** the 3 are paused, and the screen says that 3 are

#### Scenario: Result that becomes final while the release is asked about
- **WHEN** the interface asks whether to release 1 result, a marker's mark makes a second one final, and the administrator confirms
- **THEN** 1 result is released

#### Scenario: Examination closed while its close is asked about
- **WHEN** the interface asks whether to close an examination, and a colleague closes it
- **THEN** the question is still whether to close it, and its confirmation deletes nothing

#### Scenario: Test changed by two authors
- **WHEN** an author saves a change of a test of which a colleague has saved a version since
- **THEN** both versions are kept, and the interface says that the author's is the later of two

#### Scenario: Change returned to after a colleague's
- **WHEN** an author leaves the screen of version 1 of a test half changed, a colleague saves version 2, and the author returns and saves
- **THEN** the screen says that the change began from version 1, and then that the author's version 3 is the later of two

### Requirement: A colleague's change first
A change SHALL send what the staff member changed alone, on the resource as the screen read it (`specs/platform/api-conventions` "Changes made on what was read"). When it has been changed since, the staff interface SHALL say so in plain words and blame nobody, since it may have been the staff member's own change, SHALL show what was saved with what the staff member entered kept in its place, and SHALL save once the staff member asks again.

#### Scenario: Settings changed by two people
- **WHEN** a staff member changes what candidates see in the settings of an examination, a colleague changes its title, and the staff member saves
- **THEN** the interface says that the examination was changed meanwhile, and shows the colleague's title with what the staff member chose; once the staff member saves again, the examination has both

#### Scenario: Role taken away meanwhile
- **WHEN** an administrator changes the name of a staff member on a screen opened before a colleague took a role from them, and saves
- **THEN** the interface says that the staff member was changed meanwhile, and shows the new name with the roles left by the colleague; once saved again, the staff member has the new name, and not the role

### Requirement: What was entered is kept
What a staff member entered and has not sent of a test, of an examination or its settings, of a mark and its comment, of an incident, and of a correction SHALL be there when they return to its screen, for as long as the page is open. The browser SHALL ask before a page that alone holds any is closed, and the staff interface before its staff member signs out.

#### Scenario: Comment half written
- **WHEN** a marker leaves a response with a comment half written, by the browser's back button, and returns to it
- **THEN** the mark and the comment are there, in view

#### Scenario: Signing out with something half entered
- **WHEN** an administrator who has chosen the test of a new examination, and not created it, chooses to sign out
- **THEN** the interface says that something is not saved, and signs out only once that is confirmed

### Requirement: What is saved is what was entered
While a question, a passage, a question set, a test, pasted questions, the settings or cohort scores of an examination, a mark, a correction, or a score for a CAT engine are being saved, their fields SHALL take no entry, and what was entered SHALL be there again where the saving is refused. The interface SHALL NOT save or preview a question or a passage while a file chosen for it is still being stored.

#### Scenario: Typing while a question is saved
- **WHEN** an author saves a question over a slow network, and goes on typing in its explanation before the answer comes
- **THEN** the explanation takes nothing more, and the interface says that the question is being saved

#### Scenario: Settings saved over a slow connection
- **WHEN** a staff member presses Enter in the title of an examination's settings, and the platform is too busy to save them
- **THEN** the fields take nothing until it answers, what was entered is there again, and the button that saves it has the focus

#### Scenario: Mark recorded over a slow connection
- **WHEN** a marker records a mark with the Enter key, goes on typing before the answer comes, and the platform is too busy to record it
- **THEN** the mark is as it was sent, and the button that records it has the focus

#### Scenario: Returned to while it is saved
- **WHEN** an author leaves the screen of a question that is being saved over a slow network, returns to it, and presses the button that saves it
- **THEN** the question takes no entry, is saved once, and is shown once it is saved

#### Scenario: Saved before its picture has come
- **WHEN** an author chooses a picture for the text of a question, and presses the button that saves it before the picture is stored
- **THEN** the question is not saved, and can be once its text shows the picture

#### Scenario: Writing goes on while a picture is stored
- **WHEN** an author chooses a picture for the text of a question, and writes an option before the picture is stored
- **THEN** the picture comes into the text, and what the author types goes on into the option

### Requirement: Saved once though the answer is lost
Where the answer to the saving of a question, a passage, a question set, a test, or a new examination is lost, the interface SHALL keep with what was entered what it sent, for as long and in the same place, and within the kernel's idempotency window SHALL first learn at the next press what became of it. What it stored SHALL then be changed, and not stored a second time.

#### Scenario: Answer to a save lost, and the page opened again
- **WHEN** a new question is stored, its answer is lost, and the author closes the browser, opens the question again, corrects an option, and saves it
- **THEN** the item bank holds one question, whose latest version has the option corrected

#### Scenario: Examination created, and the answer lost
- **WHEN** a new examination is created, its answer is lost, and the staff member corrects its title and presses the button again
- **THEN** there is one examination, and it has the corrected title

#### Scenario: Settings saved, and the answer lost
- **WHEN** the changed title of an examination is saved, its answer is lost, and the staff member presses the button again
- **THEN** the interface says that the settings are saved, and does not say that they were changed meanwhile

#### Scenario: Settings changed again after a lost answer
- **WHEN** the changed title of an examination is saved, its answer is lost, and the staff member changes the title once more and saves
- **THEN** the interface says that the examination was changed meanwhile, names no one as having done it, keeps the title just entered, and saves it once the staff member saves again

### Requirement: Question set cut off
Where the kernel holds a version of a question set of which the assessment platform kept no record, the page of that version SHALL say that no test can hold it, and SHALL offer a staff member with `content:write` to change the set again if it is the latest.

#### Scenario: Question set whose last change was cut off
- **WHEN** a staff member with `content:write` opens a question set whose latest version the kernel stored and the assessment platform did not record
- **THEN** the page says that no test can hold this version, and offers to change the set again

### Requirement: Drafts of two tabs
What is entered in one tab SHALL NOT be written over or deleted by another. The browser SHALL keep the draft of one tab for each screen, and SHALL ask before another tab that holds one is closed.

#### Scenario: Two tabs with a new question each
- **WHEN** an author writes a new question in one tab and another in a second, and saves the first
- **THEN** the second question is still in its tab, and the browser asks before that tab is closed

### Requirement: Lines that read the same
Where two options, choices, or words of a bank read the same, the interface SHALL say so beside the later one, or beside the pasted question, before it is saved, since candidates cannot tell which of them counts. It SHALL save them if asked to.

#### Scenario: Two options that read the same
- **WHEN** an author writes "Mars" as the first and as the third option of a question
- **THEN** the interface says beside the third that it reads the same as the first, and saves the question if asked to

### Requirement: Long entries outlive the browser
What a staff member entered and has not sent of a new question, a new passage, a new question set, questions being pasted, a new test, and of a mark and its comment, which take long, SHALL also be there after the browser was closed or killed, unless somebody has signed out or another staff member has signed in since, either of which SHALL delete it from the browser. The same holds for the list of pasted questions that lost something. Nothing else entered SHALL be stored in the browser.

#### Scenario: Browser killed half-way
- **WHEN** a marker's browser is killed while a comment is half written, and they open the response again in it
- **THEN** the mark and the comment are there

#### Scenario: Another staff member at the same computer
- **WHEN** a marker closes the browser with a comment half written, and another marker signs in there
- **THEN** the interface shows them nothing of it, and the browser holds it no longer

#### Scenario: Question half written
- **WHEN** an author's browser is killed while the third option of a new question is being typed, and they choose to write a question again in it
- **THEN** the text, the options, the pictures, and the right one marked are there, with a way to begin anew

#### Scenario: Change of a question
- **WHEN** an author closes the browser while changing a question that is saved, and opens it again
- **THEN** the interface shows the version saved last, since a colleague may have changed it since

### Requirement: What is said is so
The staff interface SHALL say that something was done only once the assessment platform has answered that it was, and SHALL give a reason only where the answer gives it. Each press of a row's control SHALL be carried out or be seen not to be, also while an earlier one awaits its answer. An answer that comes once the staff member has gone to another screen SHALL leave them there.

#### Scenario: Refused once let in
- **WHEN** an invigilator refuses a candidate who was admitted since the screen was read, by a colleague or in another tab
- **THEN** the interface says that the candidate is not waiting any more, and not that they have to enter their code again

#### Scenario: Connection lost after a mark
- **WHEN** a marker's mark is recorded, and the request for the next response gets no answer
- **THEN** the interface says that the mark is recorded, and does not say that nothing more is to be marked

#### Scenario: Answer that comes late
- **WHEN** a staff member creates a group, the answer takes long, and they go to the candidates meanwhile
- **THEN** the group is created and the candidates stay on the screen

#### Scenario: Candidates added in quick succession
- **WHEN** an invigilator presses the buttons that add three candidates, each before the one before has been answered
- **THEN** the three are entered

### Requirement: Results are read by a person
The result of an attempt SHALL show each question as the candidate was asked it, with the answer they gave, what it earned of the greatest score where one is declared, and, where a person marked it, the marks. A question SHALL be named by its number in the test, or by its title in a test that may give each candidate its questions in an order of its own, wherever the staff interface names one; its identifiers SHALL be shown only where a score is traced.

#### Scenario: Parent who asks about a score
- **WHEN** an administrator opens the result of a candidate whose essay, the third question, was marked 4 of 5
- **THEN** "Question 3" stands with the essay's question, the candidate's text, and the score 4 of 5, without the item's key

### Requirement: Sections cut short are said
Where a CAT engine's failure cut a section of an attempt short, the staff interface SHALL say so in each list of results and on the result of the attempt, which SHALL name the section and say that the score counts only the questions given until then.

#### Scenario: Section cut short
- **WHEN** an administrator opens the results of an examination, one of whose candidates lost the section "Planets" to a failure of its CAT engine, and then that candidate's result
- **THEN** the candidate's row says that it was cut short, no other row does, and the result names "Planets"

### Requirement: Scores a rescoring left are said
Where a rescoring left the score of a question as it was (`specs/platform/results` "Scores a rescoring left"), the result of the attempt SHALL say, with the question, which version it was not scored with and why, and what can be done, and SHALL lead a staff member with `results:write` to rescoring the examination with another version of that question.

#### Scenario: Rescoring that left a score
- **WHEN** an administrator opens the result of a candidate who tried a question twice, in an examination that was then rescored with version 2 of it
- **THEN** the result says with the question that version 2 did not score it, since they tried it more than once, and leads to rescoring with another version of it

#### Scenario: Rescoring with a version that shows other numbers
- **WHEN** an administrator opens the result of a candidate to whom version 2 of a question would have shown other numbers, in an examination that was then rescored with it
- **THEN** the result says so with the question, and that a version showing the same numbers can score it

### Requirement: Results with a score a rescoring left are found
The results of an examination SHALL say in how many of them a rescoring left a score (`specs/platform/results` "Results with a score a rescoring left"), also when the assessment platform learns of it only after the rescoring was seen to end, and SHALL lead to those alone. Each list of results SHALL say so of the attempt.

#### Scenario: Results that kept a score
- **WHEN** a rescoring left the score of one of two candidates, and an administrator opens the results of the examination and chooses those that kept a score
- **THEN** the results say that 1 kept a score, the row of that candidate alone says so, and it alone is shown once chosen

### Requirement: Terminated attempts are said
Each list of results SHALL say of an attempt that a request terminated that it was ended for misconduct, which is why its entry has no rank (`specs/platform/results` "No rank of a terminated attempt") and no score report.

#### Scenario: Attempt ended for misconduct
- **WHEN** an administrator opens the results of an examination that ranks, in which an invigilator terminated the attempt of one of two candidates
- **THEN** the row of that candidate says that their attempt was ended for misconduct and names no rank, and the row of the other names their rank alone

### Requirement: How a result came about
The result of an attempt SHALL say how it came about, in order of time: when the attempt was completed, who gave each mark and who corrected it, with the reason, when it was rescored, and who released it; and SHALL lead a staff member with `invigilation:read` to what happened while the candidate wrote.

#### Scenario: Parent who asks who decided
- **WHEN** an administrator opens how a result came about, whose essay a marker marked 4 and a colleague corrected to 5, and which is released
- **THEN** the marker stands with the mark 4, and the colleague after them with the score 5 and the reason, and who released it, each with the time

### Requirement: Breaks in the record and the report shown
The record of an entry SHALL call the start and the end of a break by that name, and not a pause, and the report of an examination SHALL show each break with when it started, when it ended, and whether the candidate, the assessment platform by itself, or a staff member ended it.

#### Scenario: Breaks read afterwards
- **WHEN** staff open the report of an examination in which one break was ended by its candidate, one by the limit, and one by an invigilator
- **THEN** the report says of each when it ended and which of the three ended it

### Requirement: Results downloaded as QTI
The results of an examination SHALL offer their download as a table and, behind "More", as QTI documents for another system, and SHALL say of the second that it holds each candidate's answers and no name.

#### Scenario: Download chosen
- **WHEN** an administrator opens "More" on the results of an examination
- **THEN** the download as QTI documents is offered with the number of results it holds

### Requirement: The audit trail is shown first
The screen of the audit trail SHALL open on the records of the day, and SHALL show them before anything else is chosen. It SHALL limit them to an actor, to an action, and to a first and a last day, at once as each is chosen.

#### Scenario: Audit trail of the day
- **WHEN** an administrator opens the audit trail in a window of 1280 by 720 CSS pixels, and on a phone
- **THEN** the first records of the day are in view without scrolling

### Requirement: Who changed one thing is found from that thing
The screens of an examination, a candidate record, and a staff member SHALL lead a staff member with `audit:read` to the audit records of that resource alone, and no other staff member. The screen of these records SHALL name the resource, and SHALL lead to the whole audit trail.

#### Scenario: Examination changed by a colleague
- **WHEN** an administrator opens an examination whose title a colleague changed, and chooses "Who changed this"
- **THEN** the audit trail is headed by the examination's title and shows its records alone, the colleague's change among them, and one press shows every record of the organisation

### Requirement: Questions asked for as they are looked at
The staff interface SHALL ask for a question, a passage, or the document of one only when a staff member opens it, and for a question of a result only once it is within one height of the window of what the screen shows, so that the audit trail names the questions that were looked at (`specs/platform/audit` "Reading of questions recorded").

#### Scenario: Result of many questions opened
- **WHEN** an administrator opens the result of an attempt of 40 questions, and later scrolls to the last
- **THEN** the staff interface asks for the first question at once, and for the last once the administrator has scrolled to it

### Requirement: Deletions by a retention are foreseen
Where closed examinations have a retention, the page of a closed examination SHALL say the day it is deleted, and the settings SHALL name the first to be deleted, with the day, and how many more follow within a day. Beside the retention, given or not, the settings SHALL say that the results and the candidates left in no other examination and no group go for good, and that results still needed are downloaded before.

#### Scenario: Retention about to be given
- **WHEN** an administrator opens the settings of closed examinations in an organisation that keeps them
- **THEN** the screen says what a deletion takes with it for good, and to download the results before, above the button that gives a retention

#### Scenario: Retention shortened
- **WHEN** an administrator shortens the retention to 365 days on 1 March 2027, with 3 examinations closed more than 365 days before, "Planets 2024" the first of them
- **THEN** the screen says that "Planets 2024" is deleted on 8 March 2027, and 2 more within a day, and one press keeps them all

#### Scenario: Page of a closed examination
- **WHEN** a staff member with the role "Results" opens an examination that closed on 1 March 2027, in an organisation whose retention is 90 days
- **THEN** its page says that it is deleted on 30 May 2027

### Requirement: Actions are taken back where the API takes them back
The staff interface SHALL carry out an action that another operation of the API undoes, as resuming undoes suspending, but a deactivation and what "Result withdrawn after the close" states, at once and without asking, and SHALL then offer to take it back. It SHALL offer this for no other action, and on no screen but the one that did it, and SHALL hold no action back to make it seem so.

#### Scenario: One suspended before everyone
- **WHEN** an invigilator suspends every attempt of an examination of which one was suspended before
- **THEN** the interface offers no control that takes it back, since resuming every attempt would resume that one too

#### Scenario: Everyone suspended by mistake
- **WHEN** an invigilator suspends every attempt of an examination, and then takes it back with the control the interface offers
- **THEN** the attempts are suspended by the first press and resumed by the second, and an admission offers no such control

#### Scenario: Candidate withdrawn by mistake
- **WHEN** an invigilator withdraws a candidate from a published examination, and then takes it back with the control the interface offers
- **THEN** the candidate is entered again, and the interface says that their access code works again

#### Scenario: Candidate taken off a draft by mistake
- **WHEN** an invigilator removes a candidate from a draft, and then takes it back with the control the interface offers
- **THEN** the candidate is entered again, in the same room, with the same additional time and context

#### Scenario: Second press of two
- **WHEN** an invigilator taps twice on the button that removes the first of 3 candidates from a draft
- **THEN** that candidate is removed, and the one whose row comes in its place is not

### Requirement: Result withdrawn after the close
The result of an attempt of a closed examination SHALL offer who may release results to withdraw the candidate, and SHALL then say that they are withdrawn, since when, by whom, and why, and offer the way back. Each SHALL ask for a reason, and say who reads it and what follows for the candidate's result, score report, and rank, for the ranks of the others, and for the cohort scores.

#### Scenario: Result withdrawn and given back
- **WHEN** an administrator opens a released result of a closed examination, chooses to withdraw the candidate, writes the reason, and confirms, and later chooses the way back with another reason
- **THEN** the result says first that the candidate is withdrawn, with the reason and the administrator's name, and at the end no longer, and its history lists both with their reasons

#### Scenario: Withdrawn candidate in the list of results
- **WHEN** an administrator opens the results of an examination, one of whose entries was withdrawn after the close
- **THEN** the row of that candidate says that they are withdrawn, and gives them no rank

#### Scenario: Cohort scores after a withdrawal
- **WHEN** an administrator opens the cohort scores of a closed examination
- **THEN** the screen says that withdrawn candidates are left out from the next computation on, beside the control that computes the scores again

### Requirement: Offer to take back gives way
The notice that offers to take an action back SHALL go after 6 seconds, and sooner once the next action has an answer of its own on the screen, so that no two answers stand at once.

#### Scenario: Refusal after a removal
- **WHEN** an author removes a question from a test and presses "Create test" 2 seconds later, while the test lacks a title
- **THEN** the notice is gone, and the refusal beside the title is seen whole on a screen 320 CSS pixels wide

### Requirement: Marks by keys
A marker SHALL be able to give a response each whole mark of a range of at most 11 of them, and to record it, with a key each, which the screen shows, and with a pointer alike, and SHALL enter a mark of any other range in a field. The next response SHALL then be shown without another press. A key SHALL do nothing while a text is typed, and the staff member SHALL be able to turn the keys off, as WCAG 2.2 success criterion 2.1.4 Character Key Shortcuts requires.

#### Scenario: Marks by keys
- **WHEN** a marker presses 5 and then Enter on a response whose marks go from 0 to 5
- **THEN** the mark 5 is recorded and the next response is shown, and the same keys pressed in the comment's field write in it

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

### Requirement: Secrets are shown once
The staff interface SHALL show an invitation link, a reset link, and a platform credential's secret when it is issued, with a control that copies it and the statement that it will not be shown again, and SHALL keep none of them after the staff member leaves that screen.

#### Scenario: Platform credential issued
- **WHEN** an administrator issues a platform credential, copies its secret, and returns to the list of platform credentials
- **THEN** the list shows its name and scopes, and no screen shows the secret

### Requirement: File of invitation links
After an import of staff members, the staff interface SHALL save the file of their invitation links to the staff member's computer, SHALL say how many staff members it holds, that each link works once and until when, and that the file is not given again, and SHALL offer to save it once more until they leave that screen. An import that gives no link SHALL save no file, and say so.

#### Scenario: Staff members imported
- **WHEN** an administrator imports a file of 3 staff members, saves the links once more, and leaves the screen and returns
- **THEN** the file is saved twice, the interface says that it holds the links of 3 staff members, and the screen returned to offers none

### Requirement: Refusals are shown where they apply
When the API refuses a request, the staff interface SHALL keep what the staff member entered and SHALL show each reason beside the field it names, or at the head of the form when it names none. The long forms of a question, a passage, a question set, and a test SHALL show the latter beside the button that saves. A problem of one field alone, such as a number that another candidate has, SHALL stand beside that field, which takes the focus.

#### Scenario: Question refused as a whole
- **WHEN** an author saves a question of many options while the platform is out of reach
- **THEN** the reason stands beside the button pressed, and the question is as it was entered

#### Scenario: Invalid window
- **WHEN** an invigilator saves an examination whose `closes_at` precedes its `opens_at`
- **THEN** the form keeps every value entered and shows the reason beside the closing time

#### Scenario: Value another has
- **WHEN** an administrator gives a group, a candidate, or a staff member the name, the number, or the email address that another has
- **THEN** the field is marked invalid, says so, and has the focus, and a screen reader says why, also where the focus was in the field already

#### Scenario: Group of another room's candidates
- **WHEN** an invigilator assigned to one room enters a group that holds a candidate of another, on the screen of an examination's candidates or as the examination is created
- **THEN** the interface says that nobody of the group is entered, since some of its candidates are in rooms the invigilator is not assigned to, and to ask an administrator to enter it

#### Scenario: Refused package
- **WHEN** an author imports a package the kernel refuses with 3 diagnostics
- **THEN** the interface lists the 3 diagnostics, each with its file, line, and column

### Requirement: Refusal in a list
When a press in a row of a list is refused, the staff interface SHALL say why where the staff member sees it without scrolling, however long the list is, and SHALL leave the list where it was scrolled to.

#### Scenario: Row far down a list
- **WHEN** an invigilator withdraws the 60th candidate of an examination while the connection is lost
- **THEN** the screen says that there is no connection, in view of the button pressed

### Requirement: A wait and a failure are said
When what a screen shows has not come after a second, the staff interface SHALL say that it is loading, in the same words on every screen, and to a screen reader as well. When it does not come, the staff interface SHALL say so and SHALL offer a control that asks for it again. It SHALL say that there is no connection only where no answer came.

#### Scenario: Too many requests of one address
- **WHEN** a staff member opens the staff interface, or presses a button, while the proxy in front of the assessment platform answers 429, without a problem, to the requests of their address
- **THEN** the interface says that too many requests come from this network, and to try again in a minute

#### Scenario: Slow or lost connection
- **WHEN** a marker opens a response, the assessment platform does not answer for a while, and the connection is then lost
- **THEN** the screen says that it is loading, then that there is no connection, and shows the response once the marker tries again with the connection back

#### Scenario: Connection lost while a screen follows
- **WHEN** the connection is lost while the invigilation screen, or the list of examinations, is shown
- **THEN** the screen says it once, however many lists it reads, and keeps what it read last

### Requirement: Reads sent again
A read that the assessment platform refuses with 503 and `Retry-After` SHALL be sent again after that time without anyone asking, while the screen says that it is loading, and SHALL be said to have failed once 30 seconds would pass since it was first sent. A change SHALL NOT be sent again without the staff member asking.

#### Scenario: Results while others are read
- **WHEN** a staff member opens the results of an examination, and the assessment platform refuses the first read with 503 and `Retry-After: 10`
- **THEN** the screen says that it is loading, and shows the results 10 seconds later, with nothing pressed

#### Scenario: Results refused for long
- **WHEN** a staff member opens the results of an examination, and each read of them is refused after 10 seconds with 503 and `Retry-After: 10`
- **THEN** the screen says after 30 seconds that they were not read, and offers to try again

### Requirement: Rows of what is asked for
While a list that is limited in another way is awaited, by words, a topic, a room, or a choice, the staff interface SHALL let nothing be done with the rows of the one before, alone or together, and SHALL show that others are awaited. It SHALL say of a list that it is empty only once that list is read, and SHALL show no row of the one before where the list is refused.

#### Scenario: Topic chosen on a slow connection
- **WHEN** a teacher who adds questions to a test chooses the topic "Planets", and the answer takes 2 seconds
- **THEN** the questions shown before are dimmed and cannot be added, one by one or all together, the screen says after a second that it is loading, and the questions of "Planets" can be added once they come

### Requirement: Who reads a marker's comment
The screen of a taken response SHALL say beside the comment's field, before anything is written in it, whether the candidate may read the comment with their result, as the response says it.

#### Scenario: Comment the candidate may read
- **WHEN** a marker takes a response of an examination whose candidates read the comments of their markers, and opens the comment
- **THEN** the field says that the candidate may read it with their result, and a screen reader reads this with the field's name

#### Scenario: Comment no result shows
- **WHEN** a marker takes a response of an examination whose candidates do not read them, and opens the comment
- **THEN** the field says that the candidate reads it only if they ask for their data

### Requirement: Marking guide
Where the staff interface shows an answer in its item, it SHALL set each rubric block that the item does not show to a candidate apart from the question and the answer, under a name of its own.

#### Scenario: Rubric beside an answer
- **WHEN** a marker takes a response of an essay whose rubric block, for scorers alone, follows the answer
- **THEN** the rubric stands on a surface of its own under "Marking guide", and one that candidates read too stands as they read it

### Requirement: Unscanned files are said to be so
Where a staff member can save files a candidate gave, the staff interface SHALL say once before them that the files are not checked for viruses, and that the protection of the staff member's computer has to do it.

#### Scenario: Uploaded drawing marked
- **WHEN** a marker opens a response that holds an uploaded drawing
- **THEN** they read before the control that saves it that candidates' files are not checked for viruses

#### Scenario: Result without a file
- **WHEN** an administrator opens the result of a candidate who uploaded nothing
- **THEN** nothing is said of viruses

### Requirement: Lists that are empty or not read
Where a list is not read, the staff interface SHALL say why, and SHALL state nothing that only the whole list tells, such as that nothing needs the staff member or that nobody is assigned. It SHALL say that no name or number matches only of a search.

#### Scenario: List of examinations that is not read
- **WHEN** a staff member opens their examinations while the assessment platform refuses the lists, or an examination with rooms while it refuses the staff
- **THEN** the first says once why it is refused and not that nothing needs them, and the second names no room as without staff

#### Scenario: Nobody stands so
- **WHEN** an invigilator shows those absent of an examination in which nobody is, and then searches for "Ani", whom it does not hold
- **THEN** the list says that nobody is there, and then that nobody has this name or number

#### Scenario: List read in part
- **WHEN** the second page of a list is refused, and the staff member asks for the list again
- **THEN** the entries of the first page stay, and nothing is stated that only the whole list tells until the whole list is read

### Requirement: Ended staff session
When a request is refused because the staff session has ended, the staff interface SHALL ask the staff member to sign in again and SHALL then return them to the screen they were on, with what they had entered.

#### Scenario: Session ended while marking
- **WHEN** a marker's staff session ends while a taken response is open, and the marker signs in again within its reservation
- **THEN** the interface shows that response again

#### Scenario: Connection lost while signing in again
- **WHEN** a staff member whose staff session ended in the middle of a form signs in again, and the connection is lost before the interface has read who signed in
- **THEN** the interface offers to try again, and then shows the form as it was

### Requirement: Conformance to WCAG 2.2 level AA
Every screen of the staff interface SHALL conform to WCAG 2.2 level AA.

#### Scenario: Automated check of every screen
- **WHEN** the accessibility check runs on each screen of the staff interface, in the light, dark, and high-contrast variants of the default theme
- **THEN** it reports no violation of a WCAG 2.2 level A or AA rule

### Requirement: Keyboard and screen reader operation
Every operation of the staff interface SHALL be performable with a keyboard alone, and every control, state, and change of state SHALL be announced by a screen reader. What opens or is answered late SHALL leave the focus with a staff member who has moved it meanwhile. What stays in place as the page scrolls SHALL cover no control that has the focus.

#### Scenario: Minutes typed as the choices open
- **WHEN** an invigilator opens the choice of more time and is at the field of other minutes, by the keyboard, before the browser has told the interface that the choice is open
- **THEN** the focus stays at the field, and the key that gives these minutes gives no others

#### Scenario: Focus on a phone
- **WHEN** a staff member moves with the Tab key through a list longer than the screen, on one so narrow that the areas are a bar at its end
- **THEN** each control that takes the focus stands above the bar

#### Scenario: Admission by keyboard
- **WHEN** an invigilator using only a keyboard and a screen reader opens the invigilation screen while one entry waits
- **THEN** the screen reader announces the waiting candidate's name and reference, and the invigilator admits the entry without a pointer

### Requirement: Controls apart
No control of the staff interface SHALL lie over a part of another, in a viewport 320 CSS pixels wide as on a wider one. What has no room beside the others SHALL stand on a line of its own.

#### Scenario: Three things to do with a candidate on a phone
- **WHEN** staff open the candidates of a draft examination in a viewport 320 CSS pixels wide
- **THEN** the room, what items read, and the withdrawal of each are buttons of which none covers another

### Requirement: Minimum width
Every screen of the staff interface SHALL need no horizontal scrolling of the page in a viewport 320 CSS pixels wide, also with its text enlarged to 200%; on one narrower than 640, a table of data SHALL show the values of each row under one another, each beside its column's name. On a wider one a table that is wider still SHALL scroll within its own region, and SHALL break no short value over two lines.

#### Scenario: Results on a phone
- **WHEN** an administrator opens the results of an examination in a viewport 320 CSS pixels wide
- **THEN** each candidate stands with their score in view, and neither the page nor a part of it scrolls horizontally

#### Scenario: Text enlarged on a phone
- **WHEN** staff open any screen in a viewport 320 CSS pixels wide with the text of their browser at 200%
- **THEN** the page does not scroll horizontally, and a date and time shows every digit of its parts

#### Scenario: Table on a phone
- **WHEN** an invigilator opens the report of an examination in a viewport 320 CSS pixels wide
- **THEN** each candidate's number, name, room, state, start, and end stand under one another, each beside what it is, and nothing lies out of view

#### Scenario: Long name on a phone
- **WHEN** a staff member opens the record of "Citra Kusumawardhani Suryaningrat Hadiwinoto" in Indonesian in a viewport 320 CSS pixels wide
- **THEN** no word of the name breaks, and what can be done stands under it

### Requirement: Confirmation where it is asked for
When the assessment platform asks who a staff member is ("Confirming who one is" of `specs/platform/staff`), the staff interface SHALL ask for their password and code over the page they are on, naming what they are about to do, SHALL keep everything they entered, and SHALL carry the action out once they confirm. Leaving the question SHALL do nothing else.

#### Scenario: Colleague entered before the question
- **WHEN** an administrator who signed in an hour ago fills in a new staff member and creates them, by the keyboard alone, and confirms with their password and code
- **THEN** the staff member is created as entered and their invitation link is shown, without a second press

#### Scenario: Question left
- **WHEN** an administrator is asked to confirm a reset and presses Escape
- **THEN** no sign-in is reset, and the focus is on the button that asked for it

### Requirement: Own staff sessions shown
The staff interface SHALL show a staff member, beside their password, each of their staff sessions with the browser and system, its start, and its last request, saying which is this one, and SHALL offer to end each other one and all others at once.

#### Scenario: Others ended at once
- **WHEN** a staff member with three staff sessions ends all others
- **THEN** the page lists the one in use alone, and says that two were ended

### Requirement: Localisation
The staff interface SHALL take every interface string from a locale, SHALL provide English and Indonesian locales, and SHALL use the locale the staff member chose, which it keeps with the staff member, and otherwise the first language of the browser for which a locale exists, and otherwise English.

#### Scenario: Staff member's choice
- **WHEN** a staff member whose browser prefers English chooses Indonesian and signs in a week later on another computer
- **THEN** every interface string is shown in Indonesian

#### Scenario: Browser language without a locale
- **WHEN** a staff member who has made no choice signs in with a browser that prefers Japanese
- **THEN** every interface string is shown in English

### Requirement: Design tokens and gallery
Every control of the staff interface SHALL take its colours, fonts, spacing, sizes, radii, and durations from the design tokens and themes of `specs/player/design-system`, and SHALL appear in the component gallery with its documentation and each of its states. Every screen SHALL be compared with a picture of each state in which it looks otherwise, on a wide and a narrow screen.

#### Scenario: Variant changed
- **WHEN** the dark variant of the default theme is applied to the staff interface
- **THEN** every control takes the dark variant's colours, and the gallery shows each control in the light, dark, and high-contrast variants

#### Scenario: Screen changed
- **WHEN** a change moves, cuts, or leaves out something of a screen in a state it can be in, such as empty, refused, or shown to an invigilator, 1,280 or 320 CSS pixels wide
- **THEN** the test of that screen fails, and shows the picture before and after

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

### Requirement: Code loaded when it is first shown
The staff interface SHALL load the code of an area, of the player for a preview and for a response to mark, of the screen of a sign-in link, and of a QR code, and its strings of a language, when each is first shown, the player with the strings of its elements, and SHALL hold no string of a language it does not offer. When a screen's code or the strings do not load, it SHALL say so in the language of the interface, with a control that loads the page again.

#### Scenario: First screen of a staff member
- **WHEN** an administrator opens their own account in English, and then the item bank
- **THEN** the first screen downloads the English strings, and no Indonesian ones, no code of the player, and no code of an area; the item bank's code is downloaded as its link is pointed at or it is opened, and its heading takes the focus

#### Scenario: Area that does not load
- **WHEN** a staff member opens an area whose code cannot be downloaded, and loads the page again once it can
- **THEN** the interface says in its place that the page could not be loaded, announced by a screen reader, and shows the area after the control is pressed

### Requirement: Part of a screen whose code is awaited
While the code of a part of a screen loads, the staff interface SHALL leave the rest of the screen in its place, and SHALL say in the place of that part alone when it does not load.

#### Scenario: Question read before the player
- **WHEN** an author opens a question, which is read before the code that shows it has come
- **THEN** its heading and the link that changes it stay on the page, and the question joins them

### Requirement: Screens shown once their code has come
The staff interface SHALL begin to load the code of a screen as a pointer comes onto a link to it or the focus does, and that of a response to mark as it is taken, and SHALL show the first screen of a page once its code has come, so that a screen whose code has come is shown at once, and not after the 300 ms with which React reveals a part it waited for.

#### Scenario: Area opened once its link is neared
- **WHEN** a staff member focuses the link to the candidates area, and presses it once its code has come
- **THEN** the candidates screen is shown within 100 ms of the press, and a staff member's first screen as soon as it is read

#### Scenario: Link neared without a connection
- **WHEN** a pointer passes over the link to the candidates area while the connection is lost, and an invigilator presses it once the connection is back
- **THEN** the candidates screen is shown, and nothing entered elsewhere is lost

### Requirement: Code of the editor
The staff interface SHALL load the code of the text editor when a question, a passage, or the instructions of a test are first written, that of the formula editor when a formula is first opened, and that of each kind beyond the first six when it is first chosen, each with its words in one language. None of it, and no word that the item bank alone uses, SHALL be loaded before the item bank is opened.

#### Scenario: Formula never opened
- **WHEN** an author writes and saves a question without a formula
- **THEN** no code of the formula editor is downloaded

#### Scenario: Examination opened
- **WHEN** an invigilator signs in and opens an examination
- **THEN** no code of the item bank or of its editor is downloaded, and no word that only their screens show

### Requirement: First load of the staff interface
The files the page of the staff interface loads before any area is opened, its scripts with the strings of one language and its stylesheet, SHALL be at most 79.3 kB compressed with Brotli.

#### Scenario: First load of the staff interface
- **WHEN** the staff interface is built
- **THEN** the scripts and the stylesheet its page loads before an area is opened, in the language whose strings are the longer, are at most 79,300 bytes compressed with Brotli

### Requirement: Name of the area of questions
The area of the item bank SHALL be named "Questions" in English and "Soal" in Indonesian, and its link, the heading of its page, the title of the page, and every link back to it SHALL have that name. The page SHALL list questions first, then passages, question sets, and tests, and a screen of the staff interface SHALL say "item bank" nowhere.

#### Scenario: Way back
- **WHEN** an author whose interface is in Indonesian opens a question and follows the link back
- **THEN** the link, the heading of the page it leads to, and the area marked in the navigation all read "Soal"

### Requirement: First question of an organisation
An empty item bank SHALL offer writing a question first, and pasting questions, writing a passage, and importing a package beside it. From there an author SHALL reach a saved question by stating its text, its options, and the right one alone, and from the saved question a new test that holds it.

#### Scenario: From an empty item bank to an examination
- **WHEN** an administrator of a new organisation writes a question of four options, previews it, saves it, puts it in a new test, and publishes an examination of that test
- **THEN** each step is offered on the screen the one before it ends on, and a candidate answers the question

### Requirement: First examination of an organisation
While an organisation has no examination, its list SHALL say what the first one lacks, a test or candidates, and SHALL lead to it: an author who has no test to the two ways to a new one, with importing one beside it, and anyone else to an author.

#### Scenario: Examinations of a new organisation
- **WHEN** an administrator of an organisation without a test opens the examinations
- **THEN** the page says that an examination needs a test, "New test" leads to the choice between a template and an empty test, and "Import a test" stands beside it

### Requirement: Words of the editor
The screens on which questions and passages are written SHALL use none of the words QTI, item, interaction, stimulus, response, outcome, identifier, and rubric, and SHALL say of each setting that has a default what the default does.

#### Scenario: Question with nothing opened
- **WHEN** an author opens the screen of a new question
- **THEN** it shows the kind "Multiple choice, one answer", the question, four options, and 1 point, and says that wrong answers cost nothing

### Requirement: Numbers that may be thousands
The interface SHALL read a point and a comma in a number as the mark before its decimals. It SHALL say what a right answer counts as where that may have been meant as thousands, and SHALL NOT take points, a mark, or a score with more than 2 decimals, but for a value of a CAT engine whose range holds no thousand.

#### Scenario: Right answer that may be thousands
- **WHEN** an author enters `1.500` as the right number of a question
- **THEN** the interface says that it counts as 1.5, and how 1500 is written

#### Scenario: Mean of a thousand
- **WHEN** a staff member enters `1.000` as the mean of a cohort score and saves it
- **THEN** the cohort scores stay as they were, and the field says how a thousand is written

#### Scenario: Mark of a thousand
- **WHEN** a marker enters `1.000` as the mark of an essay of 1000 points and records it
- **THEN** no mark is recorded, and the field says how a thousand is written

#### Scenario: Ability with 3 decimals
- **WHEN** a staff member gives an ability from -4 to 4, which a CAT engine left out, the value `-1,234`
- **THEN** the result has the ability -1.234

### Requirement: Kind changed while writing
When an author changes the kind of a new question, the interface SHALL keep what the two kinds share, and SHALL bring back the rest when the author returns to the first kind before saving.

#### Scenario: To an essay and back
- **WHEN** an author who has written a text and four options changes the kind to an essay, and back
- **THEN** the text was kept throughout, and the four options are there again

### Requirement: More kinds of question
The choice of a kind SHALL offer the six kinds of "Questions answered by choosing" and "Questions answered by typing or speaking" of `specs/platform/questions` first, and the others behind one step that shows each by a name in plain words, one line of what candidates do, and a drawing.

#### Scenario: Author who needs none of them
- **WHEN** an author opens the kinds of a new question
- **THEN** six kinds are listed, and "More kinds" after them

#### Scenario: Gaps in a text
- **WHEN** an author chooses "More kinds" and then "Gaps in a text"
- **THEN** the text of the question is kept, and the screen says to select a word and make it a gap

### Requirement: Range of words of an essay
Beside the fields for the least and the greatest number of words of an essay, the interface SHALL say that candidates see how many words they have written and do not see the range, so that the text of the question has to state it.

#### Scenario: Range that a candidate has to be told
- **WHEN** an author opens the fields for the range of words of an essay
- **THEN** the interface says beside them that candidates read the range only in the text of the question

### Requirement: Marking places in a text
Every kind that marks places in a text SHALL do so in one way: the author selects words and presses one button, and each place is listed below the text, in the order of the text, with what the kind asks of it. A place whose words are deleted SHALL leave the list, and return with them when the deletion is undone.

#### Scenario: Gap made with the keyboard
- **WHEN** an author selects a word with Shift and the arrow keys, moves to the button with Shift+Tab, and presses it
- **THEN** the word is a gap, its former word is the right answer, and the focus is in the list at that gap

#### Scenario: Word deleted by mistake
- **WHEN** an author deletes a sentence with a gap that has three choices, and undoes it
- **THEN** the gap and its three choices are there again

### Requirement: Order that candidates find
The interface SHALL draw by chance the order in which candidates find the choices of a gap, the matches of pairs, and the words of a bank, as an author writes them, so that the right one stands at each place about equally often. It SHALL show that order, and let the author change it. An order that was saved, or that the author chose, SHALL stay when something else of the question changes.

#### Scenario: Right choice of many gaps
- **WHEN** authors make the words of many texts gaps, each with two other choices, and order none of them
- **THEN** the right choice stands first, second, and third about equally often

#### Scenario: Saved list of a gap
- **WHEN** an author changes the explanation, a word, and the right choice of a question whose gap offers "were", "are", and "is" in this order
- **THEN** the gap of the question saved offers its choices in the same order

#### Scenario: Order chosen by the author
- **WHEN** an author moves "are" before "is" in the list of a gap, and adds "were"
- **THEN** "are" stands before "is" in the question saved

### Requirement: Nothing sent tells what is right
A candidate who reads the source of the page SHALL learn nothing of what is right from how the interface states a question. It SHALL draw by chance the name of each choice of a gap, match, entry, word of a bank, place in a text, and place on a picture, SHALL state the places of a picture row by row from its top, each from the left, and SHALL let every word or match be used as often as the one that is right most often, where the author gives all the same number.

#### Scenario: Names of the choices of many gaps
- **WHEN** authors make the words of many texts gaps, each with two other choices
- **THEN** the name of the right choice comes first, second, and third in the order of the alphabet about equally often

#### Scenario: Right place drawn first
- **WHEN** an author draws the right place at the foot of a picture, and then a wrong one above it
- **THEN** the question saved states the upper place first

#### Scenario: Word right in two gaps
- **WHEN** a word of a bank is right in two gaps, and the author lets each word be used once
- **THEN** each word of the question saved may be used twice

### Requirement: Dashes for the characters of a gap
For gaps to type in, the interface SHALL offer one choice that shows a dash for each missing character in all of them, off at first, and SHALL say of each gap how many candidates see: the characters of its first right answer as it is saved, spaces and punctuation included. A number of dashes that was saved SHALL stay until that answer changes. A gap with more than 20 SHALL be named as what keeps the question from being saved.

#### Scenario: Letters left out of a word
- **WHEN** an author selects "net" in "planet", makes it a gap to type in, and ticks "Show a dash for each missing character"
- **THEN** the gap is said to have 3 dashes, and the question saved shows candidates three dashes after "pla"

#### Scenario: Number with dashes
- **WHEN** an author writes "2.50" as the right number of a gap with dashes
- **THEN** the gap is said to have 3 dashes, those of "2.5"

#### Scenario: Dashes that a client counted
- **WHEN** a client created a gap that accepts "net" and "nets" with 4 dashes, and an author changes the explanation of the question alone
- **THEN** the question saved has 4 dashes in that gap

### Requirement: Marking places on a picture
Every kind that marks places on a picture SHALL do so in one way: the author draws a rectangle or a circle, or adds one with a button, and each place is numbered on the picture and listed below it with its name. Every place SHALL be moved and sized by pointer, by the arrow keys, and by entering its position and size in percent of the picture.

#### Scenario: Place without a pointer
- **WHEN** an author presses "Add a rectangle", moves it with the arrow keys, enlarges it with Shift and the arrow keys, and names it, by keyboard alone
- **THEN** the question holds the place where the picture shows it, and a screen reader was told its position after each move

#### Scenario: Place without dragging
- **WHEN** an author on a phone enters 40, 25, 10, and 10 percent for the left, the top, the width, and the height of a place
- **THEN** the place stands there on the picture

### Requirement: Part of a text that is kept
What a text holds and the text editor has no button for SHALL be shown as candidates see it, named as kept, and able to be moved and deleted whole, and SHALL be saved as it was.

#### Scenario: Two columns of an imported question
- **WHEN** an author changes the last sentence of an imported question whose text begins with two columns side by side, and saves it
- **THEN** the new version holds the two columns as they were

### Requirement: Text pasted into a question
When text is pasted into a text field of the editor, the interface SHALL keep the markup that "Texts of a question" of `specs/platform/questions` admits, take the rest as plain text, and say so when a picture or a table was left out. What holds nothing that the field takes SHALL change nothing, pasted or dropped. Cells pasted into a table SHALL stand there in their rows and columns, merged ones included, and those around them SHALL keep their words.

#### Scenario: Paragraph of a word processor
- **WHEN** an author pastes a red paragraph with a bold word and an embedded picture from a word processor
- **THEN** the text holds the paragraph with its bold word and no colour, and the interface says that the picture has to be inserted

#### Scenario: Screenshot pasted over chosen cells
- **WHEN** an author chooses two cells of a table and pastes a screenshot
- **THEN** the cells hold their words, and the interface says that the picture has to be inserted

#### Scenario: Merged cells pasted into a table
- **WHEN** an author pastes two rows of two columns, the second one merged cell, over the last two columns of a table
- **THEN** the table holds them with the merged cell, and the words of its first column

### Requirement: Writing in any script
The text fields of the editor SHALL take text composed by an input method without losing or repeating a character, and SHALL show a text in the direction of the question's language.

#### Scenario: Japanese composed
- **WHEN** an author composes "火星" with an input method in the text of a question and confirms it with Enter
- **THEN** the text holds "火星" once, in one paragraph

#### Scenario: Arabic question
- **WHEN** an author chooses Arabic as the language of a question
- **THEN** its text and its options run from right to left, and the rest of the screen as before

### Requirement: Editor operated without a pointer
Every operation of the editor SHALL be possible with the keyboard alone and by touch on a screen 320 CSS pixels wide. Its text fields SHALL have names, SHALL tell a screen reader which formatting is on, and SHALL be left with Tab. An option SHALL be moved with buttons.

#### Scenario: Question written with the keyboard
- **WHEN** an author writes a question with a superscript, a picture, and four options, moves the last option up, marks it right, and saves it, by keyboard alone
- **THEN** the saved question holds all of it

#### Scenario: Question written on a phone
- **WHEN** an author opens a new question in a viewport 320 CSS pixels wide
- **THEN** every control is at least 44 CSS pixels high and wide, and the page needs no horizontal scrolling

### Requirement: Lists that are full
Where a list of the editor, or the rank of an examination, holds as many entries as it may, the interface SHALL say how many that is beside the button that adds one, or that every score of the test is in the rank, and a screen reader SHALL say it as the last is added. The button SHALL keep the focus and SHALL add nothing more.

#### Scenario: Twentieth option
- **WHEN** an author adds the twentieth option of a question, and presses Add an option again
- **THEN** "There may be 20." stands beside the button, which has the focus, and the question has 20 options

#### Scenario: Fifth score of a rank
- **WHEN** an invigilator adds a fifth score to a rank, of a test that declares six
- **THEN** "Rank by 5 scores at most." stands beside the button, which has the focus, and no score is offered

#### Scenario: Every score of the test in the rank
- **WHEN** an invigilator adds both scores of a test that declares two to a rank
- **THEN** "Every score of the test is in the rank." stands beside the button, which has the focus

### Requirement: Preview from the editor
The interface SHALL show an author the question as it stands, saved or not, in the player candidates use, and SHALL bring them back to what they were writing, unchanged.

#### Scenario: Preview of an unsaved question
- **WHEN** an author previews a new question, answers it, and returns
- **THEN** everything entered is there, and the focus is on the button that opened the preview

### Requirement: Refused preview
Where a preview is refused, the interface SHALL say why. It SHALL ask for context variables, an environment identifier, and the credentials of CAT engines where the refusal names what the preview was given or lacks, or where the author asks to enter them, and for the credentials in the preview of a test alone.

#### Scenario: Preview while the kernel is out of reach
- **WHEN** an author previews a test, and the kernel does not answer
- **THEN** the screen says so and offers to start the preview again, and asks for nothing else

### Requirement: Refused question
When a question cannot be saved, the interface SHALL keep what was entered, say at the top how many things are missing with a link to each, and say beside each what to do.

#### Scenario: Picture without a description and no right option
- **WHEN** an author saves a question whose picture has no description and none of whose options is marked right
- **THEN** the focus goes to a summary with two links, and each leads to its field, which says what to enter

### Requirement: What a correction reaches
After a change of a question that tests hold in an earlier version, the interface SHALL name those tests and how many examinations offer them, SHALL say that they keep the earlier version, and SHALL lead to changing each test and, for a staff member with `results:write`, to rescoring its examinations.

#### Scenario: Wrong key found after an examination
- **WHEN** an administrator marks another option right in a question of the test "Planets", which one closed examination offered
- **THEN** the interface names "Planets" with its version of the question, and leads to rescoring that examination with the new version

#### Scenario: Colleague saved meanwhile
- **WHEN** an author saves a change of version 1 of a question of which a colleague has saved version 2
- **THEN** the interface says that theirs is version 3, that version 2 is kept, and leads to it

### Requirement: Question that is not changed here
For an item that cannot be read as a question, the interface SHALL say in plain words what keeps it from being changed here, that it works in tests as it is, and how a corrected one is brought in.

#### Scenario: Imported slider item
- **WHEN** an author opens an imported item with a slider interaction
- **THEN** the page says that candidates answer it by moving a slider and that it cannot be changed here, and offers its preview

### Requirement: Page of an earlier version
The page of a version that is not the latest SHALL say so and lead to the latest. It SHALL NOT offer to change the content, to write a question about it, or to use it in an examination, each of which takes the latest version.

#### Scenario: Earlier version of a test opened
- **WHEN** an author opens version 1 of a test of which version 3 is the latest
- **THEN** the page leads to version 3 and offers the preview of version 1, and neither a change nor an examination of it

### Requirement: Another like a question
The page of a question that can be changed SHALL offer to make another like it, which opens a new question with everything the first holds, its files, its topic, and its passage included, and says which question it starts from. What is saved SHALL be a question of its own, which a change of the first leaves as it is.

#### Scenario: Variant with another right answer
- **WHEN** an author opens a question about a passage, presses Make another like this, marks another option as right, and saves it
- **THEN** a second question about that passage is stored with the text, the options, the points, and the topic of the first, and the first has no new version

#### Scenario: Picture of a question from a package
- **WHEN** an author makes another like a question that a package brought in a directory, with a picture in the directory beside it
- **THEN** the new question is stored in the same root and shows the picture

### Requirement: Pasted questions
The interface SHALL read from a pasted text the questions of up to 200 blocks, each a text with an optional number, 2 to 20 options that begin with a letter and a full stop or a closing parenthesis, and a line with the letter of the right one after "Answer", "Jawaban", or "Kunci"; or the cells of a spreadsheet, one question to a row, of the text, the options, and the letter.

#### Scenario: Rows of a spreadsheet
- **WHEN** an author pastes two rows of the cells question, four options, and `B`
- **THEN** the interface shows two questions, each with its second option as the right one

### Requirement: Explanations of pasted questions
The page of pasted questions SHALL read as the explanation of a question the lines from one that begins with "Pembahasan", "Penjelasan", or "Explanation", before or after the line of the answer, up to the next number, or up to an empty line where questions have none. It SHALL read a column beside that of the answer in a spreadsheet as the explanations, and no question from a row of headings, and SHALL show each explanation before anything is saved.

#### Scenario: Explanation before the answer, over two lines
- **WHEN** the options of a pasted question are followed by the lines "Pembahasan: Its dust is iron oxide,", "as rust is.", and "Kunci: B"
- **THEN** its last option reads as it was written, B is right, and its explanation holds both lines

#### Scenario: Explanation with steps and letters of its own
- **WHEN** the explanation of question 2 holds lines that begin with "A.", "B.", "1.", and "2.", and question 3 follows it
- **THEN** the interface shows two questions, the first with each of these lines in its explanation

#### Scenario: Column of explanations under a heading
- **WHEN** an author pastes two rows of the cells question, two options, letter, and explanation, under a row that names these columns
- **THEN** the interface shows two questions, each with its explanation, and nothing of the row of headings

#### Scenario: Explanation of a question without an answer line
- **WHEN** a pasted question has an explanation and no line with its answer, and the author chooses its right option and saves it
- **THEN** the page shows the explanation before the question is saved, and the saved question holds it

### Requirement: Pasted questions about a passage
The page of a passage SHALL offer to paste questions beside adding one. The page of pasted questions that it opens SHALL name the passage, SHALL save every question read as one about it, SHALL keep its text apart from what is pasted elsewhere, and SHALL lead back to the passage once they are saved.

#### Scenario: Seven questions about a passage
- **WHEN** an author opens the passage "The rivers of Mars", presses Paste questions, pastes seven questions, and saves them
- **THEN** the page names "The rivers of Mars" before anything is pasted, and each of the seven is about that passage

### Requirement: Points of pasted questions
The page of pasted questions SHALL ask, before the questions are saved, for the points each of them gives and for one topic, both applied to every question read, and SHALL let an author change the points of one. It SHALL ask what a wrong answer costs only when it was opened from a section of a template in which wrong answers cost points.

#### Scenario: Thirty questions of five points
- **WHEN** an author pastes 30 questions, enters 5 points and the topic "Sejarah", and saves them
- **THEN** the item bank holds 30 questions of that topic, each of 5 points

#### Scenario: Section in which a wrong answer costs a point
- **WHEN** an author opens the page from a section whose template gives 4 points and takes 1 away for a wrong answer, and pastes one question
- **THEN** the page shows 4 points and a cost of 1, and a candidate who answers the saved question wrong scores -1

### Requirement: Points of each option pasted
The page of pasted questions SHALL read points for each option from the line, or the last cell of a spreadsheet's row, that otherwise states the right letter, as each option's letter followed by its points, with or without a space or an equals sign between them. A question that leaves out an option there SHALL be shown as unfinished, naming the letter, and SHALL not be saved until its points are entered.

#### Scenario: Five options from five points to one
- **WHEN** an author pastes a question of the options A to E with the line "Jawaban: A5 B4 C3 D2 E1", and saves it
- **THEN** a candidate who chooses C scores 3, and the question's maximum is 5

#### Scenario: Letter left out
- **WHEN** the line of a pasted question of the options A to E reads "Jawaban: A5 B4 C3 E1"
- **THEN** the page names D as the option without points, and saves the question once they are entered

### Requirement: Pasted questions are checked first
The interface SHALL show what it read of a pasted text before anything is saved, name each block it could not read by its first words, let the author mark a right option that is missing, and save each question on its own.

#### Scenario: Three questions, one without an answer
- **WHEN** an author pastes three numbered questions with lettered options, the third without an answer line
- **THEN** the interface shows three questions, marks the third as without an answer, and saves the three once its right option is chosen

#### Scenario: Saving interrupted
- **WHEN** the network fails after 40 of 100 pasted questions are saved, and the author saves again once it is back
- **THEN** the item bank holds the 100 questions once each

### Requirement: What pasting cannot take
The page of pasted questions SHALL say before anything is pasted that it takes text alone, and SHALL name after it each question from which a picture, a formula, or a table was left out, with what was left out. Each such question SHALL lead, once saved, to its editor, where it can be added. It SHALL stay in a list on the page, also after the browser was closed, until the author has opened it or put it aside.

#### Scenario: Question with a picture
- **WHEN** an author pastes from a word processor three questions, the second with a picture between its text and its options
- **THEN** the page shows three questions and says beside the second that a picture was left out

#### Scenario: Formula of a word processor
- **WHEN** a pasted question holds a formula that arrives as no text
- **THEN** the page says beside that question that a formula was left out

#### Scenario: A picture that was left out is not forgotten
- **WHEN** an author saves a pasted question without its picture, closes the browser, and opens the page of pasted questions again
- **THEN** the question is listed with what was left out, and is listed no longer once the author has opened it or put it aside

### Requirement: Finding questions
The item bank and the picker of a test SHALL show each question by its title and its kind, let an author narrow them by words, by kind, and by topic, and let the picker preview a question before it is added.

#### Scenario: Question previewed from the picker
- **WHEN** an author assembling a test previews a question in the picker and returns
- **THEN** the test holds what it held, and the picker shows the same questions

### Requirement: Scores shown to candidates in the assembly
The screen that assembles a test SHALL ask by one choice which scores candidates see: the total, the total and each section, or the total and each topic. It SHALL send the label of the total in the language of the interface, and with the topics SHALL ask for the name of what has no topic, which it proposes. A test imported in a package SHALL keep what its outcome declarations state.

#### Scenario: Section scores chosen
- **WHEN** an author chooses the total and each section for a test of the sections "Linear equations" and "Quadratics", and saves it
- **THEN** its candidates read the total and both sections by their titles, and the screen of its next version shows the choice made

### Requirement: Corrections of who and what is named
The screen of a candidate SHALL offer a correction of their name and reference, and SHALL say that score reports that show the earlier ones are issued again; that of a group its renaming and its deletion, which SHALL say that its candidates and their examinations stay; and that of a staff member a change of their email address, which SHALL say that it signs them out.

#### Scenario: Misspelt name of a candidate
- **WHEN** an invigilator corrects the name and the reference of a candidate on their screen
- **THEN** the screen is titled with the corrected name, and the candidate keeps their groups

#### Scenario: Mistyped group
- **WHEN** an invigilator renames a group, and then deletes it and confirms
- **THEN** the list of groups shows the new name, and then no such group, and the candidates that were in it stay

#### Scenario: Mistyped address of a staff member
- **WHEN** an administrator enters another email address for a staff member and saves it
- **THEN** the screen of the staff member shows the address

### Requirement: Score a CAT engine left out
The result of an attempt that awaits a score its CAT engine left out SHALL name the score, and SHALL offer a staff member who may release results to give it a value, for which it says the range, or to go without it. Each such score SHALL stay to be changed there.

#### Scenario: Ability the CAT engine left out
- **WHEN** an administrator opens a result that awaits "Ability", from -4 to 4, enters 5, then 0.7, and later goes without it
- **THEN** the screen refuses 5 beside the field with the range, takes 0.7 and awaits nothing more, and then says that the result goes without "Ability"

### Requirement: Explanations in the assembly
The screen that assembles a test SHALL ask when candidates read the explanation of an item, after the test unless the author chooses after each question, and SHALL say of the second that it shows the explanation during the test whatever the examination states.

#### Scenario: Explanations left as they are
- **WHEN** an author assembles a test without opening "Settings of the test"
- **THEN** the assembly states `after_test`

### Requirement: Two ways to a new test
The staff interface SHALL ask first whether a new test comes from a template or from scratch, SHALL group the templates by what they are for, and SHALL find one by the words of its name and description. Before an author begins, it SHALL show the template's parts, times, and points, and which scores are estimates.

#### Scenario: Template found by a word
- **WHEN** an author chooses "From a template" and enters "Korea"
- **THEN** the list shows the template of Korean for work and that of Korean at school, and no other, and choosing one shows its parts with their times and points

### Requirement: Filling a template
The screen that fills a template SHALL show for each section that asks for questions the points it has beside those it asks for, SHALL name what is still missing before the test is created, and SHALL let an author choose for a section questions, question sets, all that a search shows at once, and questions they paste. It SHALL let a question of a kind the section does not have stand, and say so beside it. It SHALL leave the title of the test for the author to enter.

#### Scenario: Points still missing
- **WHEN** an author has given TWK 29 questions of 5 points and the other sections all of theirs
- **THEN** the screen shows 145 of 150 points at TWK and names TWK as what is missing, and "Create test" leads to it

#### Scenario: Page of instructions among the sections
- **WHEN** an author opens a template that has a page of instructions between two test parts
- **THEN** the page stands between them, with nothing to choose, and is not named among what is missing

#### Scenario: Essay among questions of one answer
- **WHEN** an author adds an essay of 5 points to a section of the kind "Multiple choice, one answer"
- **THEN** the screen says beside the essay that the section otherwise has questions of that kind, and the test can be created

#### Scenario: Set for a section
- **WHEN** an author chooses for a section the set a colleague filled with the section's 150 points
- **THEN** the section is complete in that one step

#### Scenario: Questions pasted for a section
- **WHEN** an author opens "Paste questions" from TWK, pastes 10 questions, and saves them
- **THEN** each gives the 5 points of a question of TWK, unless the author entered others, and the page leads back to TWK, which has the 10 after those chosen before

### Requirement: What a section takes
A question or a question set that a section of a template cannot take, since its points are not certain or are not those of its place, SHALL say why in the place of the button that adds it.

#### Scenario: Question for a place
- **WHEN** an author fills Writing of IELTS Academic, whose two places ask for 9 points each, and finds a question of 5 points
- **THEN** the screen shows the points of each place and that the second counts twice, and says beside the question that each must give 9 points here

### Requirement: Unfinished test of a template
What an author has chosen for a template SHALL be kept until the test is created or the author discards it, and SHALL be shown as the item bank holds it when they return, a question deleted since without its points.

#### Scenario: Question deleted since it was chosen
- **WHEN** an author returns to a template of which a colleague has deleted one chosen question of 5 points
- **THEN** the section names that question as no longer there, and lacks 5 points

#### Scenario: Two templates over several days
- **WHEN** an author fills two templates in turn, closes the browser, and returns the next day
- **THEN** each template shows what was chosen for it, and nothing of the other

### Requirement: Exchanging questions on the screen
The page of a test that was imported or made from a template SHALL offer to exchange questions, showing of each the place, the points asked for, and the question chosen, and SHALL say that examinations already published keep the questions they have. Where the item bank has a later version of the question in a place, it SHALL offer that version for the place. For a test whose questions cannot be exchanged it SHALL say why in place of the offer.

#### Scenario: Question exchanged by keyboard
- **WHEN** an author opens "Exchange questions" of an imported test, chooses another question of the same points for the third place with the keyboard alone, and saves
- **THEN** the page shows the next version with the new question third

#### Scenario: Corrected question of an imported test
- **WHEN** an author corrects a question that an imported test holds, and follows the interface from the question to changing the test
- **THEN** it offers the corrected version for the question's place, and the version saved holds it

### Requirement: Score out of 100 in the assembly
The screen that assembles a test SHALL ask whether the score of the test is out of 100, which a new test begins with, or its points, and SHALL say beside the pass mark which of the two it is of.

#### Scenario: Pass mark of a school
- **WHEN** an author creates a test of 35 questions, leaves the score out of 100, and enters a pass mark of 75
- **THEN** the pass mark is taken, and a candidate with 27 right answers reads 77.14 of 100 and that they passed

### Requirement: Rules of a test in plain words
The screen that assembles a test SHALL ask among the settings of a section how many tries a candidate has, whether every question needs a complete answer, and whether comments may be written, the first two only where explanations are read after each question, since they have no effect elsewhere. A new section SHALL begin with the answers of the one before it. Of a test it revises, the screen SHALL say that it holds other rules for answering, and SHALL keep them.

#### Scenario: Rules not opened
- **WHEN** an author assembles a test and opens no settings
- **THEN** its sections allow one try, let questions be left out, and take no comments

#### Scenario: Explanations after the test chosen again
- **WHEN** an author allows 2 tries and then chooses that explanations are read after the test
- **THEN** the screen asks for no tries, and the test is created with one

#### Scenario: Rule stated through the API
- **WHEN** an author opens a test whose test part states through the API that answers cannot be read again, adds a question, and saves it
- **THEN** the screen says that the test holds other rules, and the next version still states that one

### Requirement: Form of a test from scratch
The screen that assembles a test SHALL show at first a title, a time limit, and the questions, and every other setting behind one row for the test and, once it has questions, one for each section, each row saying in words what holds now.

#### Scenario: Class test
- **WHEN** an author enters a title and 45 minutes, adds 20 questions, and creates the test without opening a row
- **THEN** the test has one section, 45 minutes, questions open in any order, and gives candidates their score out of 100

#### Scenario: Setting that is not the default
- **WHEN** an author sets a pass mark of 60 in the settings of the test and closes the row
- **THEN** the row says that the pass mark is 60

#### Scenario: Refusal behind a closed row
- **WHEN** an author enters a least time above the time limit, closes the row, and creates the test
- **THEN** the row opens, the refusal stands beside the least time, and the focus goes there

### Requirement: Sections of a test from scratch
The screen that assembles a test SHALL ask for the title of a section, its time limit, its pass mark, and its instructions only once the test has two sections, or where the one it revises states one of them, and SHALL offer from the second on that candidates cannot go back to the one before. It SHALL show no QTI identifier, and SHALL keep those of a test it revises.

#### Scenario: Section that closes the one before
- **WHEN** an author adds a second section, chooses that candidates cannot go back to the first, and creates the test
- **THEN** a candidate who has gone on to the second section cannot open a question of the first

#### Scenario: Identifiers of a revised test
- **WHEN** an author opens a test whose first section has the QTI identifier `ALG`, adds a question, and saves it
- **THEN** the next version still gives that section's score under `ALG`

### Requirement: Access needs in plain words
The screen of a candidate record SHALL say the candidate's access needs in one line of plain words, such as "Half as much time again, larger text", and SHALL name what the PNP document states besides, and that it is kept. Once a change of the needs is saved, it SHALL offer to undo it.

#### Scenario: Need set by mistake
- **WHEN** an invigilator saves access needs for the wrong candidate and presses "Undo"
- **THEN** the candidate has the access needs from before, what the form has no field for included

#### Scenario: Removal of needs that is not taken back
- **WHEN** an invigilator removes a candidate's access needs, presses "Undo", and the request is refused
- **THEN** the screen says why, and that the candidate has no access needs

#### Scenario: Document from elsewhere in the form
- **WHEN** an invigilator adds a PNP document that gives 15 more minutes and prohibits `captions`
- **THEN** the form shows the 15 minutes, and the page says that the document also turns captions off, and that this is kept

### Requirement: Form of access needs
The screen of a candidate record SHALL let a staff member who may change it state the access needs in a form, each named by what the candidate gets: time, breaks, larger text, high contrast, and reading aloud first, and the others one step away. The form SHALL say which supports show only where a question holds content for them, and that the examination says how long breaks last. A PNP document SHALL still be taken as a file.

#### Scenario: More time given with the keyboard
- **WHEN** an invigilator, with the keyboard alone, opens the access needs of a candidate, chooses half as much time again, turns larger text on, and saves
- **THEN** the page says "Half as much time again, larger text", a screen reader is told that the needs are saved, and the candidate's next attempt has both

### Requirement: Supports for every candidate in the same words
The settings of an examination SHALL offer supports to every candidate by the fields and in the words of the form of access needs, without time, breaks, and the language of the interface.

#### Scenario: Same words in the settings
- **WHEN** an administrator opens the supports offered to every candidate in the settings of an examination
- **THEN** each support the form of a candidate offers stands there in the same words, and no field for time, breaks, or the language of the interface does

### Requirement: Own time of a candidate in the entries
The row of an entry SHALL offer, until the examination is closed, a control named for the candidate's own time, which takes additional time for each part and section of the test (`specs/platform/examinations` "Additional time of an entry") and asks for nothing else. Once the attempt has started, it SHALL show the time given and SHALL take no other.

#### Scenario: Seven and a half minutes more for one candidate
- **WHEN** an invigilator presses Time of their own in the row of Ani, enters 7:30 for the part "Moons", and saves it
- **THEN** the entry has 450 additional seconds in that part, and no context variable was asked for

#### Scenario: Own time once the attempt has started
- **WHEN** an invigilator presses Time of their own in the row of a candidate whose attempt started with 7:30 more in the part "Moons"
- **THEN** "Moons: 7:30" is shown with that their attempt has started with this time, and there is no field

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

### Requirement: Scores of a rank by their labels
The settings of an examination SHALL name each score a rank compares, and the outcome its cut asks for, by the label the test gives it, with its identifier where two have the same label, and by its identifier alone where it has none.

#### Scenario: Outcomes of a rank by their labels
- **WHEN** a test declares `TOTAL` labelled "Total score", `MATH_1` and `MATH_2` both labelled "Mathematics", and `SCORE` without a label
- **THEN** the settings offer "Total score", "Mathematics (MATH_1)", "Mathematics (MATH_2)", and "SCORE"

### Requirement: Refused cohort scores stand first
An examination whose last cohort score computation was refused SHALL stand under "Now" for a staff member whose roles let them read its results, SHALL say why in words, and SHALL lead to its cohort scores.

#### Scenario: Cohort scores refused
- **WHEN** an administrator opens the staff interface while a closed examination's last cohort score computation was refused with `score_out_of_range`
- **THEN** the examination stands under "Now", says that its cohort scores could not be computed because one lies beyond the maximum its outcome declares, and leads to its cohort scores

#### Scenario: Refused cohort scores that another must mend
- **WHEN** a staff member holding only the results role opens the examinations, that one, and its cohort scores
- **THEN** each says why they could not be computed, the first two lead on to the cohort scores without a filled button, and the third offers no computation

### Requirement: Invigilation screen of one room
With a room chosen, the invigilation screen SHALL list only that room's entries, and its controls that admit, suspend, resume, or grant time to everyone SHALL act on the entries of that room alone. The tab SHALL keep the room chosen of an examination, as long as an entry is in it.

#### Scenario: Screen of one room
- **WHEN** the invigilator of "Lab 2" chooses that room while entries of "Lab 2" and "Lab 3" wait
- **THEN** the screen lists only the entries of "Lab 2", and the control that admits everyone names the number of those waiting in "Lab 2"

#### Scenario: Whole room paused
- **WHEN** the invigilator chooses the room "Lab 2" and pauses the whole room while candidates write in "Lab 2" and "Lab 3"
- **THEN** the attempts of "Lab 2" alone are suspended

#### Scenario: Room kept while a candidate is looked at
- **WHEN** the invigilator of "Lab 2" chooses that room, opens one of its candidates, and goes back
- **THEN** the screen lists only the entries of "Lab 2"

### Requirement: Staff of the rooms
The screen of a staff member SHALL offer the rooms an examination has when it assigns one, beside every room and another that is typed. The screen of an examination with rooms that is not closed SHALL show an administrator who watches over each room, and SHALL name a room that nobody is assigned to.

#### Scenario: Room of an assignment
- **WHEN** an administrator chooses an examination with the rooms "Lab 2" and "Lab 3" for a staff member, chooses another room, and assigns it without typing one
- **THEN** the screen refuses it beside the field, and assigns no room, and "Lab 3" is then chosen without being typed

#### Scenario: Room without an invigilator
- **WHEN** an administrator opens an examination whose room "Lab 3" no active invigilator or coordinator is assigned to
- **THEN** the screen says beside "Lab 3" that nobody is assigned, and leads to the staff members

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

### Requirement: Quit password in the staff interface
The invigilation screen of an examination taken in Safe Exam Browser, and its settings beside the configuration, SHALL show the quit password (`specs/platform/safe-exam-browser` "Reading the quit password") to a staff member whose roles give `invigilation:write`, once they ask for it, and SHALL say before that that the audit trail names who reads it. It SHALL be shown as the browser takes it, and SHALL be hidden again at a press.

#### Scenario: Password read on the invigilation screen
- **WHEN** an invigilator opens the invigilation screen of an examination taken in Safe Exam Browser, and presses the control that shows the quit password
- **THEN** no request asked for the password before the press, and the screen shows it after, with where the browser asks for it

#### Scenario: Password hidden again
- **WHEN** the invigilator presses the control again
- **THEN** the screen no longer holds the password

### Requirement: Shared items before the publication
The page of a draft examination, and the confirmation of its publication, SHALL name each examination with which it shares items not listed for linking (`specs/platform/examinations` "Items shared with another examination"), with their number, and, to a staff member who reads the item bank, with their QTI identifiers, as the setting that lists items for linking takes them.

#### Scenario: Afternoon examination about to be published
- **WHEN** an administrator publishes the afternoon examination that shares 2 items not listed for linking with the morning examination
- **THEN** the confirmation names the morning examination and 2 items before the administrator confirms

### Requirement: What a version asks and scores
The page of a version of a content object SHALL name its kinds of question in plain words, and never by a name of a QTI element alone, and its outcomes with their ranges and who scores them. Of a version that holds a vendor-defined extension (`specs/qti/content-inspection` "Vendor-defined extensions are identified") the page SHALL say, without being asked, where each stands, and that Provatia keeps and exports it, cannot run it, and publishes no examination with it, and SHALL offer no preview.

#### Scenario: Item written for another system
- **WHEN** an author opens an item whose response processing holds a `qti-custom-operator`
- **THEN** the page says that a step of the scoring, at its line and column, cannot be run, and that an examination with it cannot be published, and offers no preview

#### Scenario: Kinds of question of a test
- **WHEN** an author opens a test that holds choice questions and an essay
- **THEN** the page names both kinds under its title, in the words the list of questions names them by

### Requirement: Termination confirmed as the measure for misconduct
The confirmation of a termination (`specs/platform/invigilation` "Terminating an attempt") SHALL say that termination is the measure for misconduct and leaves the attempt without a score report and without a rank, and SHALL offer in its place, for a candidate who cannot go on for another cause, such as illness, to move the entry to a make-up examination.

#### Scenario: Candidate taken ill
- **WHEN** an invigilator chooses to terminate the attempt of a candidate taken ill, in an examination whose `score_reports` is true
- **THEN** the confirmation says that termination is for misconduct and gives no report and no rank, and offers to move the entry to a make-up examination, which the invigilator chooses in its place

### Requirement: A move is an action of its own
The screen of an entry neither waiting nor withdrawn, of a published examination, SHALL offer a staff member whose roles give `examinations:write` to move it to another examination (`specs/platform/examinations` "Moving an entry to another examination") as an action of its own, beside pausing and ending its attempt, whether or not an attempt is open, so that a candidate taken ill is moved without first choosing to end their attempt.

#### Scenario: Candidate taken ill moved from their screen
- **WHEN** an invigilator opens the screen of a candidate taken ill during their attempt and chooses to move them
- **THEN** the move opens without the confirmation of an ending, and once confirmed the candidate has an entry in the make-up examination and their attempt is completed, not terminated

### Requirement: Examinations told apart
Where a staff member chooses one of several examinations, as for a move or an assignment, the staff interface SHALL give when each opens beside its title, which a make-up examination may share.

#### Scenario: Make-up examination of the same title
- **WHEN** a coordinator moves a candidate, and two examinations that open on two days have the title "Mars"
- **THEN** the choice names each with its day and time

### Requirement: A move is told of afterwards
The record of an entry and the report of its examination SHALL name the examination the entry was moved to, and say why.

#### Scenario: Move read afterwards
- **WHEN** a coordinator opens the screen of an entry moved to "Mars, make-up" with the reason "Taken ill, 09:20", and then the report of its examination
- **THEN** each names "Mars, make-up" and gives the reason

### Requirement: Photo on the slip
Where the organisation holds photos, a slip printed by a staff member whose roles give `admission:write`, in the time of `specs/platform/candidates` "When a photo is shown", SHALL hold the candidate's photo, and one printed otherwise SHALL say from when the photo is printed.

#### Scenario: Slips the day before
- **WHEN** an invigilator prints at 15:00 the slips of an examination that opens at 07:00 the next day, in an organisation that holds photos
- **THEN** each slip holds the candidate's photo

#### Scenario: Slips printed two days before
- **WHEN** an invigilator prints the same slips two days before
- **THEN** each slip says that the photo is printed from 07:00 the day before the examination, and holds none
