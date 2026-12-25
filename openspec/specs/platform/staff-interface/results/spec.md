# platform/staff-interface/results Specification

## Purpose

Defines the screens on which markers give marks, and on which results are read, corrected, and withdrawn.

## Requirements

### Requirement: Marks by keys
A marker SHALL be able to give a response each whole mark of a range of at most 11 of them, and to record it, with a key each, which the screen shows, and with a pointer alike, and SHALL enter a mark of any other range in a field. The next response SHALL then be shown without another press. A key SHALL do nothing while a text is typed, and the staff member SHALL be able to turn the keys off, as WCAG 2.2 success criterion 2.1.4 Character Key Shortcuts requires.

#### Scenario: Marks by keys
- **WHEN** a marker presses 5 and then Enter on a response whose marks go from 0 to 5
- **THEN** the mark 5 is recorded and the next response is shown, and the same keys pressed in the comment's field write in it

### Requirement: Marking guide
Where the staff interface shows an answer in its item, it SHALL set each rubric block that the item does not show to a candidate apart from the question and the answer, under a name of its own.

#### Scenario: Rubric beside an answer
- **WHEN** a marker takes a response of an essay whose rubric block, for scorers alone, follows the answer
- **THEN** the rubric stands on a surface of its own under "Marking guide", and one that candidates read too stands as they read it

### Requirement: Drawn answers
Where the staff interface shows an answer in its item, it SHALL show a drawing as the candidate drew it. Where the drawing does not load, the question SHALL say so and offer to try again (`specs/player/rendering` "Drawing that does not come"): on an empty canvas a marker would mark an answer never given.

#### Scenario: Drawing marked
- **WHEN** a marker takes a response that is a drawing
- **THEN** the question shows what the candidate drew

#### Scenario: Drawing on a result
- **WHEN** an administrator opens the result of a candidate whose answer is a drawing
- **THEN** the question shows what the candidate drew

#### Scenario: Drawing whose score is corrected
- **WHEN** an administrator corrects the score of an answer that is a drawing
- **THEN** the question shows what the candidate drew

### Requirement: Who reads a marker's comment
The screen of a taken response SHALL say beside the comment's field, before anything is written in it, whether the candidate may read the comment with their result, as the response says it.

#### Scenario: Comment the candidate may read
- **WHEN** a marker takes a response of an examination whose candidates read the comments of their markers, and opens the comment
- **THEN** the field says that the candidate may read it with their result, and a screen reader reads this with the field's name

#### Scenario: Comment no result shows
- **WHEN** a marker takes a response of an examination whose candidates do not read them, and opens the comment
- **THEN** the field says that the candidate reads it only if they ask for their data

### Requirement: Unscanned files are said to be so
Where a staff member can save files a candidate gave, the staff interface SHALL say once before them that the files are not checked for viruses, and that the protection of the staff member's computer has to do it.

#### Scenario: Uploaded drawing marked
- **WHEN** a marker opens a response that holds an uploaded drawing
- **THEN** they read before the control that saves it that candidates' files are not checked for viruses

#### Scenario: Result without a file
- **WHEN** an administrator opens the result of a candidate who uploaded nothing
- **THEN** nothing is said of viruses

### Requirement: Results are read by a person
The result of an attempt SHALL show each question as the candidate was asked it, with the answer they gave, what it earned of the greatest score where one is declared, and, where a person marked it, the marks. A question SHALL be named by its number in the test, or by its title in a test that may give each candidate its questions in an order of its own, wherever the staff interface names one; its identifiers SHALL be shown only where a score is traced.

#### Scenario: Parent who asks about a score
- **WHEN** an administrator opens the result of a candidate whose essay, the third question, was marked 4 of 5
- **THEN** "Question 3" stands with the essay's question, the candidate's text, and the score 4 of 5, without the item's key

### Requirement: How a result came about
The result of an attempt SHALL say how it came about, in order of time: when the attempt was completed, who gave each mark and who corrected it, with the reason, when it was rescored, and who released it; and SHALL lead a staff member with `invigilation:read` to what happened while the candidate wrote.

