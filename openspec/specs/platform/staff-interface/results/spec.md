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

### Requirement: Results counted by what is left to do
The results of an examination SHALL say how many are to release, how many are not final, and how many are released, and, while it is open and staff release its results, that they can be released once it is closed.

#### Scenario: Results released as each candidate ends
- **WHEN** an administrator opens the results of an open examination that releases each result as its candidate ends, 3 of which are released
- **THEN** the screen says that 3 are released, and nothing of a release once the examination is closed

### Requirement: What the candidate reads comes first
The result of an attempt SHALL first show what its candidate reads of it: each score with its greatest value, one still awaited said to be so, and the rank where candidates read theirs. A staff member with `results:write` SHALL be able to change a score from outside the test there. The scores of the test that candidates do not read SHALL stand last, apart from these, in the same words. Beside the candidate's name SHALL stand a link to their issued score report, where they have one.

#### Scenario: Candidate who asks what they scored
- **WHEN** an administrator opens the released result of a candidate who has 360 of 500 in `SKB`, 450 of 550 in `SKD`, given from outside the test, and the rank 12 of 500, which candidates read
- **THEN** "360 of 500", "450 of 550" with the control that changes it, and "12 of 500" stand first

#### Scenario: Scores that rest on one nobody has given
- **WHEN** an administrator opens the result of an attempt whose `SKD`, from outside the test, nobody has given, in a test whose `NILAI_AKHIR` counts it, and whose candidates read neither
- **THEN** both stand last with "Waits for a score", and no number stands beside either

#### Scenario: Report that a candidate holds
- **WHEN** an administrator opens the result of a candidate whose score report has the number 7K3M9QX2T4HW8RNC
- **THEN** the link "Score report" beside the name leads to the page that anyone with that number opens

### Requirement: Results are read by a person
The result of an attempt SHALL list each question it was given under the number the candidate saw, with their answer, the right one, and what it earned of the greatest score, one never opened too, so that the points add up. Above them it SHALL say how many are right and how many were never opened, with what those were worth. A question opened SHALL lead to it as the candidate saw it, with the marks where a person gave them. Identifiers SHALL be shown only where a score is traced.

#### Scenario: Points that add up
- **WHEN** an administrator opens the result of a candidate who answered the first of three questions, worth 5 points each, right, chose B in the second, where C is right, and never opened the third
- **THEN** "1 of 3 right. 1 was never opened, worth 5 points." stands above "5 of 5", "Answered B. C is right." with "0 of 5", and "Never opened." with "0 of 5"

#### Scenario: Question whose score is awaited
- **WHEN** an administrator opens the result of an attempt with a recording worth 5 points, which a program scores and has not scored yet
- **THEN** its row says "Waits for a score", and not "0 of 5"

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

#### Scenario: Score entered before the attempt
- **WHEN** an administrator opens how a result came about, whose score "SKD" a colleague entered as 350 five days before the candidate finished
- **THEN** right above the end of the attempt, with the time of it, stands that "SKD" came in as 350, and that the colleague entered it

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

### Requirement: What was corrected is offered to rescore with
The interface SHALL list to a staff member with `results:write`, for a published or closed examination, what was corrected since, the latest first: its name, whether it is a question or the scoring of the test and what of it changed, when, and by whom where a staff member stored it. It SHALL rescore with it by one button in each row, or say in its place why a rescoring would be refused. Where nothing was corrected, the page SHALL say so and lead to the questions of the test.

#### Scenario: Corrected question
- **WHEN** an administrator corrects a question of a closed examination, opens Rescore of it, and presses the button in the row of the question
- **THEN** the results say that they are being rescored, and once that has ended name the question, and the row is gone from the list

#### Scenario: Question worth other points
- **WHEN** a question of the examination is corrected to be worth other points, and its test is changed to hold it
- **THEN** the row of the question says that it goes with the test, and leads to the questions of the test in place of its button, and the row of the test has its button, and says that it holds 1 corrected question

#### Scenario: Test with another time limit
- **WHEN** the latest version of the test has a corrected conversion table and another time limit for "Reading"
- **THEN** its row says that it cannot be used, because the time limit of "Reading" changed too, and has no button

#### Scenario: Two administrators rescore at once
- **WHEN** an administrator presses the button in a row that a colleague has rescored with since the list was read
- **THEN** the page says so, and shows the list as it is now, without the row

#### Scenario: Nothing corrected
- **WHEN** an administrator opens Rescore of an examination of which nothing was corrected
- **THEN** the page says so, and leads to the questions of the test

