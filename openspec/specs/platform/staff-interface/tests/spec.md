# platform/staff-interface/tests Specification

## Purpose

Defines the screens on which authors make a test, from a template or from scratch, and the question sets it draws from, and what the page of a test says of it.

## Requirements

### Requirement: Two ways to a new test
The staff interface SHALL ask first whether a new test comes from a template or from scratch, SHALL group the templates by what they are for, and SHALL find one by the words of its name and description. Before an author begins, it SHALL show the template's parts, times, and points, and which scores are estimates.

#### Scenario: Template found by a word
- **WHEN** an author chooses "From a template" and enters "Korea"
- **THEN** the list shows the template of Korean for work and that of Korean at school, and no other, and choosing one shows its parts with their times and points

### Requirement: Search that finds no template
Where no template has the words entered, the staff interface SHALL say that templates are named by what a test is for, and not by the name of a test, and SHALL show all of them by their groups, beside the way to a test from scratch.

#### Scenario: Template sought by the name of a test
- **WHEN** an author who prepares a tryout of UTBK enters "utbk" among the templates
- **THEN** the page says so, and shows every template, that of the entry to university among them

### Requirement: Filling a template
The screen that fills a template SHALL show for each section that asks for questions the points it has beside those it asks for, SHALL name what is still missing before the test is created, the first three of many, and SHALL let an author choose for a section questions, question sets, all that a search shows at once, and questions they paste. It SHALL let a question of a kind the section does not have stand, and say so beside it. It SHALL leave the title of the test for the author to enter.

#### Scenario: Points still missing
- **WHEN** an author has given TWK 29 questions of 5 points and the other sections all of theirs
- **THEN** the screen shows 145 of 150 points at TWK and names TWK as what is missing, and "Create test" leads to it

#### Scenario: Seven sections to fill
- **WHEN** an author opens a template of seven sections that ask for questions
- **THEN** the screen names the title and the first two sections as what is missing, and says that five more are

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

### Requirement: Questions that score otherwise than their section
The screen that fills a template SHALL name each section with a question whose answers give other than the section asks for (`specs/platform/test-templates` "Points of an answer") and, beside that question, what they must give, and SHALL not call the test whole nor create it while there is one. Of a question whose document does not show what an answer gives, it SHALL say that this is not known.

#### Scenario: Question changed since to one right option
- **WHEN** an author has given TKP of SKD CPNS, whose options give 1 to 5 points, 45 questions, and a colleague then gives one of them a single right option of 5 points
- **THEN** the screen names TKP as a section with a question that scores another way, says beside the question that each of its options must give 1 to 5 points, and "Create the test" leads to TKP

### Requirement: What a section takes
A question or a question set that a section of a template cannot take, since its points are not certain, are not those of its place, or are not what an answer in the section gives, SHALL say why in the place of the button that adds it.

#### Scenario: Question for a place
- **WHEN** an author fills Writing of IELTS Academic, whose two places ask for 9 points each, and finds a question of 5 points
- **THEN** the screen shows the points of each place and that the second counts twice, and says beside the question that each must give 9 points here

#### Scenario: Wrong answer without its cost
- **WHEN** an author fills a section whose wrong answers take 1 point away, and finds a question whose wrong answers take none
- **THEN** the screen says beside the question what a right and a wrong answer must give here, and offers no button to add it

### Requirement: Unfinished test of a template
What an author has chosen for a template SHALL be kept until the test is created or the author discards it, SHALL be one draft of all the tabs that show it, and SHALL be shown as the item bank holds it when they return, a question deleted since without its points.

#### Scenario: Question deleted since it was chosen
- **WHEN** an author returns to a template of which a colleague has deleted one chosen question of 5 points
- **THEN** the section names that question as no longer there, and lacks 5 points

#### Scenario: Two templates over several days
- **WHEN** an author fills two templates in turn, closes the browser, and returns the next day
- **THEN** each template shows what was chosen for it, and nothing of the other

#### Scenario: Two sections in two tabs
- **WHEN** an author opens two sections of a template in a tab each, and chooses a question in the first and then another in the second
- **THEN** the page of the template has both, and the first tab says of the other question that the second section uses it

