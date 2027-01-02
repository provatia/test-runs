# platform/staff-interface/actions Specification

## Purpose

Defines how the staff interface takes what a staff member presses and enters: what it asks first, keeps, refuses, says was done, and takes back.

## Requirements

### Requirement: What is said is so
The staff interface SHALL say that something was done only once the assessment platform has answered that it was, and SHALL give a reason only where the answer gives it. What it says of a link or a secret, such as that it is copied, SHALL hold of the one it shows. Each press of a row's control SHALL be carried out or be seen not to be, also while an earlier one awaits its answer. An answer that comes once the staff member has gone to another screen SHALL leave them there.

#### Scenario: Refused once let in
- **WHEN** an invigilator refuses a candidate who was admitted since the screen was read, by a colleague or in another tab
- **THEN** the interface says that the candidate is not waiting any more, and not that they have to enter their code again

#### Scenario: Connection lost after a mark
- **WHEN** a marker's mark is recorded, and the request for the next response gets no answer
- **THEN** the interface says that the mark is recorded, and does not say that nothing more is to be marked

#### Scenario: Another link in the place of one copied
- **WHEN** an administrator copies the reset link of a staff member, and then resets their sign-in again
- **THEN** the interface shows the second link, and does not say that it is copied

#### Scenario: Answer that comes late
- **WHEN** a staff member creates a group, the answer takes long, and they go to the candidates meanwhile
- **THEN** the group is created and the candidates stay on the screen

#### Scenario: Candidates added in quick succession
- **WHEN** an invigilator presses the buttons that add three candidates, each before the one before has been answered
- **THEN** the three are entered

### Requirement: What was entered is kept
What a staff member entered and has not sent of a test, of an examination, its settings, or a room of it, of a mark and its comment, of an incident, and of a correction SHALL be there when they return to its screen, for as long as the page is open. The browser SHALL ask before a page that alone holds any is closed, and the staff interface before its staff member signs out.

#### Scenario: Comment half written
- **WHEN** a marker leaves a response with a comment half written, by the browser's back button, and returns to it
- **THEN** the mark and the comment are there, in view

#### Scenario: Time half entered
- **WHEN** an invigilator enters the day 31 alone as the time of an incident, leaves the screen, returns to it, and records the incident
- **THEN** the 31 is where it was entered, and the incident is refused beside the time

#### Scenario: Signing out with something half entered
- **WHEN** an administrator who has chosen the test of a new examination, and not created it, chooses to sign out
- **THEN** the interface says that something is not saved, and signs out only once that is confirmed

### Requirement: Long entries outlive the browser
What a staff member entered and has not sent of a new question, a new passage, a new question set, questions being pasted, a new test, and of a mark and its comment, which take long, SHALL also be there after the browser was closed or killed, unless somebody has signed out or another staff member has signed in since, either of which SHALL delete it from the browser. The same holds for the list of pasted questions that lost something. Nothing else entered SHALL be stored in the browser.

#### Scenario: Browser killed half-way
- **WHEN** a marker's browser is killed while a comment is half written, and they open the response again in it
- **THEN** the mark and the comment are there

#### Scenario: Another staff member at the same computer
- **WHEN** a marker closes the browser with a comment half written, and another marker signs in there
- **THEN** the interface shows them nothing of it, and the browser holds it no longer

#### Scenario: Typed on after signing out in another tab
- **WHEN** a marker signs out in one tab, and what another tab sends of a comment is refused after that
- **THEN** the browser holds nothing of the comment

#### Scenario: Question half written
- **WHEN** an author's browser is killed while the third option of a new question is being typed, and they choose to write a question again in it
- **THEN** the text, the options, the pictures, and the right one marked are there, with a way to begin anew

#### Scenario: Change of a question
- **WHEN** an author closes the browser while changing a question that is saved, and opens it again
- **THEN** the interface shows the version saved last, since a colleague may have changed it since

### Requirement: Drafts of two tabs
What is entered in one tab SHALL NOT be written over or deleted by another. The browser SHALL keep the draft of one tab for each screen, and SHALL ask before another tab that holds one is closed. The test of a template is one draft of all tabs ("Unfinished test of a template" in `specs/platform/staff-interface/tests`).

#### Scenario: Two tabs with a new question each
- **WHEN** an author writes a new question in one tab and another in a second, and saves the first
- **THEN** the second question is still in its tab, and the browser asks before that tab is closed

#### Scenario: Question begun in a tab that was open before
- **WHEN** two tabs show an empty new question, and an author writes one in the first and then one in the second
- **THEN** the browser keeps the first, and asks before the second tab is closed

