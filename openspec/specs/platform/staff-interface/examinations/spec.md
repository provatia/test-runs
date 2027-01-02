# platform/staff-interface/examinations Specification

## Purpose

Defines the screens on which staff members create an examination, set it, hand out its access codes, and read its record and its report.

## Requirements

### Requirement: What needs someone now stands first
The examinations SHALL be listed by when they need someone: those that are open and those closed that await a mark or a release, then those to come, then those that are done, the latest first. Each SHALL say how many candidates wait for admission, responses for a mark, or results for a release, where the staff member's roles and assignments let them act on it, and SHALL lead there. While its page is shown, the list SHALL show within 15 seconds what others have changed.

#### Scenario: Candidate waits in one of several examinations
- **WHEN** an invigilator opens the staff interface while one examination is open, with a candidate who waits, and another is a draft
- **THEN** the first stands under "Now", says that 1 waits, and leads to its invigilation screen, and the draft stands under "Next"

#### Scenario: Results that wait for others
- **WHEN** a staff member holding only the results role opens the list and the page of a closed examination in which 27 results are final and 3 wait for a mark, and again once the 27 are released
- **THEN** both say that 27 are to be released, that 3 wait for a mark or a score, and lead to the release, and later that 3 wait, and lead to none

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
Under "Now", the list of examinations SHALL show those open whose candidates enter without an invigilator, and of whom none waits, after those that need someone. In the list and on its own screen, each SHALL lead to its results.

#### Scenario: Practice test open for months in the list
- **WHEN** a staff member opens the list while a practice test that admits automatically, and that candidates have entered, and an examination in a room are open, and nobody waits in either
- **THEN** the examination in a room stands first and leads to its invigilation, and the practice test stands after it and leads to its results

### Requirement: Keys in doubt of an examination
Where keys of an examination are in doubt (`specs/platform/results-release` "Key in doubt"), and nobody waits in it while it is open, or neither a mark nor a release is awaited of it once closed, the list of examinations and its own screen SHALL say how many. They SHALL lead to its results, where the keys are checked, or, of an open one whose invigilator admits, to its invigilation. In the list, an open one that admits automatically SHALL stand among those that need someone.

#### Scenario: Key in doubt in a practice test
- **WHEN** a staff member opens the list while two practice tests that admit automatically are open, and 2 keys of the second are in doubt
- **THEN** the second stands first, says "The keys of 2 questions may be wrong", and leads to its results

#### Scenario: Key in doubt while an invigilator admits
- **WHEN** a key is in doubt of an open examination whose invigilator admits, and nobody waits for the moment
- **THEN** the list says that the key of 1 question may be wrong, and it and the examination's own screen lead to the invigilation

### Requirement: Codes that nobody has entered
In the list of examinations and on its own screen, an open examination SHALL lead a staff member who may share its access codes to these before anything else, until one of them was accepted.

#### Scenario: Practice test published while it is open
- **WHEN** a coordinator publishes a practice test that is open already for 30 candidates, whom their codes let in, and one of them enters a week later
- **THEN** its one filled button leads to its access codes, beside the words that 30 can enter and nobody has, and from then on to its results

#### Scenario: Examination published for now
- **WHEN** an administrator publishes an examination of 300 candidates that opens at once, whom an invigilator admits, and the first enters 5 minutes later
- **THEN** its one filled button leads to its access codes, beside the words that 300 can enter and nobody has, and from then on to its invigilation

### Requirement: Examination that nobody can start any more
Until its close, the page of an examination SHALL say when everyone stops, where that is stated. Once its last start has passed, the page SHALL say that it closes once nobody is taking it any more, and how many still are. Where no time ends the test for those who write, it SHALL say so, and SHALL offer the close to whoever may close the examination. Otherwise it SHALL lead to the invigilation.

#### Scenario: Practice test without a time limit
- **WHEN** the last start of an examination has passed, whose test has no time limit and which states no end for everyone, and 2 candidates are still taking it
- **THEN** its page says that 2 are, without a time limit, and its filled button closes the examination once that is confirmed

#### Scenario: Last candidates of a timed test
- **WHEN** the last start of an examination of a test of one hour has passed, and 2 candidates are still taking it, or 1 who is paused, or who waits to be admitted at another computer
- **THEN** its page says how many are, and its filled button leads to its invigilation

#### Scenario: End for everyone on the page
- **WHEN** a staff member opens the page of an examination that is open until 11:00, and whose `ends_at` is 12:00
- **THEN** it says that it is open until 11:00, and that everyone stops at 12:00, finished or not

### Requirement: Only what an examination has
The page of an examination SHALL lead to its marking while a response awaits a mark, with how many do, and an administrator, who sees the markers beside each other there, also once a response was marked and none awaits a mark. It SHALL lead to its cohort scores where it states one. It SHALL name neither otherwise.

#### Scenario: Examination of multiple choice alone
- **WHEN** an administrator opens a published examination whose questions are all scored by the platform and which states no cohort score, and later one with 4 responses to mark that states one
- **THEN** the page of the first names neither, and that of the second leads to its marking, with the number 4, and to its cohort scores

#### Scenario: Markers compared before the release
- **WHEN** an administrator opens a closed examination whose every essay two markers have marked, and so does a staff member with the marker and the results role
- **THEN** the page leads the administrator to its marking, without a number, and the other not

### Requirement: When a closed examination was open
The list of examinations and the page of a closed one SHALL say from when to when it was open: until its close, where that came before the time stated. Of one that was closed before it opened they SHALL say that it never opened.

#### Scenario: Closed before its time
- **WHEN** an invigilator closes at 10:12 an examination that was to be open from 08:00 to 12:00
- **THEN** its page and the list say that it was open from 08:00 to 10:12

#### Scenario: Published by mistake
- **WHEN** an administrator publishes an examination that opens tomorrow, and closes it at once
- **THEN** its page and the list say that it never opened

### Requirement: Who did not take it after the close
Once an examination is closed, its page SHALL say how many of its candidates did not take it, as its report does: who never entered their access code, who was not admitted, and who had not begun. It SHALL name them, the first ten where they are more, to a staff member whose roles let them read candidates.

#### Scenario: Three who did not take it
- **WHEN** a coordinator opens the page of a closed examination that Eka Putra and Mega Utami never entered and for which Rina Wati waited until the close, and later that of one that 22 candidates never entered
- **THEN** the first says that 3 did not take it and names them, and the second says 22, names 10, and says that there are 12 others

### Requirement: Make-up examination for the absent
From a closed examination, the staff interface SHALL let whoever may enter candidates enter those who did not take it, all or those chosen, in another examination in one step, and leave the first as it is. It SHALL say who of them entered the access code and was not admitted, and, beside each other examination of the same test that is open or to come, who of them it holds, ten at most. It SHALL offer to create that examination, like the first but for its time, and then return to them.

#### Scenario: Make-up examination for three
- **WHEN** a coordinator leaves out Dimas of the three who were absent, and enters the others in the make-up examination, whose one room is "Lab 2"
- **THEN** Eka and Mega each have an entry in "Lab 2" of the make-up examination, and all three stay absent from the first

#### Scenario: One who waited when it closed
- **WHEN** the network fails while Rina waits for admission, the examination closes, and a coordinator opens the make-up of its absent, Dimas, Eka, and Mega
- **THEN** Rina is chosen with them, the page says that she entered the code and was not admitted, and one press enters all 4

#### Scenario: Two entered in a make-up examination before
- **WHEN** a colleague entered Eka and Mega in the make-up examination, and a coordinator opens the make-up of the absent, Dimas, Eka, and Mega
- **THEN** the page says beside that make-up examination that Eka and Mega are entered in it already, and nothing beside the others

#### Scenario: Make-up examination created for the absent
- **WHEN** a coordinator chooses to create a make-up examination while entering the absent, and creates it with the time of the next Wednesday
- **THEN** the screen of the absent is shown again, and offers the draft created before the examinations of other tests

### Requirement: Refused cohort scores stand first
An examination whose last cohort score computation was refused SHALL stand under "Now" for a staff member whose roles let them read its results, SHALL say why in words, and SHALL lead to its cohort scores.

#### Scenario: Cohort scores refused
- **WHEN** an administrator opens the staff interface while a closed examination's last cohort score computation was refused with `source_missing`
- **THEN** the examination stands under "Now", says that its cohort scores could not be computed because one attempt has no value of the outcome standardised or waits for a score it rests on, and leads to its cohort scores

#### Scenario: Refused cohort scores that another must mend
- **WHEN** a staff member holding only the results role opens the examinations, that one, and its cohort scores
- **THEN** each says why they could not be computed, the first two lead on to the cohort scores without a filled button, and the third offers no computation

### Requirement: First examination of an organisation
While an organisation has no examination, its list SHALL say what the first one lacks, a test or candidates, and SHALL lead to it: an author who has no test to the two ways to a new one, with importing one beside it, and anyone else to an author.

#### Scenario: Examinations of a new organisation
- **WHEN** an administrator of an organisation without a test opens the examinations
- **THEN** the page says that an examination needs a test, "New test" leads to the choice between a template and an empty test, and "Import a test" stands beside it

### Requirement: Minutes for which an examination is open
The sentence of a new examination SHALL take a whole number of minutes, from 1 to those of a year, for how long it is open. While the field holds anything else, no examination SHALL be created, and the field SHALL say what it takes, until that is corrected or a length or a last day is chosen in its place.

#### Scenario: Hour and a half entered as 1.5
- **WHEN** a coordinator enters 1.5 as the minutes of a new examination, presses beside the menu that asks for them, and creates the examination
- **THEN** no examination is created, and the menu is open again at the field, which holds 1.5 and says that it takes a whole number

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
The screen that creates an examination SHALL say, before it is created, until when candidates can start, or, where that time has passed, that nobody could. For today it SHALL offer the present time and the usual hours still to come, and SHALL take the present time as today is chosen and the time that was chosen has passed.

#### Scenario: Examination at once
- **WHEN** at 14:05 a coordinator chooses today for an examination that would open at 08:00 for 3 hours
- **THEN** it opens at 14:05, the screen says that candidates can start until 17:05, and offers now, 15:00, and 16:00 as other times

#### Scenario: Examination of this morning
- **WHEN** at 14:05 a coordinator enters 08:00 for an examination of today that is open for 3 hours
- **THEN** the screen says that the time has passed and that nobody could start, and says until when they can once tomorrow is chosen

### Requirement: End of a new examination
The screen that creates an examination SHALL say what ends the test for whoever has started: the one time at which everyone stops, finished or not, or their own. Where neither does, since the test has no time limit and its parts follow no clock, it SHALL say that the examination stays open until the last candidate has finished, and SHALL offer that everyone stops at the last start, with which that end then moves. The settings SHALL say the same at the end for everyone.