#### Scenario: Parent who asks who decided
- **WHEN** an administrator opens how a result came about, whose essay a marker marked 4 and a colleague corrected to 5, and which is released
- **THEN** the marker stands with the mark 4, and the colleague after them with the score 5 and the reason, and who released it, each with the time

### Requirement: Terminated attempts are said
Each list of results SHALL say of an attempt that a request terminated that it was ended for misconduct, which is why its entry has no rank (`specs/platform/ranks` "No rank of a terminated attempt") and no score report.

#### Scenario: Attempt ended for misconduct
- **WHEN** an administrator opens the results of an examination that ranks, in which an invigilator terminated the attempt of one of two candidates
- **THEN** the row of that candidate says that their attempt was ended for misconduct and names no rank, and the row of the other names their rank alone

### Requirement: Sections cut short are said
Where a CAT engine's failure cut a section of an attempt short, the staff interface SHALL say so in each list of results and on the result of the attempt, which SHALL name the section and say that the score counts only the questions given until then.

#### Scenario: Section cut short
- **WHEN** an administrator opens the results of an examination, one of whose candidates lost the section "Planets" to a failure of its CAT engine, and then that candidate's result
- **THEN** the candidate's row says that it was cut short, no other row does, and the result names "Planets"

### Requirement: Scores a rescoring left are said
Where a rescoring left the score of a question as it was (`specs/platform/rescoring` "Scores a rescoring left"), the result of the attempt SHALL say, with the question, which version it was not scored with and why, and what can be done, and SHALL lead a staff member with `results:write` to rescoring the examination with another version of that question.

#### Scenario: Rescoring that left a score
- **WHEN** an administrator opens the result of a candidate who tried a question twice, in an examination that was then rescored with version 2 of it
- **THEN** the result says with the question that version 2 did not score it, since they tried it more than once, and leads to rescoring with another version of it

#### Scenario: Rescoring with a version that shows other numbers
- **WHEN** an administrator opens the result of a candidate to whom version 2 of a question would have shown other numbers, in an examination that was then rescored with it
- **THEN** the result says so with the question, and that a version showing the same numbers can score it

### Requirement: Results with a score a rescoring left are found
The results of an examination SHALL say in how many of them a rescoring left a score (`specs/platform/rescoring` "Results with a score a rescoring left"), also when the assessment platform learns of it only after the rescoring was seen to end, and SHALL lead to those alone. Each list of results SHALL say so of the attempt.

#### Scenario: Results that kept a score
- **WHEN** a rescoring left the score of one of two candidates, and an administrator opens the results of the examination and chooses those that kept a score
- **THEN** the results say that 1 kept a score, the row of that candidate alone says so, and it alone is shown once chosen

### Requirement: Score a CAT engine left out
The result of an attempt that awaits a score its CAT engine left out SHALL name the score, and SHALL offer a staff member who may release results to give it a value, for which it says the range, or to go without it. Each such score SHALL stay to be changed there.

#### Scenario: Ability the CAT engine left out
- **WHEN** an administrator opens a result that awaits "Ability", from -4 to 4, enters 5, then 0.7, and later goes without it
- **THEN** the screen refuses 5 beside the field with the range, takes 0.7 and awaits nothing more, and then says that the result goes without "Ability"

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

### Requirement: Standardised scores compare within one examination
The page that sets the cohort scores of an examination, and the control that downloads its results where one of them is `standardised`, SHALL say that a standardised score compares the candidates of that examination alone.

#### Scenario: Results of two examinations to be ranked together
- **WHEN** an administrator opens the download of the results of an examination with a `standardised` cohort score, to rank them with those of another
- **THEN** the page says that the standardised scores compare the candidates of this examination alone

### Requirement: Results downloaded as QTI
The results of an examination SHALL offer their download as a table and, behind "More", as QTI documents for another system, and SHALL say of the second that it holds each candidate's answers and no name.

#### Scenario: Download chosen
- **WHEN** an administrator opens "More" on the results of an examination
- **THEN** the download as QTI documents is offered with the number of results it holds