### Requirement: What is saved is what was entered
While a question, a passage, a question set, a test, pasted questions, the settings of an examination, a mark, a correction, or a score for a CAT engine are being saved, their fields SHALL take no entry, and what was entered SHALL be there again where the saving is refused. The interface SHALL NOT save or preview a question or a passage while a file chosen for it is still being stored.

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

### Requirement: Characters that no request holds
Some programs copy a text with half of one of its characters, or with U+0000, which the API takes in no request ("Null characters" of `specs/services/api-conventions`). The interface SHALL send U+FFFD in the place of each, so that the rest of what was entered is saved.

#### Scenario: Title cut within a character
- **WHEN** an author pastes as the title of a passage a text whose last character another program has cut in half, and saves the passage
- **THEN** the passage is saved, and U+FFFD stands at the end of its title

### Requirement: Saved once though the answer is lost
Where the answer to the saving of a question, a passage, a question set, a test, or a new examination is lost, the interface SHALL keep with what was entered what it sent, for as long and in the same place, and within the kernel's idempotency window SHALL first learn at the next press what became of it. What it stored SHALL then be changed, and not stored a second time.

#### Scenario: Answer to a save lost, and the page opened again
- **WHEN** a new question is stored, its answer is lost, and the author closes the browser, opens the question again, corrects an option, and saves it
- **THEN** the item bank holds one question, whose latest version has the option corrected

#### Scenario: Staff session ended after the answer was lost
- **WHEN** a new question is stored, its answer is lost, and the author's staff session has ended by the time they save it again, which they do once more after signing in
- **THEN** the item bank holds one question

#### Scenario: Examination created, and the answer lost
- **WHEN** a new examination is created, its answer is lost, and the staff member corrects its title and presses the button again
- **THEN** there is one examination, and it has the corrected title

### Requirement: Change found though its answer is lost
Where the answer to a change of what was stored before is lost, as of a topic, a name, or the settings of an examination, the interface SHALL read at the next press what became of it, before it sends another. What is stored as it was to be SHALL count as saved, and what was entered since SHALL be saved on the staff member's own change, neither with a word of a change made meanwhile. What somebody else changed SHALL be told as any such change.

#### Scenario: Topic saved, and the answer lost
- **WHEN** the changed topic of a question is saved, its answer is lost, and the author presses the button again
- **THEN** the interface says that it is saved, and does not say that it was changed meanwhile

#### Scenario: Settings saved, and the answer lost
- **WHEN** the changed title of an examination is saved, its answer is lost, and the staff member presses the button again
- **THEN** the interface says that the settings are saved, and does not say that they were changed meanwhile

#### Scenario: Settings changed again after a lost answer
- **WHEN** the changed title of an examination is saved, its answer is lost, and the staff member changes the title once more and saves
- **THEN** the examination has the title entered last, and the interface does not say that it was changed meanwhile

#### Scenario: Colleague's change after a lost answer
- **WHEN** the changed topic of a question is not saved, since the connection is lost, a colleague changes it, and the author presses the button again
- **THEN** the interface says that it was changed meanwhile, and the colleague's topic stays until the author saves once more

#### Scenario: Another setting changed by a colleague after a lost answer
- **WHEN** the changed title of an examination is saved, its answer is lost, a colleague sets the attempts allowed to 3, and the staff member then enters 2 there and saves
- **THEN** the interface says that it was changed meanwhile, and the 3 stays until the staff member saves once more

### Requirement: A colleague's change first
A change SHALL send only what the staff member changed, on the resource as the screen read it (`specs/services/api-conventions` "Changes made on what was read"). When it has changed since, or takes the change no more, as once closed, the staff interface SHALL say so in plain words and blame nobody, since it may have been their own act, SHALL show it as it is now with what was entered kept in its place, SHALL say so at each field that both changed, and SHALL save what it takes once asked again.

#### Scenario: Settings changed by two people
- **WHEN** a staff member changes what candidates see in the settings of an examination, a colleague changes its title, and the staff member saves
- **THEN** the interface says that the examination was changed meanwhile, and shows the colleague's title with what the staff member chose; once the staff member saves again, the examination has both

#### Scenario: Topic changed by two people
- **WHEN** an author changes the topic of a question to "Waves", which a colleague has filed under "Sound" since the author opened it, and saves
- **THEN** the interface keeps "Waves" in the field, says there that the topic was changed to "Sound", and files the question under "Waves" once the author saves again

#### Scenario: Access needs changed by two people
- **WHEN** a staff member turns larger text on for a candidate to whom a colleague has given half as much time again since the screen was opened, and saves twice
- **THEN** the candidate has both