#### Scenario: Homework without a time limit
- **WHEN** a teacher chooses a test without a time limit for an examination open from 08:00 to 11:00, lets everyone stop at 11:00, and then has it open for 2 hours in place of 3
- **THEN** the screen says that the examination stays open until the last candidate has finished, then that everyone stops at 11:00, and then at 10:00, which the examination states as its end

#### Scenario: Everyone stops at the last start of a timed test
- **WHEN** a coordinator states that everyone stops at 11:00, until when candidates can start a test of one hour
- **THEN** the screen says that everyone stops at 11:00, finished or not, and not that whoever has started goes on until their own time is over

#### Scenario: No end for everyone in the settings
- **WHEN** a coordinator opens the settings of an examination of a test without a time limit, which states no end for everyone, and enters one
- **THEN** the field for it says at first that the examination stays open until the last candidate has finished, and no longer once the end is entered, and the field for the last start says that whoever has started goes on until they finish

### Requirement: Groups of a new examination
The screen that creates an examination SHALL let one group, several, or all of them be chosen to take it, or nobody yet, and SHALL find groups by a part of their names. It SHALL propose a title that names the test and, where they are at most five and fit, the groups, and SHALL enter the candidates of each group once the examination is created. Of a group that is not entered it SHALL say so by its name, and SHALL enter the others.

#### Scenario: Try-out for two classes
- **WHEN** a coordinator chooses the groups "Class A" and "Class B" and creates an examination of the test "Try-out 1"
- **THEN** it is titled "Try-out 1, Class A, Class B", and holds the candidates of both classes, each once

#### Scenario: Ten classes at once
- **WHEN** a coordinator whose organisation has the groups X-1 to X-10 chooses all of them for an examination of the test "Mars"
- **THEN** one press chooses them, the sentence says "10 groups", and the examination is titled "Mars" and holds the candidates of the ten

#### Scenario: Classes of one year
- **WHEN** an organisation has the classes 1 to 4 of the years X, XI, and XII, and a coordinator who has chosen X-2 looks for "xi-" and chooses all that are found
- **THEN** X-2, XI-1, XI-2, XI-3, and XI-4 are chosen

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
The page of an examination SHALL offer to make another like it, which opens the creation with its settings, cohort scores included, and asks for its time and who takes it anew. It SHALL copy no entry, no room, no access code, no Browser Exam Key, and no time, and SHALL leave as usual what the staff member's roles do not let them state. Given another test, it SHALL state no cohort scores and no `context_values`, since those it had name the outcomes and the variables of the first.

#### Scenario: Make-up examination after a wrong setting
- **WHEN** a coordinator closes an examination published with a wrong attempt limit, presses Make another like this, corrects the limit, chooses the group, and creates it
- **THEN** the draft has every other setting of the first, and none of its entries, codes, or times

#### Scenario: Another examination in Safe Exam Browser
- **WHEN** a coordinator makes another like an examination taken in Safe Exam Browser that lists two Browser Exam Keys
- **THEN** the draft is taken in Safe Exam Browser and lists none, and its settings offer the configuration to compute its own from

#### Scenario: Another examination of another test
- **WHEN** an author who may create examinations makes another like an examination that states a cohort score and a context value, and chooses another test
- **THEN** the creation states every other setting and neither of these, and the examination holds the cohort scores of that test's template, if it has one

### Requirement: Test version of another like an examination
An examination made like another, for its absent too, SHALL begin with the latest version of the test. Where that is another than the examination's, the creation SHALL say so in a sentence, and SHALL offer the one that the examination has beside it.

#### Scenario: Test changed since the examination
- **WHEN** a teacher stores version 2 of a test with a corrected question, and makes another like the examination of version 1, a make-up examination for its absent, and another like it for which they take version 1
- **THEN** each creation says first that it has version 2, changed since that examination, the first two examinations are created with version 2, and the third with version 1

### Requirement: Cohort scores after the release
Once a result is released, the screen of an examination's cohort scores SHALL ask why before it has them computed again on a new scale, and say how many results are released, that their scores and ranks may change, and who passes, and that a score report whose scores change is replaced. Of a changed result whose own scores were refused (`specs/platform/cohort-scoring` "Scale of the first release") it and the results SHALL say so and why, and that the others stand, and it SHALL lead there.

#### Scenario: Computed again after the release
- **WHEN** an administrator presses "Compute them again" of an examination of which 312 results are released
- **THEN** the screen asks why, with the 312 and what may change, and nothing is computed until the administrator has written it and confirms

#### Scenario: Released since the page was read
- **WHEN** an administrator presses "Compute them again" on a page read before a colleague released the results
- **THEN** the screen asks why, with how many results are released, and computes nothing before that

#### Scenario: Changed result whose score is refused
- **WHEN** an administrator opens the results of an examination, of which one was reinstated after the release without the interview that its cohort score counts, and from there its cohort scores
- **THEN** both say that one changed result waits for its cohort scores, since it has no value of the outcome standardised or waits for a score it rests on, and that the others stand, and the second leads to that result

### Requirement: New scale refused for a result
Where the assessment platform refuses to compute the cohort scores again, or to rescore, for a result that lacks a score (`specs/platform/cohort-scoring` "New scale while a counted result lacks a score"), the screen that asked SHALL say that the score is to be given, or the candidate withdrawn, first, and SHALL lead to that result by the name of its candidate.

#### Scenario: New scale while an interview is taken back
- **WHEN** an administrator has the cohort scores computed again of an examination in which the released result of Rina Halim lacks the interview
- **THEN** the screen says that the score is to be given, or the candidate withdrawn, first, and leads to the result of Rina Halim

#### Scenario: Rescored while an interview is taken back
- **WHEN** an administrator rescores that examination with a corrected question, or gives everyone the points of one
- **THEN** the page, or the dialog, says the same, and leads to the same result

### Requirement: Cohort scores read, and taken from a file
The screen of an examination's cohort scores SHALL show where each is written, how and from what it is computed, and its scale. Until the first release it SHALL take a JSON file that lists them from a staff member who may state them, and SHALL show its scores, with those that they change, add, and leave out, before anything is saved. Of a file that is refused it SHALL say what whoever wrote it has to mend.

#### Scenario: Scale with a decimal
- **WHEN** an administrator reads in Indonesian a cohort score with the mean 50 and the deviation 12.5
- **THEN** the screen shows 50 and 12,5

#### Scenario: File in the place of the scores stated
- **WHEN** an administrator chooses a file for a draft that states `PU_STD` with the mean 500 and `PM_STD`, and the file states `PU_STD` with the mean 510 and `BIN_STD`
- **THEN** the screen shows the two of the file, says that `PU_STD` changes, that `BIN_STD` is new, and that `PM_STD` goes, and the draft has them once the administrator presses "Use these scores"

#### Scenario: File that lacks a score
- **WHEN** the test of the draft leaves `PM_STD` to a machine, and the administrator uses a file that states no score for it
- **THEN** the draft keeps the scores it had, and the screen says that the test cannot take those of the file, naming `PM_STD`

#### Scenario: File of something else
- **WHEN** the administrator chooses a file that lists no scores
- **THEN** the field says what file it takes, and the scores stated stay shown

### Requirement: Scores written as a bound
Beside the last computation the screen of an examination's cohort scores SHALL say how many candidates have a score that lay beyond the lowest or the highest that the test allows, and that it is written as that, where any has (`specs/platform/cohort-scoring` "Score beyond the bounds of its outcome").

#### Scenario: Scores beyond what the test allows
- **WHEN** an administrator opens the cohort scores of an examination in which the scores of 3 candidates are written as the maximum of 800
- **THEN** the screen says that those of 3 candidates lay beyond the lowest or the highest that the test allows, and are written as that

### Requirement: Standardised scores of a few candidates
Beside the last computation the screen of an examination's cohort scores SHALL say how many candidates its standardised scores compare (`specs/platform/cohort-scoring` "How many candidates a standardised score compares"), and, where one compares fewer than 30, that it says little.

#### Scenario: Standardised scores of a few
- **WHEN** an administrator opens the cohort scores of a closed examination that 25 candidates took
- **THEN** the screen says that the standardised scores compare 25 candidates, and that among fewer than 30 they say little

### Requirement: How a standardised score is computed
Beside the last computation the screen of an examination's cohort scores SHALL say of each standardised score how it is computed, as the formula with the scale and with the mean and the standard deviation of its source over its cohort (`specs/platform/cohort-scoring` "Mean and deviation of the cohort"), or, where the source does not differ there, that the score is the mean of the scale.

#### Scenario: Mean and deviation of the cohort
- **WHEN** an administrator opens the cohort scores of a closed examination whose score `PU_STD`, on the scale of 500 and 100, was computed from `RAW` over 59 candidates with the mean 6.3898305085 and the standard deviation 2.6038885469
- **THEN** the screen says "Computed as 500 + 100 × (RAW − 6.3898305085) ÷ 2.6038885469", and that these are the mean and the standard deviation of `RAW` over 59 candidates

### Requirement: What goes with the test of an examination
Where another test is chosen for a draft, or for an examination made like one, that holds cohort scores or `context_values`, the staff interface SHALL say beside the test, before anything is saved, how many cohort scores the examination loses, that it takes those of the template of the test chosen, if there are any, and that the values go. It SHALL say so no more once the first test is chosen again.

#### Scenario: Another test for a draft whose cohort scores were changed
- **WHEN** a coordinator chooses another test in the settings of a draft whose seven cohort scores an author changed and whose `context_values` another system stated
- **THEN** the settings say that the examination loses the seven and the values with this test, and nothing is changed until the coordinator presses Save, which leaves it with the other test and none of them

### Requirement: Tests told apart
Where a staff member chooses the test of an examination, the staff interface SHALL say under each title who made the test, where that is known, and when. The settings of a draft, and the list of what its publication fixes, SHALL say so of the test it offers.

#### Scenario: Two teachers' tests of one title
- **WHEN** two teachers each made a test titled "Geography", and one of them chooses the test of an examination and opens the draft
- **THEN** the choice names the maker of each, and the page of the draft names the maker of the one chosen before Publish is pressed

### Requirement: Examinations told apart
Where a staff member chooses one of several examinations, as for a move or an assignment, the staff interface SHALL give when each opens beside its title, which a make-up examination may share. For a candidate who goes on to another examination, it SHALL name the test of each too, SHALL offer those of the same test first, and SHALL leave out those that are closed or whose hours have passed.

#### Scenario: Make-up examination of the same title
- **WHEN** a coordinator moves a candidate, and two examinations that open on two days have the title "Mars"
- **THEN** the choice names each with its day and time