### Requirement: Scores a rescoring left are said
Where a rescoring left the score of a question as it was (`specs/platform/rescoring` "Scores a rescoring left"), the result of the attempt SHALL say, with the question, which version it was not scored with and why, and what can be done, and SHALL lead a staff member with `results:write` to the question, to correct it once more.

#### Scenario: Rescoring that left a score
- **WHEN** an administrator opens the result of a candidate who tried a question twice, in an examination that was then rescored with version 2 of it
- **THEN** the result says with the question that version 2 did not score it, since they tried it more than once, and leads to the question

#### Scenario: Rescoring with a version that shows other numbers
- **WHEN** an administrator opens the result of a candidate to whom version 2 of a question would have shown other numbers, in an examination that was then rescored with it
- **THEN** the result says so with the question, and that a correction that keeps the numbers the candidate saw can score it

### Requirement: Results with a score a rescoring left are found
The results of an examination SHALL say in how many of them a rescoring left a score (`specs/platform/rescoring` "Results with a score a rescoring left"), and SHALL lead to those alone. Each list of results SHALL say so of the attempt.

#### Scenario: Results that kept a score
- **WHEN** a rescoring left the score of one of two candidates, and an administrator opens the results of the examination and chooses those that kept a score
- **THEN** the results say that 1 kept a score, the row of that candidate alone says so, and it alone is shown once chosen

### Requirement: Score from outside the test
The result of an attempt that awaits a score from outside the test SHALL name it. It SHALL offer a staff member with `results:write` to give one its CAT engine left out a value, for which it says the range, or to go without it, and later to change it, for which it asks the reason once the result is released. For a score from elsewhere, which the entry holds, it SHALL lead them to the screen of the candidate, to enter it and to change it.

#### Scenario: Score of an earlier stage
- **WHEN** an administrator opens a result that awaits "Nilai SKD", which its test needs from elsewhere, and opens it again once the entry holds 350
- **THEN** it leads to the screen of the candidate, first beside the name of the score it waits for, and then beside 350 to change it

#### Scenario: Ability the CAT engine left out
- **WHEN** an administrator opens a result that awaits "Ability", from -4 to 4, enters 5, then 0.7, and later goes without it
- **THEN** the screen refuses 5 beside the field with the range, takes 0.7 and awaits nothing more, and then says that the result goes without "Ability"

### Requirement: Solutions with the result
The settings of an examination SHALL offer that candidates read the solutions with their result only where they see it as soon as they end, and SHALL say beside that choice that whoever has finished can tell the others the answers. Beside the choice that candidates see their rank they SHALL say from when, and by which attempt.

#### Scenario: Practice test with explanations at once
- **WHEN** an administrator prepares a practice test that may be taken 3 times and ranks by the total, lets candidates see their result as soon as they end, and chooses the solutions with it
- **THEN** the settings say that whoever has finished can tell the others the answers, and of the rank that it goes by the first attempt, so far as soon as they end and for good after the close, and they are saved

#### Scenario: Release given back to staff
- **WHEN** the same administrator then has the result shown once staff release it
- **THEN** the solutions are shown after the close, and nothing asks when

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

### Requirement: Results as a workbook
The table that the results of an examination offer for download SHALL be an Excel workbook, with headings and states in the language of the interface, each outcome under the label the test gives it, each moment by the clock of whoever downloads it, a number as a number, and a candidate's number as it was entered.

#### Scenario: Results opened in a spreadsheet
- **WHEN** an administrator downloads in Indonesian the results of an examination in which the candidate `0042`, in the room "Lab 1", has 32.0909 in the outcome labelled "Nilai akhir"
- **THEN** the workbook has the columns "Nomor", "Ruang", and "Nilai akhir" among others, and in the candidate's row the text 0042, "Lab 1", the state "Final", and the number 32.0909

### Requirement: Standardised scores compare within one examination
The page that sets the cohort scores of an examination, and the control that downloads its results where one of them is `standardised`, SHALL say that a standardised score compares the candidates of that examination alone.

#### Scenario: Results of two examinations to be ranked together
- **WHEN** an administrator opens the download of the results of an examination with a `standardised` cohort score, to rank them with those of another
- **THEN** the page says that the standardised scores compare the candidates of this examination alone

### Requirement: Results downloaded as QTI
The results of an examination SHALL offer their download, behind "More", as a table and as QTI documents for another system, and SHALL say of the second that it holds each candidate's answers and no name.

#### Scenario: Download chosen
- **WHEN** an administrator opens "More" on the results of an examination
- **THEN** the download as QTI documents is offered with the number of results it holds