#### Scenario: Times changed by two people
- **WHEN** a staff member moves the start of an examination, whose title and start a colleague has changed since the screen was opened, and saves
- **THEN** the interface shows the colleague's title, keeps the start entered, and says there that it was changed meanwhile, and not at any other field

#### Scenario: Score from elsewhere changed by two people
- **WHEN** a staff member enters 355 as the "Nilai SKD" of a candidate whose screen shows 350, a colleague has given 450 since it was opened, and the staff member saves
- **THEN** the interface keeps the 355 and says there that it was changed to 450 meanwhile, and gives 355 once the staff member saves again

#### Scenario: Role taken away meanwhile
- **WHEN** an administrator changes the name of a staff member on a screen opened before a colleague took a role from them, and saves
- **THEN** the interface says that the staff member was changed meanwhile, and shows the new name with the roles left by the colleague; once saved again, the staff member has the new name, and not the role

#### Scenario: Candidate of an examination closed meanwhile
- **WHEN** a coordinator enters another room for a candidate, a colleague closes the examination, and the coordinator saves
- **THEN** the interface says that the examination is closed, and the room entered stays in its field

#### Scenario: Draft published before its papers are made even
- **WHEN** a colleague publishes a draft whose page offers a score out of 100, since its papers are not worth the same, and the staff member who reads the page then takes that score
- **THEN** the page shows the examination as published, and says that the change could not be made since it is

### Requirement: An act is on what was shown
An admission or a release of several entries SHALL be of those its control counted as it was shown, and of none that came to be of them since. Pausing everyone, resuming everyone, and giving everyone time SHALL reach every open attempt of the room in view, or of every room, as it is carried out, and the staff interface SHALL then say how many it reached. Until it is pressed, a confirmation SHALL stay as it was asked, whatever the screen shows since, and SHALL carry out that alone.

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
- **WHEN** an author saves a change of version 1 of a test of which a colleague has saved version 2
- **THEN** both are kept, and the page of the test says that the author's is version 3, and leads to version 2

#### Scenario: Change returned to after a colleague's
- **WHEN** an author leaves the screen of version 1 of a test half changed, a colleague saves version 2, and the author returns and saves
- **THEN** the screen says that the change began from version 1, and the page of the test then that the author's is version 3, and leads to version 2

### Requirement: Publication and deletion of what was shown
A publication SHALL be of the draft, a deletion of content of the versions, and that of an examination, or of an entry of a draft, of what the staff member was shown as they chose it, or of nothing. The page SHALL then say that a colleague changed it, and show it as it is.

#### Scenario: Draft changed while its publication is asked about
- **WHEN** the interface asks whether to publish a draft, a colleague gives it another test, and the administrator confirms
- **THEN** nothing is published, and the page says that the examination was changed and asks about the draft as it is then

#### Scenario: Version stored while a deletion is asked about
- **WHEN** the interface asks whether to delete a question of 1 version, a colleague stores version 2, and the author confirms
- **THEN** both versions are kept, and the page says so and asks about both when the deletion is chosen again

#### Scenario: Draft published and closed while its deletion is asked about
- **WHEN** the interface asks whether to delete a draft, a colleague publishes and closes it, and the administrator confirms
- **THEN** nothing is deleted, and the page says that the examination was changed and shows it closed

#### Scenario: Results released while a deletion is asked about
- **WHEN** the interface asks whether to delete a closed examination of which no score report is issued, a colleague releases 2 results, for which score reports are, and the administrator confirms
- **THEN** nothing is deleted, the page says that the examination was changed, and the deletion, chosen again, names the 2 score reports

#### Scenario: Candidate given a score before they are taken out
- **WHEN** an invigilator opens a candidate of a draft, a colleague gives them the score 412, and the invigilator takes them out of the examination
- **THEN** they stay in it, and the page says so and shows 412

### Requirement: What a confirmation told still holds
As a release, points for everyone, a reinstatement, or the deletion of a draft is confirmed, the interface SHALL read again what it told. Where a colleague has changed that since, as by a correction or an entry added, it SHALL do nothing, say so, show all of it as it is now with what was entered kept, and act once confirmed again. How many people have begun and ended SHALL not hold it back. It SHALL send a form whose answer was lost, a rescoring's too, again unread: the change may be its own.

#### Scenario: Question corrected while the release is asked about
- **WHEN** an administrator is asked whether to release 30 results, a colleague corrects a question of the examination, and the administrator confirms
- **THEN** nothing is released, and the dialog stays open, says that this has changed, and names the question; confirmed again, it releases the 30