#### Scenario: Make-up examination among those of a term
- **WHEN** a coordinator enters the absent of a mathematics examination on 12 January, while a physics examination opens on 18 January, make-up examinations of the same test open on 20 and 28 January, and one of 4 January was never closed
- **THEN** the choice offers the two of the same test in order of their days, then the physics examination, each with its test, and not the one of 4 January

### Requirement: Assignment to the examination where a candidate goes on
Where a candidate goes on to another examination and only an administrator can assign the staff member to a room of the one chosen (`specs/platform/assignments` "Room given within the assignments"), the staff interface SHALL say so as it is chosen, before it asks for a room or a reason. Where they are assigned to some of its rooms, it SHALL offer those alone.

#### Scenario: Make-up examination of somebody else
- **WHEN** a coordinator who is assigned to "Ujian Nasional" alone opens the move of a room of it that went dark, and chooses "Ujian Susulan", which an administrator created with "Lab 2" and "Lab 3"
- **THEN** the page says that they are not assigned to "Ujian Susulan", and to ask an administrator to assign them to it or to one of its rooms

#### Scenario: One's own room of the make-up examination
- **WHEN** an invigilator who is assigned to "Lab 3" of the make-up examination chooses it for a candidate, and moves them
- **THEN** the page names "Lab 3" as the room, and not "Lab 2", and the candidate has an entry there

### Requirement: Files of an examination by its title
Each list, workbook, and archive that the staff interface saves of an examination SHALL have the examination's title in its name, and that of one room its room too, with a hyphen for what the name of a file may not hold.

#### Scenario: Results of two subjects
- **WHEN** a teacher downloads the results of "Mathematics XI, mid-term" and of "Physics XI, mid-term"
- **THEN** the names of the files begin with "results Mathematics XI, mid-term" and "results Physics XI, mid-term"

#### Scenario: Class with a slash in its name
- **WHEN** a teacher downloads the results of "XI/2: Kimia"
- **THEN** the name of the file begins with "results XI-2 - Kimia"

### Requirement: Settings of an examination by when they act
The staff interface SHALL show the settings of an examination in groups, in the order in which they act on a candidate: where it is taken; admission; the question screen; marking; results; cohort scores; and the score board. Those that the publication or the close fixed (`specs/platform/examinations` "Changes to a published examination") SHALL stand together after them, each with its value, and any other that the staff member may not change in its place, with the reason.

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

#### Scenario: Settings of a published and of a closed examination
- **WHEN** a coordinator looks up in the settings of a published examination how often each candidate may take it and who marks it, and after its close also when it opened and closed
- **THEN** each is said with its value, and no control offers to change it

#### Scenario: Support offered through the API
- **WHEN** a coordinator turns high contrast on in the settings of a draft examination whose `offered_supports`, stated through the API, offer larger text at 24 points and a line reader
- **THEN** the examination offers the three, the text still at 24 points, and another made like it does too

#### Scenario: Settings after the first release
- **WHEN** an administrator opens the settings of a closed examination one of whose results is released
- **THEN** what its candidates read, its rank, with its cut and whether candidates see it, and its cohort scores are shown with the reason that results are released, and no control changes them

#### Scenario: Close before the first release
- **WHEN** an administrator opens the settings of a closed examination before the first of its results is released, and again after
- **THEN** they say first that the scores and answers that candidates see, and the rank, can be changed until then, and no longer after

#### Scenario: Published while its settings are changed
- **WHEN** a coordinator changes the title of a draft and how often each candidate may take it, a colleague publishes it, and the coordinator saves twice
- **THEN** the interface says that the examination is published, shows how often each may take it among what no longer changes, and saves the title

#### Scenario: Solutions shown after all
- **WHEN** an administrator lets the candidates of a published examination, who read their score, read the solutions too
- **THEN** the change is saved, and they read the solutions once the examination is closed and their results are released

### Requirement: Choice changed back where it was made
Until the settings of an examination are saved, each choice made in them SHALL be able to be changed back where it was made, which SHALL give back what was entered under it and what it changed of the other settings. Making a choice SHALL leave the focus on it.

#### Scenario: Setting changed and changed back
- **WHEN** an administrator unticks the score board of a published examination and ticks it again, and turns the times of the parts of a draft off and on
- **THEN** each check box keeps the focus, the board is on, and each part has the times it had

#### Scenario: Admission changed and changed back
- **WHEN** a coordinator who may not release results has an invigilator admit in a draft whose results are released as each attempt ends, and then chooses the access code alone again
- **THEN** the results are released as each attempt ends

### Requirement: What depends on the test shown with the rest
The form of an examination SHALL be shown once the test is read or refused, with all that depends on it, so that nothing moves what is about to be pressed; a refusal SHALL be said where the scores to rank by would stand. The sections of a result that were cut short SHALL take their place before their titles are read.

#### Scenario: Settings shown whole
- **WHEN** the examination is read, and its test, which has two parts, 2 seconds later
- **THEN** the screen says after 1 second that it is loading, and the form is shown once the test is read, with the times of its parts in it

#### Scenario: Settings of a test that cannot be read
- **WHEN** the test is refused with 503
- **THEN** the form is shown, says where the scores to rank by would stand that the service cannot be reached, and offers to read them again

### Requirement: Supports for every candidate in the same words
The settings of an examination SHALL offer supports to every candidate by the fields and in the words of the form of access needs, without time, breaks, and the language of the interface.

#### Scenario: Same words in the settings
- **WHEN** an administrator opens the supports offered to every candidate in the settings of an examination
- **THEN** each support the form of a candidate offers stands there in the same words, and no field for time, breaks, or the language of the interface does

### Requirement: Limit of breaks on the examination's form
The form of an examination SHALL offer the limit of breaks beside its times, saying whom it concerns, and the page of an examination SHALL show what "Time that does not fit before the end" of `specs/platform/attempt-settings` tells, with the earliest end that would be enough.

#### Scenario: More time than a published examination has left
- **WHEN** a candidate entered in a published examination that ends at 11:00 is given more time, by which they would finish by 12:00, and an administrator opens the page of the examination
- **THEN** it says that 1 candidate may not finish before 11:00, and offers to let everyone stop at 12:00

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

### Requirement: Scores of a rank by their names
The settings of an examination SHALL offer each score of its test that a rank can compare once, and SHALL call it, and the outcome its cut asks for, by the label the test gives it, or else by the title of the test part or section it is the score of; `SCORE` is then the total, and a boolean `PASS` whether the candidate passed. Where two have the same name, each SHALL say which sections it is the score of, or, where it is of none, its identifier.

#### Scenario: Outcomes of a rank by their labels
- **WHEN** a test declares `TOTAL` labelled "Total score", `MATH_1` and `MATH_2` both labelled "Mathematics", and `SCORE` and the boolean `PASS` without a label
- **THEN** the settings offer "Total score", "Mathematics (MATH_1)", "Mathematics (MATH_2)", "Total", and "Passed"

#### Scenario: Scores that candidates do not read
- **WHEN** an author assembles a test of the sections "Reading" and "Listening" without scores for candidates, and it is offered
- **THEN** the settings offer "Total", "Reading", and "Listening" to rank by, and no identifier such as `S1`

#### Scenario: Sections of one title
- **WHEN** a test has two test parts of two sections each, the first of which is titled "Grammar" in both
- **THEN** the settings offer "Grammar (section 1)" and "Grammar (section 3)" to rank by

#### Scenario: Scores that are one
- **WHEN** a teacher makes the test "Ulangan Matematika 7" of 20 pasted questions, whose one test part and one section have that title too, and offers it
- **THEN** the settings offer the total to rank by, and no other score

### Requirement: Settings that need the test
Until a test is chosen, the settings of a new examination SHALL say beside the rank, and at the times of the test parts, that the test is to be chosen first.

#### Scenario: Settings opened before a test is chosen
- **WHEN** a coordinator opens the other settings of a new examination and has chosen no test
- **THEN** the rank and the times of the parts say "Choose the test first.", and nothing asks for a score to rank by

### Requirement: Score chosen for the rank
While a score is chosen to rank by and not added to the rank, the settings SHALL say so beside the button that adds it, SHALL NOT be saved, and SHALL lead a press that would save them to that button.

#### Scenario: Score chosen and not added to the rank
- **WHEN** a coordinator chooses "S2" to rank by, saves the settings, and then adds it and saves them again
- **THEN** the first press saves nothing and gives the focus to the button that adds a score, beside which stands that "S2" is not in the rank yet, and the second saves a rank by "S2"

### Requirement: Results that count for a cut
Where the test of an examination states whether something holds of a result, such as that the candidate passed, the settings of a cut SHALL offer to count only the results of which it holds, and SHALL begin with any result. While any result counts, they SHALL say that a candidate who did not pass can be within the cut too.

#### Scenario: Cut beside a pass mark
- **WHEN** a coordinator states a cut for the rank of a test with a pass mark, and then chooses "Passed" for the results that count
- **THEN** the settings say first that a candidate who did not pass can be within the cut too, and no longer after the choice

### Requirement: Rank that is full
Where the rank of an examination compares as many scores as it may, or every score of the test, its settings SHALL say so beside the button that adds one, and a screen reader SHALL say it as the last is added. The button SHALL keep the focus and SHALL add nothing more.

#### Scenario: Fifth score of a rank
- **WHEN** an invigilator adds a fifth score to a rank, of a test that declares six
- **THEN** "Rank by 5 scores at most." stands beside the button, which has the focus, and no score is offered

#### Scenario: Every score of the test in the rank
- **WHEN** an invigilator adds both scores of a test that declares two to a rank
- **THEN** "Every score of the test is in the rank." stands beside the button, which has the focus

### Requirement: Quit password in the staff interface
The invigilation screen of an examination taken in Safe Exam Browser, and its settings beside the configuration, SHALL show the quit password (`specs/platform/safe-exam-browser` "Reading the quit password") to a staff member whose roles give `invigilation:write`, once they ask for it, and SHALL say before that that the audit trail names who reads it. It SHALL be shown as the browser takes it, and SHALL be hidden again at a press.

#### Scenario: Password read on the invigilation screen
- **WHEN** an invigilator opens the invigilation screen of an examination taken in Safe Exam Browser, and presses the control that shows the quit password
- **THEN** no request asked for the password before the press, and the screen shows it after, with where the browser asks for it

#### Scenario: Password hidden again
- **WHEN** the invigilator presses the control again
- **THEN** the screen no longer holds the password