### Requirement: Exchanging questions on the screen
The page of a test that was imported or made from a template SHALL offer to exchange questions, showing of each the place, the points asked for, and the question chosen, and SHALL say that examinations already published keep the questions they have. Where the item bank has a later version of the question in a place, it SHALL offer that version for the place, and say which earlier version it is again, if any. For a test whose questions cannot be exchanged it SHALL say why in place of the offer.

#### Scenario: Question exchanged by keyboard
- **WHEN** an author opens "Exchange questions" of an imported test, chooses another question of the same points for the third place with the keyboard alone, and saves
- **THEN** the page shows the next version with the new question third

#### Scenario: Corrected question of an imported test
- **WHEN** an author corrects a question that an imported test holds, and follows the interface from the question to changing the test
- **THEN** it offers the corrected version for the question's place, and the version saved holds it

#### Scenario: Question of an imported test put back
- **WHEN** an author opens the exchange of a question that an imported test holds in version 2, whose version 3 is version 1 again
- **THEN** it offers version 3, and says that it is version 1 again

#### Scenario: Corrected passage of an imported test
- **WHEN** an author corrects the passage of an imported test, follows the interface from the passage to changing the test, and saves without exchanging a question
- **THEN** the page has named the passage as one that the version saved holds corrected, and that version presents it

### Requirement: Questions offered for a place
Of a question that gives other points than the one whose place it would take, for the whole or for one answer, the page that exchanges questions SHALL say what it must give, in the place of the button that uses it. Of one whose document does not show what an answer gives, it SHALL say that this is not known.

#### Scenario: Question whose wrong answers cost a point
- **WHEN** an author looks for a question in place of one of 1 point whose wrong answers take none, and finds one of 1 point whose wrong answers take 1 away
- **THEN** the screen says beside it that a wrong answer must take nothing away here, and offers no button to use it

### Requirement: Form of a test from scratch
The screen that assembles a test SHALL show at first a title, a time limit, and the questions, and every other setting behind one row for the test and, once it has questions, one for each section, each row saying in words what holds now. It SHALL say of a question deleted since it was added that it is.

#### Scenario: Class test
- **WHEN** an author enters a title and 45 minutes, adds 20 questions, and creates the test without opening a row
- **THEN** the test has one section, 45 minutes, questions open in any order, and gives candidates their score out of 100

#### Scenario: Setting that is not the default
- **WHEN** an author sets a pass mark of 60 in the settings of the test and closes the row
- **THEN** the row says that the pass mark is 60

#### Scenario: Refusal behind a closed row
- **WHEN** an author enters a least time above the time limit, closes the row, and creates the test
- **THEN** the row opens, the refusal stands beside the least time, and the focus goes there

#### Scenario: Question of an unfinished test deleted
- **WHEN** an author returns to an unfinished test after a colleague has deleted one of its questions
- **THEN** the place of that question says that it was deleted, and the author can remove it

### Requirement: Sections of a test from scratch
The screen that assembles a test SHALL ask for the title of a section, its time limit, its pass mark, and its instructions only once the test has two sections, or where the one it revises states one of them, and SHALL offer from the second on that candidates cannot go back to the one before. It SHALL show no QTI identifier, and SHALL keep those of a test it revises, that of a test part for as long as the part keeps a section.

#### Scenario: Section that closes the one before
- **WHEN** an author adds a second section, chooses that candidates cannot go back to the first, and creates the test
- **THEN** a candidate who has gone on to the second section cannot open a question of the first

#### Scenario: Identifiers of a revised test
- **WHEN** an author opens a test whose first section has the QTI identifier `ALG`, adds a question, and saves it
- **THEN** the next version still gives that section's score under `ALG`

#### Scenario: First section of a test part removed
- **WHEN** an author opens a test whose test part `PU` has the sections "Penalaran Umum" and "Pengetahuan Umum", removes the first, and saves it
- **THEN** the next version still gives the score of what is left of the part under `PU`

### Requirement: Sections moved and removed
Once an author removes a section of a test, candidates SHALL go back between the others as before, and once two sections change places, between the same places as before. The question sets that candidates move through together SHALL have the answers of the first of them, as their test part states them for all, and each SHALL have its own again once it stands apart from the others.