#### Scenario: Two results fewer as the release is asked about
- **WHEN** an administrator is asked whether to release 4 results, a colleague withdraws Budi and holds back the result of Citra, and the administrator confirms
- **THEN** nothing is released, and the dialog asks whether to release 2 and says that Budi is withdrawn and Citra held back; confirmed again, it releases these 2

#### Scenario: Incident recorded while the release is asked about
- **WHEN** an administrator is asked whether to release 30 results, an invigilator records an incident of one of the 30 candidates, and the administrator confirms
- **THEN** nothing is released, and the dialog says that something was written down about 1 candidate; confirmed again, it releases the 30

#### Scenario: Candidates entered while the deletion of a draft is asked about
- **WHEN** an administrator is asked whether to delete a draft in which nobody is entered, a colleague enters 302 candidates in it, and the administrator confirms
- **THEN** the draft is kept, and the dialog stays open, says that this has changed, and that 302 candidates are entered in it; confirmed again, it deletes the draft

#### Scenario: Question rescored while points for everyone are asked about
- **WHEN** an administrator is asked why everyone gets the 5 points of a question with a wrong key, a colleague rescores the examination with version 3, whose key is right and which gives 2 points, and the administrator confirms
- **THEN** nobody is given points, each score of the rescoring stands, and the dialog says that version 3 scores the examination now, and asks, in its title and on its button too, whether to give 2 points to as many people as had the question by then

#### Scenario: Points for everyone while people begin and end
- **WHEN** an administrator is asked whether to give 5 points to 28 people, of whom 2 still write, and confirms once 2 more have begun and 3 have ended
- **THEN** everyone who had the question is given the points, 30 people by then

#### Scenario: Candidate withdrawn for another cause meanwhile
- **WHEN** an administrator writes why a candidate who was withdrawn as registered twice is reinstated, a colleague reinstates them and withdraws them as another person sat the examination, and the administrator confirms
- **THEN** they stay withdrawn, and the screen says so, shows the colleague's reason, and keeps what the administrator wrote

#### Scenario: Rescoring whose answer was lost
- **WHEN** the answer to a rescoring is lost, and the administrator presses the button of the dialog again
- **THEN** the same request is sent again, and the results show, with no word of a colleague

### Requirement: Confirmation that is slow to be read again
While the interface reads again what a confirmation told, its dialog SHALL say so after a second, to a screen reader too. Where that cannot be read, the interface SHALL do nothing, and the dialog SHALL stay open, say why, and keep what was entered.

#### Scenario: Release confirmed while the platform is slow
- **WHEN** an administrator confirms a release, and the platform takes 3 seconds to say what it would release now
- **THEN** the dialog says "Still loading." after a second, and the results are released once that is answered

#### Scenario: Release confirmed while the platform is unavailable
- **WHEN** an administrator releases one of two results, writes why the other is held back, and confirms while the platform answers with 503
- **THEN** nothing is held back or released, and the dialog says that the platform is busy and keeps the reason; confirmed again, both are done with that reason

#### Scenario: Points for everyone refused while the platform is unavailable
- **WHEN** an administrator writes why everyone gets the points of a question, the platform refuses to give them, and answers with 503 as the interface reads whom they would reach now
- **THEN** the dialog stays open, says why, and keeps the reason; confirmed again once the platform takes it, the points are given with that reason

### Requirement: List of candidates as it was shown
A list of candidates SHALL be taken as the page said that it would be: whole or not at all up to 1,000 candidates, and a longer one so in parts of 1,000, up to the first that is refused. Where a colleague entered one of them meanwhile, or gave them another room, part, or score, the page SHALL stay, say so and how many it entered and changed before that, and show what the list would change then.

#### Scenario: Score corrected while a list is looked at
- **WHEN** the page of a list says that the score of P002 alone changes, a colleague corrects that of P001, whom the list gives the former one, from 350 to 450, and the administrator presses "Change 1 score"
- **THEN** nothing is changed, and the page says "0 entered, 0 changed" and that something was changed meanwhile, and that the list would change P001 from 450 to 350 and P002

#### Scenario: Long list refused at its second part
- **WHEN** the page of a list of 1,001 candidates says that it enters them all, a colleague enters the last one with another score, and the administrator presses the button
- **THEN** the page says "1,000 entered, 0 changed" and that something was changed meanwhile, and that the list would change the score of the last one alone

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

#### Scenario: Candidate already in the other examination
- **WHEN** an invigilator who reads the interface in Indonesian moves a candidate to an examination that holds them already, or one whom a colleague has moved
- **THEN** the interface says which of the two it is, in Indonesian, and moves nobody