### Requirement: Settings that reach what candidates have
Before they are saved, the settings of an examination SHALL say what a change does to what candidates have already: that another title withdraws the score reports issued so far, that reports turned off leave those valid (`specs/platform/score-reports` "Report withdrawn when its values change", "Reports turned off"), and that a Browser Exam Key taken out of a published examination pauses whoever writes in the version of the browser that computes it.

#### Scenario: Title changed once score reports are issued
- **WHEN** an administrator writes another title in the settings of an examination whose released results are issued as score reports
- **THEN** the settings say that each report issued so far is withdrawn, and one with a new number takes its place, and say nothing of it where no result is released or none is issued as a report

#### Scenario: Score reports turned off once some are issued
- **WHEN** an administrator turns off the score reports of an examination whose released results were issued as reports
- **THEN** the settings say that those issued stay valid until something they show changes, and are then withdrawn without another in their place

#### Scenario: Browser Exam Key taken out
- **WHEN** an invigilator takes one of two keys out of the settings of a published examination
- **THEN** the settings say that whoever writes in its version is paused, and goes on only in a version whose key is listed, once an invigilator resumes them

### Requirement: What a publication fixes
Before Publish, the page of a draft SHALL name with its value each setting that the publication fixes: always the test, the attempts, who lets candidates in, when they see their result, and who marks, and any other that is not as usual, but for the time of solutions that its test does not allow (`specs/platform/staff-interface/results` "Solutions that the test does not allow"); and SHALL lead from there to the settings.

#### Scenario: Wrong admission seen before the publication
- **WHEN** a coordinator opens the page of a draft that nobody has to let candidates into, and that they meant to be invigilated
- **THEN** the list above Publish says that a code alone lets candidates in, and a link beside it opens the settings

#### Scenario: End that waits for every answer
- **WHEN** a coordinator opens the page of a draft whose end waits for every answer
- **THEN** the list above Publish says that candidates can end the test only once every question is answered, and that until then it ends at a time limit or when everyone stops, where there is one

### Requirement: Shared items before the publication
The page of a draft examination, and the confirmation of its publication, SHALL name each examination that the assessment platform returns as sharing items with it (`specs/platform/examinations` "Items shared with another examination"), with when it opens: one that offers the same version of the same test as such, and any other with the number of those items and, to a staff member who reads the item bank, the titles of the first of them. Where they are 20, it SHALL say so, and which these are.

#### Scenario: Afternoon examination about to be published
- **WHEN** an administrator publishes the afternoon examination that shares 2 items with the morning examination
- **THEN** the confirmation names the morning examination, 2 questions, and their titles before the administrator confirms

#### Scenario: Second session about to be published
- **WHEN** a coordinator opens the page of the draft "Tryout UTBK, session B", which offers the same test as the published "Tryout UTBK, session A"
- **THEN** the page names "The same test as Tryout UTBK, session A", with when that opens, and no question

#### Scenario: Test given every year under one title
- **WHEN** a teacher opens the page of a draft whose test was given in December 2025 and in December 2026, each time as "PAS Biologi XI"
- **THEN** the page names "PAS Biologi XI" twice, each with the date and the time at which it opened

#### Scenario: Questions that many examinations can show
- **WHEN** a coordinator opens the page of a draft whose questions 30 other examinations can show
- **THEN** the page names 20 of them, and says that these are those with a question annulled, then those that open last

### Requirement: Annulled questions before the publication
Where a question of a draft is annulled in an examination that shares it (`specs/platform/examinations` "Shared items annulled in another examination"), the page of the draft and the confirmation of its publication SHALL say so beside that examination, with the titles of the questions to a staff member who reads the item bank, and, to one who may change the examination, that they are to be corrected or exchanged before the publication.

#### Scenario: Question annulled in session A
- **WHEN** a coordinator opens the page of the draft of session B, which offers the same test as session A, in which "Kinship" was annulled
- **THEN** the page names "Kinship" as annulled in session A, and says after it to correct or exchange it before publishing

#### Scenario: Annulled question seen from one room
- **WHEN** an invigilator assigned to one room of session B opens that page
- **THEN** it says that 1 question was annulled in session A, and does not ask them to correct or exchange it

### Requirement: Corrected content before the publication
Where the test of a draft holds content in an earlier version than there is (`specs/platform/examinations` "Content of a draft with a later version"), its page and the confirmation of its publication SHALL name it by kind, with titles to who reads the item bank, and the button of the confirmation SHALL say that it publishes without it. To who may change the draft and write content, the page SHALL first offer to give the draft a next version of the test, which holds the latest.

#### Scenario: Question corrected before anybody sat
- **WHEN** a teacher opens the page of a draft whose test holds "Question 4" and the passage "Moons" in the version before each was corrected, which no other examination has, and presses the button that publishes it
- **THEN** the page and the confirmation name the question and the passage, each as what it is, the one filled button of the page takes the corrections, and that of the confirmation says that it publishes without them

#### Scenario: Corrections taken in one press
- **WHEN** they press the button that takes them, once where the test was assembled and once where it was imported
- **THEN** the test has a next version with the corrected question in its place and the corrected passage, the draft offers it, the page names no correction, and it says of the assembled one alone that each question for which no version was chosen is in its latest

#### Scenario: Passage alone corrected
- **WHEN** they press it where the passage of an imported test is all that was corrected
- **THEN** the draft offers a next version of the test, which presents the corrected passage

#### Scenario: Question set changed
- **WHEN** they press it after a question was taken out of a question set of the test
- **THEN** the draft offers a next version of the test, which holds the set without the question

#### Scenario: Correction that gives other points
- **WHEN** they press it where an imported test holds a question set that gives other points since, and a passage that was corrected
- **THEN** the draft offers a next version of the test with the corrected passage and the set as it was, and the page names the set as not taken, and says why and what to do

#### Scenario: Correction whose points are not known
- **WHEN** they press it for a corrected question of an imported test that declares no maximum for its `SCORE`
- **THEN** the draft offers a next version of the test, which holds the question, and the page names it, says that its points were not compared, and asks to check them

#### Scenario: Correction for a test that takes none here
- **WHEN** they press it for a corrected question of an imported test whose document names a picture of its package
- **THEN** the page says that its questions cannot be exchanged here, why, and to exchange them in the program the test came from, and neither the test nor the draft has changed

#### Scenario: Corrected question of a question set
- **WHEN** they press it where the test holds the question in a question set alone, which has no later version
- **THEN** the page of the question opens, which leads to changing the set and then the test, and neither the test nor the draft has changed

#### Scenario: Corrections read by a coordinator
- **WHEN** a coordinator who writes no content opens the page
- **THEN** it says that an author can put the correction into the test, and offers no button for it

### Requirement: Content put back before the publication
Where the latest version of what the test of a draft holds is an earlier one again, its page and the confirmation of its publication SHALL name it apart from what was corrected, with both versions, and SHALL say whether a later version of the test has it. Taking the corrections SHALL leave it as the test has it, but for a passage, of which the page SHALL say that a new version of the test takes it. The page SHALL offer to take it by a button of its own, which is not filled.

#### Scenario: Older package imported before anybody sat
- **WHEN** the key of "Question 4" and that of "Question 7" are corrected, the test of a draft holds both corrections, the package of before is imported again, "Question 3" is corrected, and an author opens the page of the draft and takes the correction
- **THEN** the page names "Question 4" and "Question 7" as put back, each with its latest version and the one that it is again, the next version of the test holds "Question 3" corrected and the two as before, and a button apart takes the two

#### Scenario: Later version of the test with a question put back
- **WHEN** the package imported again gave the test a next version too, and the author opens the page of the draft
- **THEN** it says of each question put back that the later version of the test has it, and the button that takes this version is not filled

### Requirement: Later version of the test before the publication
Where the test of a draft has a later version than the draft offers, whatever was changed in it, the page of the draft and the confirmation of its publication SHALL say so, with both numbers, and the page SHALL offer who may change the draft to take the latest.

#### Scenario: Test changed while its draft waited
- **WHEN** an author stores version 2 of a test, and a coordinator opens the page of a draft that offers version 1, presses the button that publishes it, cancels, and takes version 2
- **THEN** the page and the confirmation say that the draft has version 1 and that version 2 is the latest, and neither says so once the draft offers version 2

### Requirement: Corrections after the publication
While what was corrected since an examination, or annulled in another one, is not in force in it (`specs/platform/rescoring` "What was corrected since an examination"), and it is published, or its candidates read results that no release of staff holds back, its page SHALL name it to who may rescore it, and lead to the rescoring, or, of a question set, to making another like it. It SHALL name a version that is an earlier one again as such, and leave out what the count of a release does.

#### Scenario: Practice test whose key was corrected elsewhere
- **WHEN** an administrator opens the page of a practice test on sale, of an examination some of whose results are released, and of a closed one with none released, each of which holds the version of a question before it was corrected
- **THEN** the first two name the question and lead to rescoring, and the third leaves it to the confirmation of the release

#### Scenario: Passage and question set changed while an examination is open
- **WHEN** an administrator opens the page of a published examination none of whose results is released, once a passage of its test is corrected and a question is taken out of a question set of it, and again once the test holds the passage
- **THEN** both times it says that whoever begins still reads the earlier version of the passage, and leads to rescoring, and that the examination goes on with the questions of the set as they were, and leads to making another like it

#### Scenario: Picture of the instructions while an examination is open
- **WHEN** an administrator opens the page of a published examination once a package was imported again in which a picture that the instructions of its test show is another
- **THEN** the page says that whoever begins still gets the earlier one, and leads to rescoring

#### Scenario: Question put back while an examination is open
- **WHEN** an administrator opens the page of a published examination once a question of it was put back to version 1, which never scored it, another to version 1, which a rescoring of it replaced, and a third was given another title
- **THEN** the page names the first and the second, each as put back and the second to a version that a rescoring here replaced, and leads to rescoring

### Requirement: Papers of unequal worth before the publication
The page of a draft examination SHALL say from how many to how many points its candidates' papers are worth, where they differ, and by which sections. It SHALL offer a staff member who may change the draft and write content to score it out of 100, which gives the draft a next version of the test, or, where the test has a later version already or a pass mark in points, opens the change of the test.

#### Scenario: Essays of unequal points before the publication
- **WHEN** a coordinator who is an author too opens the page of a draft whose papers are worth 18 to 23 points and presses "Score out of 100"
- **THEN** the test has a next version with the same sections and a score out of 100, the draft offers it, and the page says nothing more of the points

#### Scenario: Pass mark in points
- **WHEN** they press it where the test has a pass mark of 12 points
- **THEN** the change of the test opens, and neither the test nor the draft has changed

#### Scenario: Answer lost once the version is stored
- **WHEN** the connection fails once the version is stored, before the page learns of it, and they press "Score out of 100" again
- **THEN** the draft offers that version, and the test has no other