#### Scenario: Section that closed the one before removed
- **WHEN** candidates cannot go back from the second of three sections to the first, but from the third to the second, and an author removes the second
- **THEN** they cannot go back from the third to the first either, and the removal taken back leaves the three as they were

#### Scenario: Two sections of the second test part change places
- **WHEN** candidates go back between the second and the third of three sections, and from neither to the first, and an author moves the second below the third
- **THEN** they still go back between the two, and from neither to the first

#### Scenario: Question set moved past others
- **WHEN** candidates move through the second and the third of four question sets together, the first allows 3 tries and the others one, and an author moves the first below the last
- **THEN** the set that was moved still allows 3 tries, and each of the others one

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

### Requirement: Score out of 100 in the assembly
The screen that assembles a test SHALL ask whether the score of the test is out of 100, which a new test begins with, or its points, and SHALL say beside the pass mark which of the two it is of. It SHALL propose no word for a pass, and SHALL say that candidates read it in their own language unless the author enters one.

#### Scenario: Pass mark of a school
- **WHEN** an author creates a test of 35 questions, leaves the score out of 100, and enters a pass mark of 75
- **THEN** the pass mark is taken, and a candidate with 27 right answers reads 77.14 of 100 and that they passed

#### Scenario: Word for a pass left to each candidate
- **WHEN** an author on the English screen gives a test a pass mark, and enters no word for a pass
- **THEN** the test is saved without one, so that a candidate whose pages are in Indonesian reads "Lulus"

### Requirement: Papers of unequal worth in the assembly
The screen that assembles a test with a score in points SHALL say from how many to how many points the papers of its candidates are worth, where they differ, and which sections make the difference, as soon as it knows the points of every question, and SHALL offer there to score the test out of 100. Where a draw is set, and beside those points where the test has a pass mark, it SHALL say to draw easy and hard questions from sections of their own.

#### Scenario: Essays of unequal points
- **WHEN** an author who has chosen the score in points gives each candidate 2 of the 4 questions of a section, of 1, 2, 3, and 5 points, beside five of 3 points
- **THEN** the screen says "Candidates' papers are worth 18 to 23 points.", and no longer once the author presses "Score out of 100"

#### Scenario: Earlier version of a question among others
- **WHEN** an author takes the first version of a question whose second gives other points, in a section that gives each candidate 1 of 2 questions
- **THEN** the screen says nothing of what the papers are worth, since it knows the points of the second version alone

#### Scenario: Easy and hard questions in one draw
- **WHEN** an author gives a pass mark to a test whose papers are worth 18 to 23 points
- **THEN** the screen says beside those points that the draw can decide who passes, as the setting of each draw says without them

#### Scenario: Earlier version of a question set beside a draw
- **WHEN** an author takes a question set in its first version, whose second gives other points, beside a section that gives each candidate 1 of 2 questions, of 1 and 5 points
- **THEN** the screen says nothing of what the papers are worth

### Requirement: Scores shown to candidates in the assembly
The screen that assembles a test SHALL ask by one choice which scores candidates see: the total, alone, with each section, or with each topic, or, where the test has a pass mark, only whether they passed. It SHALL label the total in the language of the interface, and with the topics SHALL ask for the name of what has none, which it proposes. Of a test it revises, it SHALL keep what candidates see until the author chooses otherwise. An imported test SHALL keep what its outcome declarations state.

#### Scenario: Section scores chosen
- **WHEN** an author chooses the total and each section for a test of the sections "Linear equations" and "Quadratics", and saves it
- **THEN** its candidates read the total and both sections by their titles, and the screen of its next version shows the choice made

#### Scenario: Only whether they passed
- **WHEN** an author gives a test the pass mark 75 and chooses that candidates see only whether they passed, creates it, and then takes the pass mark away in its next version
- **THEN** the candidates of the first version read that they passed and no score, and the screen shows the total as what those of the next will see

#### Scenario: Title of a test whose score is withheld
- **WHEN** a test with a pass mark was assembled through the API without `scores_shown`, and an author changes its title on the screen and saves it
- **THEN** the screen says that candidates see only whether they passed, and so it is in the next version