#### Scenario: Refused package
- **WHEN** an author imports a package the kernel refuses with 3 diagnostics
- **THEN** the interface says that they are corrected where the package was made, and lists the 3 diagnostics, each with its file, line, and column

#### Scenario: File that is no package
- **WHEN** an author imports as a package a file that is no ZIP archive
- **THEN** the interface says that it is no package that can be read, and which file to choose

### Requirement: Work for many that is cut off
Where the release of results, the admission of everyone, or the entering of the absent goes to the platform in several requests, and one of them is refused or gets no answer, the staff interface SHALL say beside why for how many it was done.

#### Scenario: Absent entered over a connection that ends
- **WHEN** a coordinator enters 1,002 who were absent in a make-up examination, and the connection ends once 1,000 of them are entered
- **THEN** the page says that there is no connection, and that 1,000 candidates are entered

### Requirement: Language of a refusal
The staff interface SHALL give the reason of a refusal in its own language. Where it has no words for what a reason names, such as a fault in a package or a feature that candidates cannot be shown, the reason SHALL stand in the API's English below a sentence, in the language of the interface, that says what to do with it.

#### Scenario: Examination in Safe Exam Browser without a key
- **WHEN** an invigilator who reads the interface in Indonesian publishes an examination that is taken in Safe Exam Browser and lists no Browser Exam Key
- **THEN** the interface says in Indonesian that the examination needs one, and that it is entered in the settings

#### Scenario: Browser Exam Keys of an earlier configuration
- **WHEN** an invigilator who reads the interface in Indonesian publishes an examination whose device check was changed after its Browser Exam Keys were listed
- **THEN** the interface says in Indonesian that they were computed from another configuration, and to save the configuration again and enter the keys that the browser computes from it

#### Scenario: Candidate deleted since the list was read
- **WHEN** an invigilator who reads the interface in Indonesian adds to a group a candidate whose record an administrator has deleted since the invigilator's list was read
- **THEN** the interface says in Indonesian that a candidate chosen has been deleted, and to load the page and choose again

#### Scenario: Reason in the words of the API
- **WHEN** an invigilator who reads the interface in Indonesian publishes an examination whose test uses a feature that the kernel does not deliver
- **THEN** the interface says in Indonesian that the test cannot be shown to candidates, and whom to send the reason to if it does not help, and gives the reason below in English, which a screen reader is told

### Requirement: Lists entered from a file
A screen that takes a list from a file SHALL give an empty one, a workbook whose headings are in the language of the interface, and SHALL take it back filled in, as a workbook, of which it reads the first sheet shown, or as UTF-8 text whose values commas, semicolons, or tabs part. Before it enters any row, it SHALL say how many it would enter, show the first of them as it read them, and name each column that it read under another heading, and each column and sheet that it did not read.

#### Scenario: List saved by a spreadsheet in Indonesian
- **WHEN** an invigilator saves a list of 3 candidates from Excel in Indonesian as CSV, which semicolons part, under the headings "Grup", "nomor", and "NAMA", and chooses it in the interface in English
- **THEN** the interface says that it would enter 3 candidates, and enters them once that is pressed

#### Scenario: List as a school has it
- **WHEN** an invigilator chooses a list of 36 students whose headings, below the title "DAFTAR SISWA KELAS X-1", are "No", "NIS", "Nama Siswa", "Kelas", and "L/P"
- **THEN** the interface says that it would enter 36 candidates, shows the first 3 and the last with their number, name, and class, and says that "NIS" was read as the number, "Nama Siswa" as the name, and "Kelas" as the groups, and that "No" and "L/P" were not read

#### Scenario: Heading that the test does not know
- **WHEN** an administrator gives an examination whose test takes "Nilai SKD" a list with the headings "Number" and "Nilai SKDD"
- **THEN** the interface says that nothing would change, and that "Nilai SKDD" was not read

#### Scenario: Sheet for each class
- **WHEN** an invigilator chooses a workbook that holds one class in the sheet "X-1" and another in the sheet "X-2" after it
- **THEN** the interface says how many candidates of "X-1" it would enter, and that the sheet "X-2" was not read

### Requirement: Rows that a file hides
A workbook keeps the rows that a filter hides. Before it enters any row, the interface SHALL say how many of those it would enter the file hides.

#### Scenario: One class of a school's list
- **WHEN** an invigilator filters a workbook of 900 students by one class of 36, saves it, and chooses it
- **THEN** the interface says that it would enter 900 candidates, and that the file hides 864 of them

