# platform/staff-interface/tests Specification

## Purpose

Defines the screens on which authors make a test, from a template or from scratch, and the question sets it draws from.

## Requirements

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
The screen that assembles a test SHALL ask whether the score of the test is out of 100, which a new test begins with, or its points, and SHALL say beside the pass mark which of the two it is of.

#### Scenario: Pass mark of a school
- **WHEN** an author creates a test of 35 questions, leaves the score out of 100, and enters a pass mark of 75
- **THEN** the pass mark is taken, and a candidate with 27 right answers reads 77.14 of 100 and that they passed

### Requirement: Papers of unequal worth in the assembly
The screen that assembles a test with a score in points SHALL say from how many to how many points the papers of its candidates are worth, where they differ, and which sections make the difference, as soon as it knows the points of every question, and SHALL offer there to score the test out of 100.

#### Scenario: Essays of unequal points
- **WHEN** an author who has chosen the score in points gives each candidate 2 of the 4 questions of a section, of 1, 2, 3, and 5 points, beside five of 3 points
- **THEN** the screen says "Candidates' papers are worth 18 to 23 points.", and no longer once the author presses "Score out of 100"

### Requirement: Scores shown to candidates in the assembly
The screen that assembles a test SHALL ask by one choice which scores candidates see: the total, the total and each section, or the total and each topic. It SHALL send the label of the total in the language of the interface, and with the topics SHALL ask for the name of what has no topic, which it proposes. A test imported in a package SHALL keep what its outcome declarations state.

#### Scenario: Section scores chosen
- **WHEN** an author chooses the total and each section for a test of the sections "Linear equations" and "Quadratics", and saves it
- **THEN** its candidates read the total and both sections by their titles, and the screen of its next version shows the choice made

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