#### Scenario: Draft given another test meanwhile
- **WHEN** they press it, the change of the draft is refused since a colleague has given it another test, whose papers are of unequal worth too, and they press it again
- **THEN** that other test has a next version scored out of 100, and the draft offers it

### Requirement: Draw before the publication
Where a section of its test gives each candidate some of its questions, and the examination ranks its candidates or passes them, the page of a draft SHALL say to a staff member who may change the examination that the draw can decide who passes or ranks higher if some questions are harder than others, and to put easy and hard ones in sections of their own, whatever the papers are worth.

#### Scenario: Draw that can decide who passes
- **WHEN** a coordinator who is an author too opens the page of a draft whose papers are worth 18 to 23 points, once with a rank, once with a pass mark, and once with neither, and has it scored out of 100
- **THEN** the page says the first two times alone that the draw can decide who passes or ranks higher, before and after

#### Scenario: Draw of questions of the same points
- **WHEN** they open the page of a ranked draft whose section gives each candidate 10 of 20 questions of 1 point each
- **THEN** the page says it too, and says nothing of what the papers are worth

#### Scenario: Draw seen from one room
- **WHEN** an invigilator assigned to one room opens that page
- **THEN** it says nothing of the draw

### Requirement: Examination without a candidate
While an examination that is not closed has no entry, its page SHALL say to a staff member who may add entries that nobody takes it yet, and SHALL lead them to do so first. The page of such a draft SHALL also offer to publish it without candidates, saying that they can be added until it closes.

#### Scenario: Draft without a candidate
- **WHEN** an invigilator opens a draft with no entry
- **THEN** its page says that nobody takes it yet, its one filled button leads to adding candidates, and another publishes it without them

#### Scenario: Open examination without a candidate
- **WHEN** an invigilator opens a published examination with no entry, before it opens and once it is open
- **THEN** its page says each time that nobody takes it yet and leads to adding candidates, and says of no candidate that they have a code

### Requirement: Examination without a candidate of one's own
While an examination that is not closed has entries, and none that a staff member's assignments cover, its page SHALL say to one assigned to a room of it that nobody is in that room yet, and lead them to add candidates to it where they may. To one with no assignment to it, its page and that of its candidates SHALL say that they see the candidates of the rooms they are assigned to, and who assigns them to one, and SHALL offer no candidate to add.

#### Scenario: Invigilator of no room of it
- **WHEN** an invigilator with no assignment opens a published examination whose 40 candidates are in "Lab 2" and "Lab 3", and then the page of its candidates
- **THEN** both say that they see the candidates of the rooms they are assigned to and that an administrator assigns them to one, and neither says that nobody takes it, nor a number of candidates, nor offers a candidate to add

#### Scenario: Invigilator of an empty room
- **WHEN** the invigilator assigned to "Lab 9" opens that examination
- **THEN** its page says that nobody is in their room yet, and its filled button leads to adding candidates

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

### Requirement: Code replaced while somebody writes with it
Before a code is replaced with which an attempt is open, the staff interface SHALL say that somebody takes the test with it and goes on, and SHALL offer to stop them where it is not the candidate, with what becomes of their answers and of the time (`specs/platform/entries` "Somebody else who has started with the code"). It SHALL ask anew where that has changed by the time the replacement is confirmed ("What a confirmation told still holds" of `specs/platform/staff-interface/actions`).

#### Scenario: Somebody else who has started
- **WHEN** an invigilator has the access codes open before anybody has entered, somebody else starts with the code of Budi Santoso, and the invigilator presses "Replace", confirms, and is told of it
- **THEN** the code is replaced once the invigilator has ticked that it is not Budi Santoso and confirmed again, and the request puts out whoever writes

### Requirement: Size of the QR code on a slip
Whatever else a slip says or holds, its QR code SHALL be printed 96 CSS pixels wide with its border, which is 25 millimetres on paper, so that the camera of a phone reads it.

#### Scenario: Slip with a photo and several groups
- **WHEN** an invigilator prints the slip of a candidate whose photo is held and who is in the groups "XI IPA 1", "Olimpiade Matematika Kabupaten", and "Bimbingan Intensif UTBK"
- **THEN** its QR code is 96 CSS pixels wide, the photo stands above it as wide, and the name and the groups stand beside both

### Requirement: Access codes of one group
The screen of the access codes SHALL name each candidate's groups, as SHALL the slips printed from it. Where some of its codes are of a group and others are not, it SHALL offer to show those of one group, such as a class, or of none, and SHALL then print and save those alone, naming the choice in the name of the file. The slips that entering or moving candidates gives name no group.

#### Scenario: Slips of one class
- **WHEN** the codes of an examination are those of Budi in "XI IPA 2", Citra in "XI IPA 1", and Dimas in "XI IPA 1", and an invigilator chooses "XI IPA 1"
- **THEN** the screen lists the codes of Citra and Dimas, offers to print 2 slips, each of which names "XI IPA 1", and saves a workbook of those 2, whose name ends in "XI IPA 1"

#### Scenario: Slips of those in no class
- **WHEN** Citra is in "XI IPA 1", Dimas and Eka are in no group, and an invigilator chooses those in none
- **THEN** the screen lists the codes of Dimas and Eka, prints 2 slips, and saves a workbook of those 2, whose name ends in "In no group"

#### Scenario: Examination of one class
- **WHEN** every candidate of an examination is in the group "XI IPA 1", and none in another
- **THEN** the screen offers no choice of a group

### Requirement: Link of one candidate
Beside each access code, the staff interface SHALL offer to copy the link that enters with it, as for a buyer who is handed theirs at once, and SHALL say whose link was copied, or that the browser did not let it.

#### Scenario: Link handed to a buyer
- **WHEN** an invigilator copies the link beside the access code of Budi, and pastes it into a message
- **THEN** the message holds the address that the QR code of Budi's slip holds

### Requirement: Photo on the slip
Where the organisation holds photos, a slip printed by a staff member whose roles give `admission:write`, in the time of `specs/platform/candidates` "When a photo is shown", SHALL hold the photo that the candidate's record holds. One printed otherwise SHALL say from when the photo is printed, unless the record is known to hold none or the examination is closed. Since each read of a photo is recorded, the staff interface SHALL read them only as slips are printed, and only those that are held.

#### Scenario: Slips the day before
- **WHEN** an invigilator prints at 15:00 the slips of an examination that opens at 07:00 the next day, in an organisation that holds photos
- **THEN** each slip holds the candidate's photo

#### Scenario: Slips printed two days before
- **WHEN** an invigilator prints the same slips two days before
- **THEN** each slip says that the photo is printed from 07:00 the day before the examination, but for that of a candidate whose record holds none, and none holds a photo

#### Scenario: Slips after the close
- **WHEN** an invigilator prints the same slips the day after the examination was closed
- **THEN** no slip holds a photo, or says from when it is printed

#### Scenario: Code looked up on the day
- **WHEN** an invigilator opens the access codes of that examination on its day, and copies the link of one candidate
- **THEN** no photo is read

### Requirement: Slips printed once they are complete
The staff interface SHALL print slips once their QR codes and photos have loaded. Where some did not, or none has come for 10 seconds, it SHALL say before the print how many slips would lack the photo and how many the QR code, and SHALL let the staff member load those again, print the slips without them, or print nothing.

#### Scenario: Photos that come slowly
- **WHEN** an invigilator prints 3 slips, whose photos come after 6 seconds, after 12, and not at all, and prints them all the same once asked
- **THEN** the staff interface says 10 seconds after the second has come that 1 slip would be printed without the photo, prints nothing until then, and then the slips with the first two photos

#### Scenario: Photo loaded again before the print
- **WHEN** an invigilator prints 3 slips, of which one's photo does not load and one's candidate record holds none, and has what is missing loaded again
- **THEN** the staff interface says that 1 slip would be printed without the photo, asks again for that photo alone, and prints the slips with it

#### Scenario: QR code that does not load
- **WHEN** an invigilator prints 3 slips while the connection is lost before the code that draws QR codes has loaded, and has it loaded again once the connection is back
- **THEN** the staff interface says that 3 slips would be printed without the QR code, and then prints each with it

### Requirement: Room of those who are added
The list of the candidates of an examination SHALL ask for a room where a group, or a candidate found, is chosen to be entered, and SHALL keep it for those entered next. For a staff member who is assigned to rooms of the examination and not to the whole of it, that SHALL be the first of theirs until they choose another, and SHALL be the room of each candidate they enter by a list that names none, which the interface says before it enters them, so that they see whom they enter.

#### Scenario: Group and one more in a room
- **WHEN** an invigilator assigned to "Lab 2" enters that room where they choose a group, and then finds one more candidate and adds them
- **THEN** the group and the candidate are entered in "Lab 2"

#### Scenario: Room of one's own not chosen
- **WHEN** an invigilator assigned to "Lab 2" alone finds a candidate and adds them, and enters a list of 3 others that names no room
- **THEN** the interface says before the list is entered that those without a room go to "Lab 2", and all 4 are entered there, and stand among the candidates entered

### Requirement: What a test needs is said beforehand
Of a test that needs scores from elsewhere of each candidate, or lets each choose parts of it, the staff interface SHALL say so, with the label and the range of each score, on the screen of the test where it was imported, where an examination of it is made, and above the candidates of one. It SHALL say nothing of a test that needs neither.

#### Scenario: Test that needs the score of an earlier stage
- **WHEN** an administrator makes an examination of a test that takes "Nilai SKD", from 0 to 550, and lets each candidate choose parts
- **THEN** the screen reads "Each candidate needs Nilai SKD, from 0 to 550. Each candidate chooses the parts they take."

### Requirement: Candidates of an examination from a list
The candidates of an examination SHALL be saved as a file with the number, name, and room of each shown, the scores from elsewhere that the staff member may enter, and the parts chosen, named as the test does, or by identifier where it names two alike; while there are none, as a list to fill in. It SHALL be taken back as `specs/platform/staff-interface/actions` "Lists entered from a file" states, with each value that would change, from what to what, and how many the button enters and changes.

#### Scenario: List saved, corrected, and entered
- **WHEN** an administrator saves the list of 3 candidates, writes 387 in the place of 377 for Budi, and 366 for Citra, who has no "Nilai SKD", and enters the file
- **THEN** the screen shows "377 becomes 387" for Budi and "Nothing becomes 366" for Citra, says that 1 line says what is there already, and enters the list once "Change 2 scores" is pressed

#### Scenario: Candidate without an interview in the list
- **WHEN** an administrator enters a list in which `-` stands under "Nilai wawancara" for a candidate who missed the interview
- **THEN** the screen shows "Nothing becomes No Nilai wawancara", and once the list is entered the candidate's result waits for no such score