### Requirement: Columns of a list
The staff interface SHALL know a column by its heading in either language or by the API's name of it, and the number, the name, the groups, the room, and the email address also by the names that schools use, whatever the case, the punctuation, the place, and the lines above. Of several numbers it SHALL read the school's own before the national one, that before an examination's, and one that counts the lines last. An empty column that a list may do without SHALL count as absent.

#### Scenario: Numbers of the school and of the nation
- **WHEN** an invigilator chooses a list with the headings "Nomor", which counts the lines, "NISN", "No. Induk", and "Nama Lengkap"
- **THEN** the candidates have the numbers under "No. Induk"

#### Scenario: List that some have left
- **WHEN** an invigilator chooses a list of 34 students with the headings "Nomor", "NISN", and "Nama", whose lines are numbered 1 to 36 without the 7 and the 20
- **THEN** the candidates have the numbers under "NISN"

#### Scenario: Room of candidates numbered from 1
- **WHEN** an invigilator chooses a list with the headings "Nomor", "No. Peserta", and "Nama", whose lines are numbered 1, 2, and 3, and whose candidates 1, 7, and 12
- **THEN** the candidates have the numbers 1, 7, and 12

#### Scenario: Numbers that count
- **WHEN** an invigilator chooses a list with the headings "No" and "Nama" alone, whose numbers are 1, 2, and 3
- **THEN** the candidates have the numbers 1, 2, and 3

#### Scenario: Groups left empty
- **WHEN** an invigilator fills in the numbers and the names of the empty list, and nothing under "Groups", for 3 candidates who are registered
- **THEN** the 3 stay in their groups

#### Scenario: One heading twice
- **WHEN** an administrator gives an examination a list with two columns "Nilai SKD", which hold different scores
- **THEN** the interface refuses the list, and names the heading

### Requirement: Numbers of a workbook
The staff interface SHALL read a number in a workbook as its digits, whatever its format, and, where the format is made of zeros alone, with as many digits as the spreadsheet shows. It SHALL refuse a candidate's number that a spreadsheet has shortened, which is one of more than 15 digits that a workbook holds as a number, or one written as `3.27301E+15`, and SHALL say to format the column as text and to enter the numbers again.

#### Scenario: National number whose zeros Excel shows
- **WHEN** an invigilator chooses a workbook in which Excel holds 51234567 and shows it as "0051234567"
- **THEN** the candidate has the number `0051234567`

#### Scenario: Long number in a workbook
- **WHEN** an invigilator chooses a workbook whose rows 2, 3, and 4 have the numbers 327301010101000 and 3273010101010000, which Excel holds as numbers, and `3273010101010001`, which it holds as text
- **THEN** the interface refuses the list, and says of row 3 alone to format the column as text and to enter the numbers again

#### Scenario: Long number in separated values
- **WHEN** an invigilator chooses a CSV that Excel saved, in which a number of 16 digits stands as `3.27301E+15`
- **THEN** the interface refuses the list, and says of its row to format the column as text and to enter the numbers again

### Requirement: Errors of a formula in a list
The staff interface SHALL refuse a list in which a column that it reads holds the error of a formula, as a workbook marks it or as a cell shows it, and SHALL say so of its row.

#### Scenario: Error of a formula in a workbook
- **WHEN** an invigilator chooses a workbook in which a formula gives the number of row 2 as `#N/A`, and another the groups of row 3 as `#REF!`
- **THEN** the interface refuses the list, and says of both that the formula of the cell gives an error

#### Scenario: Error of a formula in separated values
- **WHEN** an invigilator chooses a CSV in which `#REF!` stands as the name in row 2, and `#N/A` as the group in row 3
- **THEN** the interface refuses the list, and says of both that the formula of the cell gives an error

### Requirement: Dates in a list
The staff interface SHALL refuse a list in which a column that it reads holds a date or a time of a workbook, and SHALL say of its row to format the column as text and to type it again.

#### Scenario: Class that a spreadsheet took for a date
- **WHEN** an invigilator types the class "7-1" into a new workbook, of which Excel makes the date "7-Jan", and chooses it
- **THEN** the interface refuses the list, and says of the row that the spreadsheet took what stands there for a date

### Requirement: Lines within a cell of a list
The staff interface SHALL read a line break or a tab within a cell as a space. Among groups, where it may part two of them, it SHALL refuse the list unless a semicolon stands beside it, and SHALL say of its row that it leaves open where a group ends.

#### Scenario: Lines within a cell
- **WHEN** an invigilator chooses a list in which a line breaks within the name "Siti Aminah" in row 2, and between "XII IPA 1" and "Pagi" under "Kelas" in row 3
- **THEN** the interface refuses the list, and says of row 3 alone to write groups on one line, with a semicolon between two