### Requirement: Explanations in the assembly
The screen that assembles a test SHALL ask when candidates read the explanation of an item, after the test unless the author chooses after each question, and SHALL say of the second that it shows the explanation during the test whatever the examination states.

#### Scenario: Explanations left as they are
- **WHEN** an author assembles a test without opening "Settings of the test"
- **THEN** the assembly states `after_test`

### Requirement: Question set cut off
Where the kernel holds a version of a question set of which the assessment platform kept no record, the page of that version SHALL say that no test can hold it, and SHALL offer a staff member with `content:write` to change the set again if it is the latest.

#### Scenario: Question set whose last change was cut off
- **WHEN** a staff member with `content:write` opens a question set whose latest version the kernel stored and the assessment platform did not record
- **THEN** the page says that no test can hold this version, and offers to change the set again

### Requirement: Examinations that keep an earlier version of a test
The page of a test SHALL name, above what it holds, each published examination that goes on with an earlier version, with that version and when it opens or how many have started. It SHALL say that they keep its time limit, order, and instructions, what a rescoring takes over, and that another made like one has the latest and can take its candidates once it is closed, and SHALL lead who has `examinations:write` there. The screens that change a test SHALL say that examinations keep theirs.

#### Scenario: Time limit changed on the eve of an examination
- **WHEN** an author gives a test 90 minutes in place of 60 the day before the published examination "Planets, June" opens, and saves
- **THEN** the page of the test names "Planets, June" with version 1 and when it opens, and says that it keeps the time limit of that version and that another examination made like it has the latest

#### Scenario: Nothing that goes on with an earlier version
- **WHEN** each examination of a changed test is closed, or was published with its latest version
- **THEN** the page of the test names none

### Requirement: Whole of a test on its page
The page of a test SHALL say what holds of the whole of it: the time limit, how a candidate moves where that is one way in every section, and, of a test of one test part, how many questions a candidate is given. The shortest of the time limits that the test, its only test part, and its only section state SHALL be the limit of the test. The questions of a test whose only section bears its title SHALL stand under "Questions".

#### Scenario: Test of one section
- **WHEN** an author opens a test of 21 questions in one section, which bears the title of the test, with 60 minutes for the whole
- **THEN** the page says 21 questions, 60 minutes, and that candidates move freely, and lists the questions under the heading "Questions", without a table of sections

### Requirement: Sections on the page of a test
The page of a test of several sections SHALL list each once, with the questions a candidate is given of those it holds and its time limit in minutes and seconds, so that a staff member compares an imported test with the format of a testing programme before an examination offers it. It SHALL list a test part above its sections where its title says more than theirs or it limits the time of several, and SHALL leave out sections that bear the title of the one that holds them and state no time.

#### Scenario: Three sections of one test part
- **WHEN** an author opens a test whose only test part gives 100 minutes for the sections TWK of 30 questions, TIU of 35, and TKP of 45
- **THEN** the page says 110 questions and 100 minutes, and lists the three sections with their questions

#### Scenario: Test part of three timed sections
- **WHEN** an author opens a test whose second test part, "General reasoning", gives 30 minutes for three sections of 10 questions and 10 minutes each
- **THEN** "General reasoning" is listed with 30 questions and 30 minutes, and beneath it each section with its 10 questions and 10 minutes

#### Scenario: Test parts timed apart
- **WHEN** an author opens an imported test whose second test part, "Penalaran Matematika", is `linear` with a time limit of 2,550 seconds
- **THEN** the page lists it second, with 42 minutes 30 seconds, and says that candidates move in order

#### Scenario: Pairs of which one question is given
- **WHEN** an author opens an imported test whose section "Numeracy" holds 30 sections of the same title, each of which presents one of its 2 questions
- **THEN** the page lists "Numeracy" once, with 30 of 60 questions, chosen at random

### Requirement: Ways through the sections on the page of a test
Where candidates do not move through every section of a test in one way, its page SHALL say beside each how they do, and SHALL say of the first section of each later test part that nobody goes back from it to the section before.

#### Scenario: Section that closes those before it
- **WHEN** an author opens a test whose sections "Choices" and "Short answers" are moved through freely, and from whose third, "Essay", nobody goes back
- **THEN** the page says of "Essay" alone that there is no way back to the section before