#### Scenario: First list of an examination
- **WHEN** a coordinator enters a list of 2 candidates in an examination without any
- **THEN** the page shows both, offers the list of them as a file, and no longer the empty one to fill in

#### Scenario: Scores and parts of one name in a list
- **WHEN** the test calls two scores from elsewhere "Nilai SKD" and two of its parts "Fisika", and an administrator saves the list of a candidate who chose the second part, and enters it as it is
- **THEN** both scores and the second part are entered as they were

#### Scenario: List of candidates with faults
- **WHEN** an administrator enters a list with 4000 as "Nilai SKD", from 0 to 550, a part "Psikotest" where the test has "Psikotes", the number P001 twice, and another name than is registered for P002
- **THEN** the screen shows each of the four with its line, what stands there, and what may, and enters nobody

#### Scenario: Released scores in a list
- **WHEN** an administrator enters a list that changes 2 scores whose results are released
- **THEN** the screen asks once why they change, and sends the reason with the list

#### Scenario: List longer than one request takes
- **WHEN** an administrator enters a list of 1,001 candidates, the last of whom is registered under another name
- **THEN** the screen shows the fault at line 1,002, and enters nobody

### Requirement: Way to the list that makes groups
Where a new examination is to be given to a group and there is none yet, and where the list entered for an examination has a column of groups, which it does not take, the screen SHALL lead whoever may enter candidates to where a file gives them groups.

#### Scenario: Examination before any group
- **WHEN** an administrator of an organisation without a group creates an examination and opens the choice of who takes it
- **THEN** it says that a file of candidates makes groups, with a link to where one is entered

#### Scenario: List with a column of classes
- **WHEN** an administrator enters the school's list for an examination, with a column "Kelas"
- **THEN** the screen names the column as not read, says that classes come from the list under "Candidates", and leads there

### Requirement: How many candidates an examination has
Where the page of an examination, the list of its candidates, and its invigilation say how many candidates it has, they SHALL count nobody who was withdrawn. The list SHALL show them all the same.

#### Scenario: One of two withdrawn
- **WHEN** an invigilator withdraws Budi from an examination of Ani and Budi, opens the list of its candidates, and opens its invigilation while Ani writes
- **THEN** the list says "1 entered" above both, and the invigilation says "1 of 1 is writing."

### Requirement: Who still lacks a score or a part
The list of the candidates of an examination SHALL say how many who are not withdrawn have none of each score that its test needs from elsewhere, and, where the test has no part but those that candidates choose, how many have chosen none, and SHALL show them alone on request. The screen that publishes the examination SHALL say it too, and how many candidates take how many of the parts they choose, and SHALL offer the publication all the same.

#### Scenario: Two candidates without the score
- **WHEN** an administrator opens the list of 4 candidates, of whom one has 398 as "Nilai SKD", two have none, and one, withdrawn, has none either, has those without it shown alone, and saves the list
- **THEN** the screen says that 2 have no Nilai SKD yet, and the list and the file hold those two

#### Scenario: Publication before every score is there
- **WHEN** an administrator opens a draft with 500 candidates, of whom 12 have no "Nilai SKD", 485 take 2 parts, 3 take 1, and 12 chose none
- **THEN** the screen says so in those numbers, and publishes the examination when asked to

#### Scenario: Two candidates without a part
- **WHEN** an administrator opens the list of 3 candidates of a test whose every part is one that they choose, of whom two have chosen none, has those shown alone, and then opens the screen that publishes the examination
- **THEN** the list says that 2 have chosen no part yet and that the test has no other, and holds those two, and the other screen says the same

### Requirement: One candidate of an examination
The list of the candidates of an examination SHALL lead from each to a screen of their own. It SHALL take, until the examination is closed, their room, the parts they choose, by their titles, and the time of their own, and each score that the test needs from elsewhere (`specs/platform/access` "What a test needs of each candidate"), by its label and with its range, and SHALL save them with one press. It SHALL ask for nothing that the test does not need.

#### Scenario: Score, part, and room of one candidate
- **WHEN** an administrator enters 412 as "Nilai SKD", from 0 to 550, for Fitri Handayani, chooses "Psikotes tambahan", enters the room "Sabtu pagi", and presses Save
- **THEN** all three are saved, and the list shows "Sabtu pagi" and "Psikotes tambahan" under the name, and 412 at the end of the row

#### Scenario: Score beyond its range
- **WHEN** an administrator enters 4000 as "Nilai SKD", from 0 to 550, and another room, and presses Save
- **THEN** the screen says beside the score that it is a number from 0 to 550, and saves neither

#### Scenario: Test that needs nothing of its candidates
- **WHEN** an invigilator opens the screen of a candidate whose test takes no score from elsewhere and has no part to choose
- **THEN** the screen offers their room and the time of their own alone

### Requirement: Candidates who did not come
The list of the candidates of an examination, and the screen of one of them, SHALL say of a candidate who has not entered that they are not here yet, and SHALL say that they were absent once the examination is closed.

#### Scenario: Candidate who never came
- **WHEN** an invigilator opens the candidates of a closed examination whose candidate Ani never entered
- **THEN** the row of Ani says "absent", where it said "not here yet" before the close

### Requirement: What changes after the start of one candidate
The screen of a candidate SHALL say that the parts can be changed until they start, and SHALL show the parts and their own time as text from then on. A score from elsewhere, or that they have none, SHALL be entered by a staff member whose roles give `results:write`, before the start and after it, and be shown to another as text. The screen SHALL ask for the reason of a score it changes once the results of the candidate are released (`specs/platform/entries` "Score changed after the release").

#### Scenario: Score read by an invigilator
- **WHEN** an invigilator opens the screen of a candidate whose attempt has started, who chose "Psikotes tambahan" and has no "Nilai SKD"
- **THEN** it reads "Nilai SKD: None yet" and "Parts they chose: Psikotes tambahan", and has no field for either

#### Scenario: Candidate without a score from elsewhere
- **WHEN** an administrator says of a candidate that they have no "Nilai SKD", and presses Save, and later enters 412 for them
- **THEN** the entry goes without the score, the screen says so when it is opened again, and holds 412 later

#### Scenario: Score put right after the release
- **WHEN** an administrator enters 450 in place of 350 for a candidate whose results are released, and presses Save
- **THEN** the screen asks beside a field of its own why it changes, and sends 450 with the reason once one is entered

### Requirement: Needs of a test that cannot be read
Where the examination does not say what its test needs of each candidate (`specs/platform/access` "Needs of the test an examination offers"), the list of its candidates SHALL be shown without scores and parts, and the screen of a candidate SHALL say that they cannot be read now and SHALL offer to read them again.

#### Scenario: Candidate while the kernel is out of reach
- **WHEN** an invigilator opens the screen of a candidate while the kernel does not answer, and reads it again once the kernel does
- **THEN** the screen first says that what the test needs cannot be read now, and then offers the fields

### Requirement: Own time of a candidate
The time of their own on the screen of a candidate SHALL be taken for the test and each part and section of it that has a time limit (`specs/platform/entries` "Additional time of an entry"), and the screen SHALL say so where none has. To a staff member who may read the candidate record, it SHALL say which time the access needs give, if any, and that a time of their own counts in its place, and, before the attempt starts, where the end for everyone may come before either is over.

#### Scenario: Seven and a half minutes more for one candidate
- **WHEN** an invigilator opens Time of their own on the screen of Ani, enters 7:30 for the part "Moons", and presses Save
- **THEN** the entry has 450 additional seconds in that part, and its room is not sent

#### Scenario: One time limit for the whole test
- **WHEN** an invigilator opens Time of their own for a candidate of a test of 100 minutes, whose three sections have no time limit
- **THEN** one field is shown, for the whole test, and none for a section

#### Scenario: Own time once the attempt has started
- **WHEN** an invigilator opens the screen of a candidate whose attempt started with 7:30 more in the part "Moons"
- **THEN** "Moons: 7:30" is shown, and there is no field for it

#### Scenario: Time of their own that the end cuts short
- **WHEN** an invigilator gives a candidate who has not started 30 minutes of their own in a published examination, where everyone stops at 11:00, and they may then finish after that
- **THEN** once it is saved, the screen says that everyone stops at 11:00, maybe before that time is over, and who can let everyone stop later

#### Scenario: Time of their own beside access needs
- **WHEN** an invigilator opens the screen of a candidate whose access needs give half as much time again, before they start
- **THEN** the screen says so, and that a time of their own counts in its place, whether they have one or not

### Requirement: Rooms of an examination
Until the close, the page of an examination SHALL lead whoever may change it to its rooms, in the order they open, each with the number of its candidates and its hours. It SHALL add a room there by its name alone, and SHALL then await the next. How many candidates have no room SHALL stand out, there and, once the examination has a room, on its page and above the list of its candidates, each with the way to divide them among the rooms.

#### Scenario: Rooms of two sessions
- **WHEN** an administrator opens the rooms of an examination of 340 candidates, where "Bandung 2" has 158 of them, the hours 13:00 to 13:30, and nobody assigned, and "Bandung 1" 180, the hours 08:00 to 08:30, and "Ani"
- **THEN** "Bandung 1" stands first with 180, 08:00 – 08:30, and "Ani", and "Bandung 2" after it with 158, 13:00 – 13:30, and that it has no invigilator of its own yet, and 2 candidates are said to have no room yet

#### Scenario: Rooms made before anybody is in one
- **WHEN** an administrator types "Lab 1", "Lab 2", and "Lab 3" one after another, each with Enter, on the page of the rooms of an examination of 60 candidates
- **THEN** the page lists the three with nobody in them, its field is empty and has the focus, and it offers to divide 60 candidates among them

#### Scenario: Room whose name is taken
- **WHEN** an administrator adds a room by the name "Bandung 1", which the examination has
- **THEN** the page refuses it beside the name, and "Bandung 1" keeps its hours and its invigilators

#### Scenario: Candidates who come later
- **WHEN** 12 candidates are added without a room to an examination of 60 who have one
- **THEN** the page of the examination and the list of its candidates say that 12 have no room yet, and lead to dividing them

### Requirement: Times of several rooms at once
From the list of its rooms, the staff interface SHALL give several rooms of an examination the same hours at once: the two times are entered once, and each room is ticked, with its hours beside it. Of ten rooms or more it SHALL find those whose name holds what is typed, tick all of them by one press, and keep in view each that is ticked. It SHALL store the hours of all of them or of none. Once a room has hours of its own, the list of the rooms SHALL say of every other that it has none.