### Requirement: What is entered of a list
The screen of what a list would do SHALL say that nothing of it is entered yet, and SHALL not say so once a press of the button that enters it was refused or got no answer, since some of it may be.

#### Scenario: Answer to a list lost
- **WHEN** an administrator enters a list of staff, which the assessment platform takes, and the answer is lost
- **THEN** the screen says that there is no connection, and does not say that nothing of the list is entered

### Requirement: Faults of a list
The staff interface SHALL refuse a list with a fault whole, and SHALL show each fault, whether it or the assessment platform found it, by the number the spreadsheet gives the row, the heading of the column, what stands there, and what may stand there, in the language of the interface, beside the control that takes the corrected file. It SHALL compare the numbers of two rows as the assessment platform does (`specs/platform/api-conventions` "References and email addresses of what is seen").

#### Scenario: Faults of three rows
- **WHEN** an invigilator enters a list of 200 candidates, of which row 15 has a number that starts with `=`, row 88 no name, and row 204 the number of row 187
- **THEN** the interface says that 3 rows are to be corrected and nothing is entered yet, and shows for row 88 the heading "Name", nothing, and "1 to 200 characters", and for row 204 its number, and that it stands in row 187 too

#### Scenario: Two faults in one row
- **WHEN** an administrator enters a list of candidates, one row of which has a number and a name that are refused
- **THEN** the interface shows both faults, and says on the screen and to a screen reader that 1 line is to be corrected

#### Scenario: Two without a number
- **WHEN** an invigilator chooses a list in which nothing stands under "Number" in the rows 15 and 16
- **THEN** the interface says of both what may stand there, and of neither that its number stands in another row

#### Scenario: Two numbers that look the same
- **WHEN** an invigilator chooses a list in which row 2 has the number 8002, and row 3 the same with a U+200B between its zeros, as the web page it was copied from has it
- **THEN** the interface says of row 3 that its number stands in row 2 too

### Requirement: Refusal in a list
When a press in a row of a list is refused, the staff interface SHALL say why where the staff member sees it without scrolling, however long the list is, and SHALL leave the list where it was scrolled to.

#### Scenario: Row far down a list
- **WHEN** an invigilator removes the 60th candidate of a group while the connection is lost
- **THEN** the screen says that there is no connection, in view of the button pressed

### Requirement: Actions that cannot be undone are confirmed
Before it terminates an attempt, closes an examination, releases results, erases a candidate record, deletes an examination or content, deactivates a staff member, removes their name, or revokes a platform credential, the staff interface SHALL name what the action does and to what, and SHALL act only on a second, explicit choice, whose control names the action, and how many it concerns where that is known. An admission is carried out at once, since a candidate waits, and says that it is done.

#### Scenario: Releasing results
- **WHEN** an administrator chooses to release the results of an examination with 29 final results and 1 awaiting marking
- **THEN** the interface states that 29 results will be released, that 1 will not, and that a release cannot be taken back, and releases only when the administrator confirms

#### Scenario: Erasing a candidate
- **WHEN** an administrator chooses to erase everything about a candidate who has a photo, two score reports, and a test open
- **THEN** the interface names the photo, the access codes, what was written down, the answers, the marks, the results, and the score reports among what goes, says that an open test ends without a result, that nothing brings it back, and that the scores and ranks of everyone else stay as they are

#### Scenario: Closing while candidates write
- **WHEN** an administrator chooses to close an examination in which 36 candidates write, 1 is on a break, 1 is paused, 1 waits for a CAT engine that fails, 1, whose attempt is open, waits to be admitted at another computer, 2 wait to begin, and the 3 of "Lab 3" may start from 13:00, and again once nobody has the test open, 4 are still to come, and 2 may take it again
- **THEN** the interface says first that 40 are taking it, and that it ends for them at once with their saved answers, and that 5 may still start it, who cannot once it is closed, and then that nobody is taking it, and that 9 may still start it

#### Scenario: Closing before every result is chosen
- **WHEN** an administrator chooses to close an examination that 2 candidates have ended without keeping or cancelling their result
- **THEN** the interface says that 2 may still keep or cancel their result, and that their results are kept once it is closed

#### Scenario: Deleting an examination with score reports
- **WHEN** an administrator chooses to delete a closed examination of whose results 28 are issued as score reports
- **THEN** the interface says that whoever checks one of the 28 by its number no longer finds it, and deletes the examination only when the administrator confirms

