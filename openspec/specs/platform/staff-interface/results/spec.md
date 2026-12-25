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

### Requirement: Results counted by what is left to do
The results of an examination SHALL say how many are to release, how many are not final, and how many are released, and, while it is open and staff release its results, that they can be released once it is closed.

#### Scenario: Results released as each candidate ends
- **WHEN** an administrator opens the results of an open examination that releases each result as its candidate ends, 3 of which are released
- **THEN** the screen says that 3 are released, and nothing of a release once the examination is closed

### Requirement: What the candidate reads comes first
The result of an attempt SHALL first show what its candidate reads of it: each score with its greatest value, one still awaited said to be so, and the rank where candidates read theirs. A staff member with `results:write` SHALL be able to change a score from outside the test there. The scores of the test that candidates do not read SHALL stand last, apart from these.

#### Scenario: Candidate who asks what they scored
- **WHEN** an administrator opens the released result of a candidate who has 360 of 500 in `SKB`, 450 of 550 in `SKD`, given from outside the test, and the rank 12 of 500, which candidates read
- **THEN** "360 of 500", "450 of 550" with the control that changes it, and "12 of 500" stand first

### Requirement: Results are read by a person
The result of an attempt SHALL list each question it was given under the number the candidate saw, with their answer, the right one, and what it earned of the greatest score, one never opened too, so that the points add up. Above them it SHALL say how many are right and how many were never opened, with what those were worth. A question opened SHALL lead to it as the candidate saw it, with the marks where a person gave them. Identifiers SHALL be shown only where a score is traced.

#### Scenario: Points that add up
- **WHEN** an administrator opens the result of a candidate who answered the first of three questions, worth 5 points each, right, chose B in the second, where C is right, and never opened the third
- **THEN** "1 of 3 right. 1 was never opened, worth 5 points." stands above "5 of 5", "Answered B. C is right." with "0 of 5", and "Never opened." with "0 of 5"

#### Scenario: Results role before the close
- **WHEN** a staff member holding only the results role opens a result before its examination is closed
- **THEN** each question says what it earned, none its answer, and the screen says that the answers can be read once the examination is closed

#### Scenario: Parent who asks about a score
- **WHEN** an administrator opens the result of a candidate whose essay, the third question, was marked 4 of 5
- **THEN** "Question 3" stands with the essay's question, the candidate's text, and the score 4 of 5, without the item's key

### Requirement: How a result came about
The result of an attempt SHALL say how it came about, the latest first: when it was completed, and with which version of a test, who gave each mark and who corrected it, who gave or changed each score from outside the test, each with the reason, when it was rescored, and who released it; and SHALL lead who has `invigilation:read` to what happened while the candidate wrote. A change of a score SHALL name the value before and after, and those of the scores candidates read that it changed.

#### Scenario: Parent who asks who decided
- **WHEN** an administrator opens how a result came about, whose essay a marker marked 4 and a colleague corrected to 5, and which is released
- **THEN** who released it stands first, then the colleague with the score 5 and the reason, then the marker with the mark 4, and last the end of the attempt with "Biology XII, version 4", each with the time

#### Scenario: Score changed after the release
- **WHEN** an administrator opens how a result came about, whose score "SKD" a colleague gave as 350 and, after the release, as 450 with the reason "Typed wrong"
- **THEN** the change from 350 to 450 stands first, with the colleague, the reason, and the final score from 28.455 to 35.727, then who released the result, and then the score 350 with the colleague

#### Scenario: Scores over all candidates computed again
- **WHEN** an administrator opens how a result came about, whose cohort scores were computed twice, the second time after another candidate was withdrawn
- **THEN** both stand with their time, the second with "Penalaran Umum" from 541.29 to 548.02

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

### Requirement: Score from outside the test
The result of an attempt that awaits a score from outside the test, as one its CAT engine left out, SHALL name the score, and SHALL offer a staff member with `results:write` to give it a value, for which it says the range, or to go without it. Each such score SHALL stay to be changed there, for which it SHALL ask the reason once the result is released.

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

### Requirement: Results downloaded as QTI
The results of an examination SHALL offer their download as a table and, behind "More", as QTI documents for another system, and SHALL say of the second that it holds each candidate's answers and no name.

#### Scenario: Download chosen
- **WHEN** an administrator opens "More" on the results of an examination
- **THEN** the download as QTI documents is offered with the number of results it holds