#### Scenario: Rooms of one session of many
- **WHEN** an administrator types "Sabtu" on that page of an examination of the rooms "Lab 1, Jumat" to "Lab 6, Sabtu", ticks the 6 found by one press, enters 14:00 and 14:30, and saves them
- **THEN** one change gives those 6 the hours 14:00 to 14:30, the 6 of "Jumat" keep the examination's, and the list says of these that they have no times of their own

#### Scenario: Room ticked before others are found
- **WHEN** an administrator ticks "Lab 4, Jumat", then types "lab 2", and ticks the 2 found
- **THEN** "Lab 4, Jumat" stays in view and ticked, and the button counts 3 rooms

#### Scenario: One time for several rooms
- **WHEN** an administrator ticks 2 rooms, enters when they open and not after when nobody starts, and saves them
- **THEN** the page refuses it beside the time that is missing, and changes nothing

### Requirement: Dividing candidates among rooms
The division of the candidates without a room, or of those of one room, SHALL show each other room that is not over with how many are in it, and a number that is filled in evenly, in the order of the list of candidates, until it is typed. As a number changes, those not typed SHALL share the rest, and the page SHALL say how many stay behind or are too many. Its button SHALL name how many are given a room, and SHALL give it to all of them at once or to none.

#### Scenario: Sixty candidates in three rooms
- **WHEN** an administrator divides 60 candidates among "Lab 1", "Lab 2", and "Lab 3", and presses the button that names 60
- **THEN** the first 20 of the list are in "Lab 1", the next 20 in "Lab 2", and the last 20 in "Lab 3"

#### Scenario: Room with fewer seats
- **WHEN** the administrator types 15 for "Lab 3" of the three rooms, and then 20 for "Lab 1" and for "Lab 2"
- **THEN** "Lab 1" and "Lab 2" first come to 23 and 22, and the page then says that 5 candidates stay without a room, and its button names 55

#### Scenario: Divided by a colleague meanwhile
- **WHEN** a colleague has divided 48 of the 60 candidates since the page was opened, and the administrator presses the button that names 60
- **THEN** nobody is given a room by the press, and the page says so and shows the numbers for the 12 who are left

#### Scenario: Room renamed by a colleague meanwhile
- **WHEN** the administrator types 15 for "Lab 3", a colleague renames "Lab 1" "Lab 1A", and the administrator presses the button that names 60
- **THEN** nobody is given a room by the press, and the page says that the examination has changed and shows "Lab 1A" in the place of "Lab 1", with the 15 still typed for "Lab 3"

### Requirement: Staff of the rooms of an examination
To an administrator, each room of an examination SHALL show who is assigned to the room itself, and a room with candidates that nobody is assigned to itself SHALL stand out. Whoever is assigned to the whole examination SHALL be named once, above the rooms.

#### Scenario: Rooms of who created the examination
- **WHEN** an administrator opens the rooms "Bandung 1", to which "Ani" is assigned, and "Bandung 2" of an examination that the coordinator "Citra" created
- **THEN** "Citra" is named once, as assigned to the whole examination, and "Bandung 2" still stands out as without an invigilator of its own

### Requirement: Page of a room
The page of a room SHALL change its name and its hours, saying when the last of its candidates finishes by the time of the test, and, for an administrator, who is assigned to it, leaving their other assignments as they are. Once a room of a published examination has another name or other hours, or candidates of it have another room, the staff interface SHALL say what the slips printed before say, and lead to printing the room's again.

#### Scenario: Session moved to the afternoon
- **WHEN** the hours of "Bandung 1", a room of 180 candidates, are changed from 08:00 and 08:30 to 14:00 and 14:30, in a published examination whose test takes 100 minutes
- **THEN** the page says that the last one finishes at 16:10 and, once that is saved, that the slips printed before say 08:00, and leads to printing 180

#### Scenario: Invigilator assigned on the page of a room
- **WHEN** an administrator ticks "Joko", who is assigned to a room of another examination, on the page of "Bandung 1", and saves it
- **THEN** "Joko" is assigned to "Bandung 1" and to the other room

#### Scenario: Invigilator of a room renamed meanwhile
- **WHEN** an administrator ticks "Joko" on the page of "Bandung 1", a colleague gives that room the name "Hall A", and the administrator saves
- **THEN** "Joko" is assigned to no room, and the page says that the examination has no room of this name, and not that it is saved

#### Scenario: Assignment refused
- **WHEN** an administrator changes the hours of "Bandung 1" from 08:00 to 14:00 and ticks "Joko", and the assessment platform refuses the assignment
- **THEN** the page says why it was refused, "Bandung 1" still opens at 08:00, and saving again sends both

#### Scenario: Room with one time alone
- **WHEN** an administrator gives a room the time it opens, not the one after which nobody starts, and saves it
- **THEN** the page refuses it beside the time that is missing, and changes nothing

#### Scenario: Room renamed on its page
- **WHEN** an administrator changes the name "Lab Komuter 1" of a room of 20 candidates to "Lab Komputer 1", and saves it
- **THEN** the page is that of "Lab Komputer 1", with the 20 candidates and their invigilators, and says that slips printed before still say "Lab Komuter 1"

#### Scenario: Room renamed as another
- **WHEN** an administrator changes the name of the room "Bandung 2" to "Bandung 1", which the examination has
- **THEN** the page refuses it beside the name, and both rooms keep their candidates

### Requirement: What was entered on the page of a room
The page of a room SHALL keep what was entered on it and not saved over the room as it is now (`specs/platform/staff-interface/actions` "What was entered is kept"), and SHALL say so and offer to throw it away once the page is opened again.

#### Scenario: Room renamed after a colleague moved it
- **WHEN** an administrator enters "Bandung 1, Hall A" as the name of "Bandung 1", which opens at 08:00, and leaves the page, a colleague moves the room to 14:00 and assigns "Dewi" to it, and the administrator returns and saves
- **THEN** the page shows the new name with 14:00 and "Dewi", and the room has all three

#### Scenario: Entered on the page of a room and not saved
- **WHEN** an administrator enters 09:00 as the time after which nobody starts in "Bandung 1", in the place of 08:30, leaves the page, and returns
- **THEN** the page shows 09:00, says that it was not saved, and shows 08:30 once they throw it away

#### Scenario: Hours of a room changed by two people
- **WHEN** an administrator enters 08:15 as the time "Bandung 1" opens, a colleague changes its times to 08:10 and 09:00 and assigns "Dewi" to it, and the administrator saves
- **THEN** the page keeps 08:15 and says there that it was changed to 08:10 meanwhile, shows 09:00 and "Dewi", and gives the room 08:15 and 09:00 once the administrator saves again

### Requirement: Longer time in a room on the screens
Where additional time or breaks let a candidate of a room take longer (`specs/platform/attempt-settings` "Longer time in a room"), the list of the rooms and the page of the room SHALL say until when one who starts last may, or that nothing limits them, and SHALL name neither candidate nor need. Where everyone stops before, both SHALL say so, and it SHALL stand out. Neither SHALL count a time where the test parts have a schedule, which ends them.

#### Scenario: Session of a candidate with twice the time
- **WHEN** staff open the rooms of an examination of a test of one hour, and the page of "Siang", from 13:00 to 15:00, one of whose candidates has twice the time
- **THEN** both say that somebody may take longer, until 17:00, and the list says it of no other room

#### Scenario: End for everyone before the longer time is over
- **WHEN** everyone stops at 16:30 in that examination, and staff then enter 14:30 as the time after which nobody starts in "Siang"
- **THEN** the page first says, standing out, that everyone stops at 16:30, finished or not, and then says only that somebody may take longer, until 16:30

#### Scenario: Room of parts on the clock
- **WHEN** staff open the page of a room of an examination whose test parts have a schedule
- **THEN** it says of no candidate when they finish

### Requirement: Rooms that move with their examination
Where the settings of an examination move its opening and its closing by the same time, the hours of its rooms SHALL move by as much. Where they leave out a time of a room otherwise, the field SHALL name that room, and nothing SHALL be saved.

#### Scenario: Examination put off by a week
- **WHEN** a coordinator moves an examination, open on 16 January from 08:00 to 17:00, to the same times of 23 January, with "Bandung 2" from 13:00 to 13:30
- **THEN** "Bandung 2" is open on 23 January from 13:00 to 13:30

#### Scenario: Room left out by an earlier end
- **WHEN** the coordinator lets that examination end at 12:00 on 16 January instead
- **THEN** the field of that time says that the room "Bandung 2" has times outside it, and the examination ends at 17:00

### Requirement: End set earlier than candidates were told
Where the last start of a published examination is entered earlier than it was, its settings SHALL say, before they are saved, how many candidates may take it again, and how many may still keep or cancel their result (`specs/platform/invigilation` "Candidates still to come"), that this ends with it, and to tell them.

#### Scenario: End set earlier than candidates were told
- **WHEN** a coordinator enters 05:25 in place of 07:23 as the last start of an examination that 3 candidates may take again, and of which 2 may still cancel their result
- **THEN** the page says that 3 may take it again and cannot once that time has passed, that the results of 2 are kept once it is closed, and to tell them, and says nothing of it once 07:23 stands there again

### Requirement: Slips of an examination that moved
Once the settings of a published examination with candidates have changed when it opens or closes, its page SHALL say that the slips printed before still say the former times, and lead to printing them again.

#### Scenario: Published examination put off by a day
- **WHEN** a coordinator moves a published examination of 4 candidates from 29 to 30 December, and saves it
- **THEN** its page says that the slips printed before still say the former times, and leads to printing 4 again

### Requirement: Room that is not used
The page of a room with candidates who have not begun SHALL lead to dividing them among the other rooms, where one is not over. The list of the rooms SHALL remove a room that nobody is in at once, and SHALL offer to take that back.

#### Scenario: Session cancelled on its page
- **WHEN** an administrator divides the 176 candidates of "Bandung 2", 2 of whom have begun, among "Bandung 1" and "Bandung 3"
- **THEN** the page shows 87 for each, says that 2 stay in "Bandung 2" since they have begun, and gives the 174 their rooms once its button is pressed

#### Scenario: Session cancelled once the other is over
- **WHEN** an administrator opens the page of "Bandung 2" at 10:00, and nobody starts in "Bandung 1", the only other room, after 08:30
- **THEN** the page does not offer to give the candidates of "Bandung 2" another room

#### Scenario: Room that nobody needs
- **WHEN** an administrator removes "Lab 4", from 13:00 to 13:30, which nobody is in, and then takes that back
- **THEN** it leaves the list at the first press, and stands there with its hours and its invigilators after the second

### Requirement: Report of a room on the screens
The invigilation screen SHALL lead to the report of a room once everyone in it has finished, and the page of an examination SHALL lead a staff member who covers rooms alone to the report of each. That report SHALL begin with its date, the time zone of its times, and, by name, who did not come and who was refused, SHALL open the whole attendance list on request and as it is printed, and SHALL say that a signature is for that room alone.