#### Scenario: Removing the name of someone who left
- **WHEN** an administrator chooses to remove the name and the address of the deactivated staff member "Budi Santoso"
- **THEN** the interface names Budi Santoso, says that nothing brings the name and the address back and that Budi Santoso can never be activated again, and removes them only when the administrator confirms

### Requirement: Actions are taken back where the API takes them back
The staff interface SHALL carry out an action that another operation of the API undoes, as resuming undoes suspending, but a deactivation and what `specs/platform/staff-interface/results` "Result withdrawn after the close" states, at once and without asking, and SHALL then offer to take it back. It SHALL offer this for no other action, and on no screen but the one that did it, and SHALL hold no action back to make it seem so.

#### Scenario: One suspended before everyone
- **WHEN** an invigilator suspends every attempt of an examination of which one was suspended before
- **THEN** the interface offers to take it back, which resumes each but that one, and says that one stays paused

#### Scenario: Everyone suspended by mistake
- **WHEN** an invigilator suspends every attempt of an examination, and then takes it back with the control the interface offers
- **THEN** the attempts are suspended by the first press and resumed by the second, and an admission offers no such control

#### Scenario: Candidate withdrawn by mistake
- **WHEN** an invigilator withdraws a candidate from a published examination, and then takes it back with the control the interface offers
- **THEN** the candidate is entered again, and the interface says that their access code works again

#### Scenario: Candidate taken off a draft by mistake
- **WHEN** an invigilator removes a candidate from a draft, and then takes it back with the control the interface offers
- **THEN** the candidate is entered again, in the same room, with the same additional time, parts, and scores from elsewhere

#### Scenario: Second press of two
- **WHEN** an invigilator taps twice on the button that removes the first of 3 candidates from a draft
- **THEN** that candidate is removed, and the one whose row comes in its place is not

### Requirement: Offer to take back gives way
The notice that offers to take an action back SHALL go after 6 seconds, and sooner once the next action has an answer of its own on the screen, so that no two answers stand at once, or once the screen of an invigilation says that the examination is over. It SHALL offer nothing more once another action is sent, once the paused attempt has ended, or once its screen is left, also where the staff member comes back to that.

#### Scenario: Refusal after a removal
- **WHEN** an author removes a question from a test and presses "Create test" 2 seconds later, while the test lacks a title
- **THEN** the notice is gone, and the refusal beside the title is seen whole on a screen 320 CSS pixels wide

#### Scenario: More time given to a paused candidate
- **WHEN** an invigilator pauses a candidate, and gives them 5 minutes more while the notice offers to take the pause back
- **THEN** the notice offers it no longer while the 5 minutes are sent, and the candidate is resumed by the control of the screen

#### Scenario: Examination closed after a pause
- **WHEN** an invigilator pauses everyone, and a colleague closes the examination 2 seconds later
- **THEN** the notice is gone once the screen says that the examination is over

#### Scenario: Paused candidate whose attempt ends
- **WHEN** an invigilator pauses one candidate on the page of that candidate, and a colleague closes the examination 2 seconds later
- **THEN** the notice offers to take the pause back no longer once the page says that the candidate has finished

#### Scenario: Incident recorded after the close
- **WHEN** an invigilator records an incident of a closed examination, and is led back to its invigilation
- **THEN** the notice says there that the incident is recorded

#### Scenario: Group come back to
- **WHEN** a staff member takes a member out of a group, opens another screen, and is back 3 seconds later
- **THEN** the notice still says who was taken out, and offers nothing

### Requirement: Confirmation where it is asked for
When the assessment platform asks who a staff member is ("Confirming who one is" of `specs/platform/sign-in`), the staff interface SHALL ask for their password and code over the page they are on, naming what they are about to do, SHALL keep everything they entered, and SHALL carry the action out once they confirm. Leaving the question SHALL do nothing else.

#### Scenario: Colleague entered before the question
- **WHEN** an administrator who signed in an hour ago fills in a new staff member and creates them, by the keyboard alone, and confirms with their password and code
- **THEN** the staff member is created as entered and their invitation link is shown, without a second press

#### Scenario: Question left
- **WHEN** an administrator is asked to confirm a reset and presses Escape
- **THEN** no sign-in is reset, and the focus is on the button that asked for it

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

### Requirement: The second click of a double click
Where the staff interface has itself moved the focus, as to a dialog or back from one, it SHALL leave out the next click if the browser counts it as the second of a double click, and a tap within 0.5 seconds of the first at the same place. What has come to stand under the pointer is not what the staff member pressed.

#### Scenario: Dialog closed by a double click
- **WHEN** a staff member double-clicks the answer of a dialog that lies over a control of the page
- **THEN** the dialog is answered once and closed, and the control beneath it is not pressed