#### Scenario: Room over before the others
- **WHEN** the last candidate of "Bandung 1" finishes after the end of its hours, while "Bandung 2" still writes
- **THEN** the invigilation screen of its invigilator says that everyone has finished, and leads to the report of "Bandung 1"

#### Scenario: Room signed on a phone
- **WHEN** the invigilator of "Bandung 1" opens its report once its last candidate has finished, 2 of 180 not having come
- **THEN** it begins with the date and the names of those 2, opens the list of 180 on request and as it is printed, and its one filled button signs the report of "Bandung 1"

#### Scenario: Report of a room that is not over
- **WHEN** an invigilator opens the report of "Bandung 1" while a candidate in it still writes
- **THEN** the screen says that the report is there once everyone has finished, and offers no signature

#### Scenario: Room to which nobody came
- **WHEN** the invigilator of "Bandung 1", which opened at 13:00 on 16 January 2027, prints its report after nobody came
- **THEN** the paper begins with that day and with the time zone of the times on it, and names no last one to finish

### Requirement: Rooms offered where one is asked for
Where it asks for the room of a candidate, of those who are added, or of an assignment, the staff interface SHALL offer the rooms the examination has, each with its hours once one has hours of its own, beside none, which for an assignment is every room, and another that is typed, and is refused without its name. While the examination has no room, it SHALL ask for the name alone.

#### Scenario: Room of an assignment
- **WHEN** an administrator chooses an examination with the rooms "Lab 2" and "Lab 3" for a staff member, chooses another room, and assigns it without typing one
- **THEN** the screen refuses it beside the field, and assigns no room, and "Lab 3" is then chosen without being typed

#### Scenario: Room of a candidate
- **WHEN** an administrator opens the screen of a candidate of an examination with the rooms "Bandung 1", from 08:00 to 08:30, and "Bandung 2", from 13:00 to 13:30, chooses "Bandung 2", and presses Save
- **THEN** the screen offers each with its hours, and the candidate's room is "Bandung 2" without its name being typed

#### Scenario: Another room without its name
- **WHEN** an invigilator chooses another room for a group, types no name, and chooses the group
- **THEN** nobody is entered, and the screen asks for the name beside its field

### Requirement: Rooms that a list brings
Of a list that is to be entered in an examination, the staff interface SHALL name the rooms that the examination does not have yet, where it has others, and those that differ from another in capitals, spaces, or joiners alone.

#### Scenario: Room spelt otherwise in a list
- **WHEN** an administrator chooses a list in which Budi has the room "Lab2", of an examination with the room "Lab 2"
- **THEN** the screen of what the list would do says "1 new room: Lab2.", and the list is entered as it stands once that is asked for

#### Scenario: Rooms alike in a first list
- **WHEN** an administrator chooses a list in which Ani has the room "Lab 06, hari 1" and Budi "lab 06, hari 1", of an examination without a room
- **THEN** the screen of what the list would do names both, and says that they differ in capitals or spaces alone and that each is a room of its own

### Requirement: Withdrawal offered
The page of a candidate of a published examination SHALL offer a staff member whose roles give `entries:write` to withdraw them wherever the assessment platform accepts it (`specs/platform/entries` "Withdrawing an entry"): unless they wait or their attempt is open.

#### Scenario: Candidate refused at the door
- **WHEN** an invigilator opens the page of a candidate who waits to be admitted, and again once they have been refused
- **THEN** the page offers to take them out of the examination only the second time

### Requirement: A move is an action of its own
The screen of an entry neither waiting nor withdrawn, of a published examination, SHALL offer a staff member whose roles give `entries:write` to move it to another examination (`specs/platform/entries` "Moving an entry to another examination") as an action of its own, beside pausing and ending its attempt, whether or not an attempt is open, so that a candidate taken ill is moved without first choosing to end their attempt.

#### Scenario: Candidate taken ill moved from their screen
- **WHEN** an invigilator opens the screen of a candidate taken ill during their attempt and chooses to move them
- **THEN** the move opens without the confirmation of an ending, and once confirmed the candidate has an entry in the make-up examination and their attempt is completed, not terminated

### Requirement: Move of a candidate who has begun or ended the test since
The screen that moves a candidate SHALL say whether they have the test open, have ended it, or have not begun it, and what becomes of their attempt. Of an open test it SHALL say that nobody can go on with it, and of the others how the move is taken back. Where they have begun or ended it since the screen was read, a press SHALL move nobody: the screen SHALL say so, and where they stand now, and SHALL move them at the next press.

#### Scenario: One who ended the test before the press
- **WHEN** an invigilator opens the move of a candidate who is writing, the candidate ends the test, and the invigilator presses the button
- **THEN** the candidate is not moved, the screen says that they have ended the test and that its result leaves the examination with them, and keeps the reason, and the next press moves them

#### Scenario: One whose test is open
- **WHEN** an invigilator opens the move of a candidate who is writing, and the move of one who has not begun
- **THEN** the first screen says that the candidate cannot go on with the test, here or in the other examination, and only the second how the move is taken back

### Requirement: Scores of those moved compare no more
Where candidates are moved out of an examination that has a standardised cohort score, the page of the move SHALL say that such a score compares them there with the candidates of the other examination alone, and that a room of the first with later hours keeps their scores comparable.

#### Scenario: Taken ill in a tryout of UTBK
- **WHEN** an invigilator opens the move of a candidate of an examination whose cohort scores are standardised
- **THEN** the page says both before the invigilator presses the button, and says neither for an examination without such a score

### Requirement: Several candidates moved at once
From the invigilation of a room, or of every room, a staff member whose roles give `entries:write` SHALL be able to move those whose attempt is open to another examination at once, as when the ministry held the TKA of 27 October 2026 again after a fault (circular 22/2026). The page SHALL tick those paused, say where each stands and what time is left, say that each attempt ends with its saved answers and is not taken up again, and name on its button how many go where, and when.

#### Scenario: Power cut in one room
- **WHEN** Ani and Budi are paused in "Lab 2" with 40 minutes and with 52 minutes 10 seconds left, Citra goes on writing there, Dewi, who is not paused, has had no connection since 09:12, and a coordinator opens the move of that room and chooses the make-up examination of 20 January with the reason "Power cut, 09:10"
- **THEN** Ani and Budi are ticked, Citra and Dewi, who stands there without a connection since 09:12, are not, the button names 2 candidates, the make-up examination, and its day, and once it is pressed both have an entry there with a new code, and Citra writes on

#### Scenario: One who waits with the test open
- **WHEN** a coordinator opens that move while Eka, who has entered the code at another computer, waits for admission with the attempt open
- **THEN** the page says that 1 candidate with a test open is to be admitted first

### Requirement: What the other test does not take told first
Before candidates are moved to another examination, or entered there as the absent of one are, the staff interface SHALL name, as the test they leave does, each additional time, value of a context variable, and score from elsewhere of theirs that the test there does not take, with how many of those chosen it is of, and SHALL let them go only at a press after that. Where there is nothing to name, it SHALL ask nothing. Once they are moved, it SHALL name what was left behind.

#### Scenario: Time that the other test does not limit
- **WHEN** a coordinator moves 3 candidates, 2 of whom have additional time in the part "Mathematics", to an examination whose test does not limit it
- **THEN** the page says that the additional time in "Mathematics" of 2 candidates is left behind, and nobody is moved until the button is pressed again

#### Scenario: Named again once they are moved
- **WHEN** a coordinator has moved 2 candidates with additional time in the part "Mathematics" to an examination whose test does not limit it
- **THEN** the page that shows their new codes says that the additional time in "Mathematics" was left behind

#### Scenario: Absent of two examinations of one test
- **WHEN** a coordinator enters the absent, none of whom has a time of their own, in a make-up examination of the same test
- **THEN** they are entered at the first press

### Requirement: Time taken along told first
At the same press, the staff interface SHALL name each additional time that those candidates take along to the other examination, with how long it is and how many of them it is of, and SHALL say that it counts there in place of what their access needs add.

#### Scenario: Time of their own at a make-up examination
- **WHEN** a coordinator enters 3 absent candidates, one of whom has 10 minutes of their own in the part "Mathematics", in a make-up examination of the same test
- **THEN** the page names the 10 minutes in "Mathematics" with 1 candidate, and nobody is entered until the button is pressed again

### Requirement: Those left out of a move of several
Of several candidates moved at once, whoever has ended the test before their turn SHALL not be moved, and keep the result, and one refused for a cause of their own SHALL not keep the others back; the screen SHALL name each with the cause. After an answer that never came, the screen SHALL say how many are moved, and the next press SHALL move the rest, and nobody twice. Where these go to another examination, it SHALL then name whoever went before, and lead to their codes.

#### Scenario: One who ended the test before the move
- **WHEN** Budi ends the test after the page has listed Ani and Budi, and a coordinator then moves both
- **THEN** Ani alone is moved, and the screen names Budi, who has ended the test and keeps the result

#### Scenario: One of three who is in the make-up examination
- **WHEN** a coordinator moves Ani, Budi, and Citra to an examination that Ani is in already
- **THEN** Budi and Citra are moved, and the screen names Ani, who is in that examination already

#### Scenario: Answer lost half-way
- **WHEN** the answer to the second of three moves is lost, and the coordinator presses the button again
- **THEN** the screen has said that 1 of 3 is moved and kept the reason, each of the three then has one entry in the make-up examination, and the screen names the second, whose code stands with the others of it

#### Scenario: Rest who go on elsewhere
- **WHEN** Ani is moved to "Make-up", the answer for Budi is lost, and the coordinator moves Budi and Citra to "Repeat"
- **THEN** the screen shows the codes of Budi and Citra, and says that Ani is moved to "Make-up", with a link to the codes there

### Requirement: Room of those who go on
Where the examination that a candidate goes on to has several rooms, the staff interface SHALL ask for the room before it enters or moves anybody, and SHALL take its only room without asking.

#### Scenario: Make-up examination in two rooms
- **WHEN** a coordinator enters the absent in a make-up examination that nobody else is in, with the hours 08:00 to 08:30 for "Lab 2" and 13:00 to 13:30 for "Lab 3"
- **THEN** the screen asks which of the two, each with its hours, and enters nobody until one is chosen

#### Scenario: Room that nobody is in yet
- **WHEN** a coordinator moves a candidate to a make-up examination that has one candidate in "Lab 2" and nobody yet in "Lab 3", which has the hours 13:00 to 14:00
- **THEN** the screen asks which of the two, each with its hours, and moves nobody until one is chosen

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
