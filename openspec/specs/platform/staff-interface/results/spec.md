# platform/staff-interface/results Specification

## Purpose

Defines the screens on which markers give marks, and on which results are read, corrected, and withdrawn.

## Requirements

### Requirement: Marks by keys
A marker SHALL be able to give a response each whole mark of a range of at most 11 of them, and to record it, with a key each, which the screen shows, and with a pointer alike, and SHALL enter a mark of any other range in a field, or digit after digit with the keys. The next response SHALL then be shown without another press. A key SHALL do nothing while a text is typed, and the staff member SHALL be able to turn the keys off, as WCAG 2.2 success criterion 2.1.4 Character Key Shortcuts requires.

#### Scenario: Marks by keys
- **WHEN** a marker presses 5 and then Enter on a response whose marks go from 0 to 5
- **THEN** the mark 5 is recorded and the next response is shown, and the same keys pressed in the comment's field write in it

#### Scenario: Mark of several digits
- **WHEN** a marker presses 1, 5, and 0 on a response whose marks go from 100 to 200
- **THEN** the mark that Enter records is 150

### Requirement: Question marked for several criteria
Where a response is marked for several outcomes, its screen SHALL name each above its marks, and in each mark given before, by the label its item gives it, or by its identifier.

#### Scenario: Two criteria from 0 to 5
- **WHEN** a marker takes a letter to be marked from 0 to 5 for `CONTENT`, labelled "Content", and for `STYLE`, which has no label
- **THEN** the first row of marks stands under "Content", and the second under "STYLE"

### Requirement: Last mark within reach
The screen of a response to mark SHALL name the last mark that its marker gave in the examination and may still change, with its question where that is another, and SHALL lead to its response. The screen of that response SHALL show the mark given and when, take another in its place by the same keys and fields, and name and lead to the one before it. It SHALL then lead back to the response the marker held, or to the marking, changed or not.

#### Scenario: Wrong key seen on the next answer
- **WHEN** a marker presses 3 and Enter where they meant 4, sees on the next response that they gave 3, follows it, and presses 4 and Enter
- **THEN** the button read that it changes 3 to 4, the mark is 4, and the response they had open is shown again, still theirs

#### Scenario: Three answers back
- **WHEN** a marker follows the last mark, and from its screen twice the one before
- **THEN** the response they marked third from last is shown with the mark they gave it

#### Scenario: Candidate reads the result at once
- **WHEN** a marker opens a response of an examination whose results are released at completion
- **THEN** the screen says before the mark is recorded that it cannot be changed after, and no mark given before is offered for a change

### Requirement: Own marks of an examination
The screen of an examination's marking SHALL list the marks that its marker gave in it and may still change, the last given first, each with its question, its value, and its time, and leading to its response. The first screen of a marker SHALL list, apart from the examinations with a response for them, those with none and with such a mark.

#### Scenario: Wrong key on the last answer
- **WHEN** a marker gives the last response left to them 3 where they meant 4, and the marking of the examination is shown
- **THEN** the 3 stands first among their marks, with its question and its time, and leads to the response, where they change it to 4

#### Scenario: Wrong mark remembered the next day
- **WHEN** a marker who has marked every response of an examination signs in again before its results are released
- **THEN** the examination stands under "Marked", below those that have a response for them, and leads to their marks

### Requirement: Guide for markers beside an answer
Where the staff interface shows an answer in its item, it SHALL set each rubric block that the item does not show to a candidate apart from the question and the answer, under the name that its author wrote it under.

#### Scenario: Rubric beside an answer
- **WHEN** a marker takes a response of an essay whose rubric block, for scorers alone, follows the answer
- **THEN** the rubric stands on a surface of its own under "Guide for markers", the name of the field that it is written in, and one that candidates read too stands as they read it

### Requirement: Length of an essay
Where the staff interface shows an answer to an essay whose author stated how many words are asked for, it SHALL say beneath the answer how many words it has, counted as the candidate saw them counted, and how many were asked for.

#### Scenario: Essay that is too short
- **WHEN** a marker takes an answer of 11 words to an essay for which 100 to 250 are asked
- **THEN** beneath the answer stands "11 words, 100 to 250 asked for"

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

### Requirement: Score that is corrected
The screen that corrects a mark SHALL show, above the field of the new value, what the response has of the outcome that was marked, by its name where that is not the question's score itself.

#### Scenario: Mark from which the question computes its score
- **WHEN** an administrator corrects the mark of an essay for which a marker gave 6 in the outcome `BAND`, and which computes a score of 12 from it
- **THEN** the screen shows 6 in `BAND`, and not the 12

### Requirement: Score that a colleague changed first
Where a correction, or a score for a CAT engine, is refused since the score has changed since the screen read it, the screen SHALL say with the refusal the score it has now, who gave it, and why, where they said so, SHALL keep what was entered, and SHALL give the score entered once asked again.

#### Scenario: Score corrected by two people
- **WHEN** two administrators open the correction of a score of 3, the first corrects it to 4 with the reason "Appeal 2027-014 upheld", and the second then enters 5 and presses Correct the score
- **THEN** the screen of the second says that the score is 4 now, given by the first for that reason, keeps the 5, and corrects the score to 5 once they press again

#### Scenario: Ability given by two people
- **WHEN** two administrators open a result that awaits "Ability", the first gives 0.7, and the second then enters 0.9 and presses Give this score
- **THEN** the screen of the second says that "Ability" is 0.7 now, given by the first, keeps the 0.9, and gives it once they press again

### Requirement: Who reads a marker's comment
The screen of a taken response SHALL say beside the comment's field, before anything is written in it, whether the candidate may read the comment with their result, as the response says it, and that they do so only where their score comes from this mark.

#### Scenario: Comment the candidate may read
- **WHEN** a marker takes a response of an examination whose candidates read the comments of their markers, and opens the comment
- **THEN** the field says that the candidate may read it with their result where the score comes from this mark, and a screen reader reads this with the field's name

#### Scenario: Comment no result shows
- **WHEN** a marker takes a response of an examination whose candidates do not read them, and opens the comment
- **THEN** the field says that the candidate reads it only if they ask for their data

### Requirement: Page of the markers of an examination
To an administrator, the settings of an examination, in each state, and its marking SHALL lead to a page that chooses its markers among everyone who marks, programs included. The page SHALL say that administrators mark too, that every marker does while nobody is ticked, and that the marks of whoever is left out still count.

#### Scenario: Marker chosen before the examination
- **WHEN** an administrator opens the settings of a draft, follows its markers, ticks "Dewi", and saves
- **THEN** the settings name "Dewi" as who marks it, and "Rudi" does not see the examination among those to mark once its responses come

#### Scenario: Chosen marker who can no longer mark
- **WHEN** an administrator opens the markers of an examination whose only chosen marker is deactivated
- **THEN** the page says that nobody chosen can mark and that the responses wait for an administrator

### Requirement: Markers beside each other
The page of an examination's marking SHALL show an administrator alone, for each question that `specs/platform/marking` "Markers beside each other" compares, the mean of all marks, and for each marker their name and what that comparison returns of them, kept up to date while the page is open. Where one marker marks each response, it SHALL say that a difference may be chance.

#### Scenario: One marker stricter than the other
- **WHEN** an administrator opens the marking of an examination in which one marker marks each essay, and Ani gave 24 essays 7 on average, Budi 24 others 5 and left 6 to another marker, Citra marked 3, and Dedi left 30 and marked none
- **THEN** below the questions stand "Mean of all marks: 6" with why a difference may be chance, "24 marks, mean 7." beside Ani, "24 marks, mean 5. 6 left to another marker." beside Budi, "3 marks, too few for a mean." beside Citra, and "30 left to another marker." beside Dedi

#### Scenario: Mark that decided between two
- **WHEN** an examination has two markers for each essay, and Budi has decided once between the marks of two others and given no other
- **THEN** "Decided between two others' marks once." stands beside Budi, and nothing of chance

#### Scenario: Answers left before one is marked
- **WHEN** Ani and Budi have each left an essay to another marker, and nobody has marked one
- **THEN** "1 left to another marker." stands beside each, and nothing of a mean or of chance

### Requirement: Unscanned files are said to be so
Where a staff member can save files a candidate gave, the staff interface SHALL say once before them that the files are not checked for viruses, and that the protection of the staff member's computer has to do it.

#### Scenario: Uploaded drawing marked
- **WHEN** a marker opens a response that holds an uploaded drawing
- **THEN** they read before the control that saves it that candidates' files are not checked for viruses

#### Scenario: Result without a file
- **WHEN** an administrator opens the result of a candidate who uploaded nothing
- **THEN** nothing is said of viruses

### Requirement: Results counted by what is left to do
The results of an examination SHALL say how many are to release, how many are not final, and how many are released, and, while it is open and staff release its results, that they can be released once it is closed. While candidates may cancel theirs, it SHALL say so in the place of how many are to release.

#### Scenario: Results released as each candidate ends
- **WHEN** an administrator opens the results of an open examination that releases each result as its candidate ends, 3 of which are released
- **THEN** the screen says that 3 are released, and nothing of a release once the examination is closed

#### Scenario: Results that can still be cancelled
- **WHEN** an administrator opens the results of an examination whose candidates may cancel theirs, one of which is final, before the close and after it
- **THEN** the screen says first that 1 is final and that candidates who have not chosen may still cancel theirs, and then that 1 is to release

### Requirement: Holding results back
While results are to release, the staff interface SHALL say beside each whether an incident is recorded of its candidate, and of how many before it releases them. It SHALL let a staff member release only some, SHALL begin that choice with every result to release, and SHALL let them untick or tick all at once. It SHALL hold back those unticked, for a reason the confirmation asks for. Where a release is cut off, the choice SHALL stay, so that the next press releases the rest of it alone.

#### Scenario: Candidate under investigation held back
- **WHEN** an administrator releases the results of three candidates, of one of whom an invigilator recorded an incident
- **THEN** the row of that candidate says that something was written down, and so does the question whether to release three; who then releases only some unticks that one, and the other two are released

#### Scenario: Release cut off half-way
- **WHEN** an administrator unticks one of 1,002 results, and the request that releases the last of the others is refused after 1,000 are released
- **THEN** the page says that 1 result is held back and 1,000 are released, the button releases 1 result, that last one, and the result held back is still unticked

### Requirement: Results held back are said
The staff interface SHALL say how many results are held back, beside each since when, by whom, and why, and count none of them among those to release. The choice of some SHALL offer them unticked, release those ticked, and hold back the others. The result of an attempt that is not released SHALL say the same, and SHALL let a staff member with `results:release` hold it back, before the close too, with a reason. It SHALL release none that a colleague has held back since they read the results.

#### Scenario: Colleague opens the results after a partial release
- **WHEN** an administrator releases only some of three results, unticks one, and gives the reason "Being looked into", and a colleague opens the results, and then the list of examinations
- **THEN** the results say that 1 is held back and 2 are released, the row who holds it back and why, and neither page offers a result to release

#### Scenario: Held back result released
- **WHEN** the colleague releases only some, and ticks it
- **THEN** the button releases 1 result, and its row says that it is released

#### Scenario: Result held back as another releases it
- **WHEN** an administrator has the results of three candidates open, a colleague holds back one, and the administrator releases all three
- **THEN** none is released, the dialog names the one held back since and asks whether to release 2, and releases these once confirmed again; where the colleague holds it back only as the release is sent, the page says that nothing is released, and why

#### Scenario: Result held back before its mark
- **WHEN** an administrator opens the result of an attempt whose essay awaits a mark, and holds it back with a reason
- **THEN** the page says so with the reason, and so does the row of the list

### Requirement: Keys are checked
The staff interface SHALL show above the results the questions whose keys are to be checked (`specs/platform/results-release` "Keys to check"), and how many were not checked, and why. Each SHALL hold its number, its title, and its share right in whole per cent, SHALL say where its key is in doubt, and how many chose the right option and how many the wrong one chosen most, and SHALL lead whoever may open it to the question. While they are counted, it SHALL say so.

#### Scenario: Wrong key found before the release
- **WHEN** an administrator opens the results of an examination of 812 candidates whose question 2, "Public policy cycle", 31 answered with its right option B and 640 with C
- **THEN** the list holds "Question 2: Public policy cycle", "4% right", and "Perhaps the key is wrong 31 chose the key, B. 640 chose C.", and leads to the question

#### Scenario: Right option nobody chose
- **WHEN** nobody chose the right option B of a question, and 28 of 40 chose C
- **THEN** its row says "0% right", and "Nobody chose the key, B. 28 chose C."

#### Scenario: Results opened as the examination closes
- **WHEN** an administrator opens the results right after the close, and the answers are counted 6 seconds later
- **THEN** the screen says that the answers are being counted, and then shows the questions without being opened again

#### Scenario: Staff who read no question
- **WHEN** a staff member holding only the results role opens the results of an examination whose question 2, "Public policy cycle", 31 of 812 candidates answered with its right option B and 640 with C, once before its close and once after it
- **THEN** its row says "Question 2", "4% right", and "Perhaps the key is wrong" alone before the close, where the page asks for somebody who may read the questions, and after it "Question 2: Public policy cycle" and "31 chose the key, B. 640 chose C." too, and leads nowhere either time

#### Scenario: Questions that were not checked
- **WHEN** an administrator opens the results of an examination of which one question was answered by 29 candidates, and an essay is scored by a marker
- **THEN** the page says "Keys not checked: 1 question with fewer than 30 scored answers and 1 question scored by a person or another program."

#### Scenario: Nothing to check
- **WHEN** staff have released every result, and no key is in doubt
- **THEN** the results begin with the list of results, and say nothing of questions

### Requirement: What a wrong key asks for
Above the questions whose keys are to be checked, the results SHALL say that a key is the answer scored as right, and to correct the question and then rescore where it is wrong, or, to whoever may not rescore, to ask an administrator for both. Once no result is left to release, they SHALL say that the results are released, and that the keys are to be checked all the same. Whoever is told no question SHALL be asked to have the keys checked by somebody who may read the questions.

#### Scenario: What a wrong key asks of its reader
- **WHEN** an administrator and a staff member holding only the results role open the results of a closed examination, the key of whose question 2 is in doubt
- **THEN** the page tells the administrator to correct the question and then rescore if the key is wrong, and the other to ask an administrator to do so

#### Scenario: Key in doubt after the release
- **WHEN** an administrator opens the results of an examination, all 812 of which are released, the key of whose question 2 is in doubt
- **THEN** the page says "The results are released. Check the key of each of these questions all the same: the answer that is scored as right."

### Requirement: Keys in doubt of questions the reader is not told of
Where the assessment platform does not name a question before the close to whoever reads no content (`specs/platform/results-release` "Right option beside the one chosen most"), as it has another number for each candidate, the results SHALL say how many such keys are in doubt.

#### Scenario: Key in doubt of a shuffled test
- **WHEN** a staff member holding only the results role opens the results of an open examination whose test shuffles its questions, the key of one of which is in doubt
- **THEN** the page says "The key of 1 question may be wrong. Whoever may read the questions sees here which."

### Requirement: Key that may be another paper's
Where a wrong option was chosen more often than the right one in most questions (`specs/platform/results-release` "Key of another paper"), the results SHALL say so above the questions whose keys are to be checked, or in their place, and that the keys may be another paper's.

#### Scenario: Answer key of another paper
- **WHEN** an administrator opens the results of an examination of 1,000 candidates that was imported with the answer key of another paper
- **THEN** the page says "In most questions, a wrong answer was chosen more often than the right one. Perhaps these are the keys of another paper."

### Requirement: Saying that a key is right
Beside a question whose key is in doubt, the results SHALL offer whoever may rescore the examination and read the question to say, and to confirm, that the key is right (`specs/platform/results-release` "Key found right"), after which the question SHALL go. Where a later version of the question waits for a rescoring, it SHALL say so and lead to the rescoring instead.

#### Scenario: Key found right
- **WHEN** an administrator opens the results of an open examination that releases them at completion, presses "The key is right" beside its one question to check, and confirms it of that question
- **THEN** the question goes, and the results begin with the list of results

#### Scenario: Key corrected and not rescored
- **WHEN** an administrator has corrected the key of the question in doubt, and opens the results again
- **THEN** its row says "This question was corrected.", and leads to the rescoring with "Rescore", without "The key is right"

### Requirement: Keys to check while candidates end
Where each result is released at completion, or the examination is open and its candidates may cancel theirs, the results SHALL say beside the questions whose keys are to be checked that candidates read their results as soon as they end, and otherwise, while a result is left to release, to check the keys before the release.

#### Scenario: Key in doubt where candidates may cancel a result
- **WHEN** an administrator opens the results of an open examination whose results staff release, whose candidates may cancel theirs, and one of whose keys is in doubt
- **THEN** they ask to check the key, as candidates read their results as soon as they end, and once the examination is closed, before the release

### Requirement: What the candidate reads comes first
The result of an attempt SHALL first show what its candidate reads of it: each score with its greatest value, one still awaited said to be so, and the rank where candidates read theirs. A staff member with `results:write` SHALL be able to change a score from outside the test there. The scores of the test that candidates do not read SHALL stand last, apart from these, in the same words, and each once. Beside the candidate's name SHALL stand the download of their issued score report, if any.

#### Scenario: Candidate who asks what they scored
- **WHEN** an administrator opens the released result of a candidate who has 360 of 500 in `SKB`, 450 of 550 in `SKD`, given from outside the test, and the rank 12 of 500, which candidates read
- **THEN** "360 of 500", "450 of 550" with the control that changes it, and "12 of 500" stand first

#### Scenario: Test of one section that nobody named
- **WHEN** a teacher opens the result of 12 of 20 in a test assembled of one test part with one section, whose candidates read nothing
- **THEN** 12 of 20 stands there once, as the total score, and not again as that of the test part and of the section

#### Scenario: Points beside a score out of 100
- **WHEN** a teacher opens the result of 26 of 35 points in such a test, whose total is a score out of 100
- **THEN** 74.29 of 100 stands there as the total score, and 26 of 35 once

#### Scenario: Scores that rest on one nobody has given
- **WHEN** an administrator opens the result of an attempt whose `SKD`, from outside the test, nobody has given, in a test whose `NILAI_AKHIR` counts it, and whose candidates read neither
- **THEN** both stand last with "Waits for a score", and no number stands beside either

#### Scenario: Report that a candidate holds
- **WHEN** an administrator reads in Indonesian the result of a candidate whose score report has the number 7K3M9QX2T4HW8RNC, and presses "Unduh laporan skor" beside the name
- **THEN** the report is saved as `7K3M9QX2T4HW8RNC.pdf`, printed in Indonesian and in the time zone of the browser

### Requirement: Cut and withdrawal as the candidate reads them
Beside a final rank, the result of an attempt SHALL give the rule of the examination's cut, whether the entry is within it, and, of one whose result the cut leaves out at any rank, the score that it asks for. Of a withdrawn candidate it SHALL say that they read that they are no longer registered, or that they were moved to another examination, and SHALL NOT say of any score that they read it.

#### Scenario: Candidate who asks about the cut
- **WHEN** an administrator opens the released result of a candidate with the rank 8 of 39, whose code says "You are within the cut: 2 × 5 posts"
- **THEN** "Within the cut: 2 × 5 posts" stands beside the rank

#### Scenario: Candidate outside the cut at any rank
- **WHEN** an administrator opens the result of a candidate with the rank 3 of 44, outside a cut that holds 15, and for which only results count whose score "Passed" is true
- **THEN** beside the rank stands that the cut counts only these, and that this one is not among them, and the list of results says that it does not count for the cut

#### Scenario: Scores of a withdrawn candidate
- **WHEN** an administrator opens the result of a candidate withdrawn after its release, who had 13 of 13
- **THEN** under "What the candidate reads" stands that they are no longer registered for this examination, and 13 of 13 under "Scores"

#### Scenario: Result of a candidate who was moved
- **WHEN** an administrator opens the result of a candidate who has since been moved to another examination
- **THEN** under "What the candidate reads" stands that their code is no longer used, as they were moved to another examination

### Requirement: Results are read by a person
The result of an attempt SHALL list each question under the number the candidate saw, with their answer, the right one, and what it earned of the greatest score, one never opened too, so that the points add up in a test that weighs none. Above them it SHALL say how many are right and how many were never opened, with what those were worth. A question opened SHALL lead to it as the candidate saw it, with the marks where a person gave them. Identifiers SHALL be shown only where a score is traced.

#### Scenario: Points that add up
- **WHEN** an administrator opens the result of a candidate who answered the first of three questions, worth 5 points each, right, chose B in the second, where C is right, and never opened the third
- **THEN** "1 of 3 right. 1 was never opened, worth 5 points." stands above "5 of 5", "Answered B. C is right." with "0 of 5", and "Never opened." with "0 of 5"

#### Scenario: Essay of two criteria
- **WHEN** an administrator opens the result of a candidate whose third question, an essay, was marked 3 on "Content" and 2 on "Language", and whose language was then corrected to 4
- **THEN** the marks stand under "Content" and "Language", and the history says "Question 3 marked 3 (Content) + 2 (Language)" and "Question 3: Language corrected to 4"

#### Scenario: Pairs that a candidate left out
- **WHEN** an administrator opens the result of a candidate who opened a question of pairs worth 5 points, and answered nothing
- **THEN** its row says "Not answered." with "0 of 5", and not that it is not right

#### Scenario: Annulled question in a result
- **WHEN** an administrator opens the result of a candidate who answered an annulled question worth 5 points wrong
- **THEN** its row says "Annulled: everyone got its points." and "5 of 5", and it counts neither as right nor as wrong

#### Scenario: Question whose score is awaited
- **WHEN** an administrator opens the result of an attempt with a question answered right and a recording worth 5 points, which a program scores and has not scored yet
- **THEN** the row of the recording says "Waits for a score", and not "0 of 5", and above the questions stands "1 of 1 right."

#### Scenario: Results role before the close
- **WHEN** a staff member holding only the results role opens a result before its examination is closed
- **THEN** each question says what it earned, none its answer, and the screen says that the answers can be read once the examination is closed

#### Scenario: Parent who asks about a score
- **WHEN** an administrator opens the result of a candidate whose essay, the third question, was marked 4 of 5
- **THEN** "Question 3" stands with the essay's question, the candidate's text, and the score 4 of 5, without the item's key

### Requirement: Attempt that a result is of
Where the candidate made more than one attempt, the page of a result SHALL say which it is of, SHALL lead to each other completed one, and SHALL name the one that the rank goes by. It SHALL say of a result that the candidate can still cancel that they can, and of a cancelled one that it is never released.

#### Scenario: Result of an attempt that does not count
- **WHEN** an administrator opens the result of the first of two attempts, in an examination that ranks by the last
- **THEN** the page says "attempt 1" beside the candidate's number, and leads to attempt 2, by which the rank goes

#### Scenario: Result whose candidate has not chosen
- **WHEN** an administrator opens the result of a candidate who may cancel it and has not chosen, before the close
- **THEN** the page says that it is not released, and that the candidate may still cancel it until the examination closes

### Requirement: Digits of an answer
A number that was answered or is right, and one that traces a score, SHALL be shown in a result with each of its decimals, and a whole number with each of its digits.

#### Scenario: Answer wrong in the fourth decimal
- **WHEN** an administrator opens the result of a candidate who answered 0.0823 where 0.0821 is right
- **THEN** its row says "Answered 0.0823. 0.0821 is right."

#### Scenario: Long number wrong in its last digit
- **WHEN** an administrator opens the result of a candidate who answered 3273012345670002 where 3273012345670001 is right
- **THEN** its row says "Answered 3,273,012,345,670,002. 3,273,012,345,670,001 is right."

### Requirement: Scores without a label in a result
A result, and how it came about, SHALL call the score of a whole test "Total" and whether the candidate passed "Passed" where the test gives them no label, also to whoever may not read the test.

#### Scenario: Result of a test without labels for the results role
- **WHEN** a staff member holding only the results role opens the result of a candidate who passed, with 74 points, a test assembled with a pass mark, whose scores have no label
- **THEN** the scores are "Total", 74, and "Passed", Yes

### Requirement: How a result came about
The result of an attempt SHALL say how it came about, the latest first: when it was completed, by which version of a test, who gave or corrected each mark, annulled a question, had it rescored, gave a score from outside, ended the attempt for misconduct or cleared the candidate, each with the reason, and who released it; and SHALL lead whoever may invigilate to what happened meanwhile. A change of a score SHALL name its value before and after, and of each that candidates read that it changed.

#### Scenario: Parent who asks who decided
- **WHEN** an administrator opens how a result came about, whose essay a marker marked 4 and a colleague corrected to 5, and which is released
- **THEN** who released it stands first, then the colleague with the score from 4 to 5, the reason, and the total before and after, then the marker with the mark 4, and last the end of the attempt with "Biology XII, version 4", each with the time

#### Scenario: Attempt ended for misconduct and cleared
- **WHEN** an administrator opens how a result came about, whose attempt an invigilator ended for the reason "A second telephone on the desk", and whose candidate a colleague cleared after the release
- **THEN** "Cleared of misconduct" stands above the release, with the colleague and the reason, and "Ended for misconduct" below it, with the invigilator and theirs

#### Scenario: Score entered before the attempt
- **WHEN** an administrator opens how a result came about, whose score "SKD" a colleague entered as 350 five days before the candidate finished
- **THEN** right above the end of the attempt, with the time of it, stands that "SKD" came in as 350, and that the colleague entered it

#### Scenario: Score changed after the release
- **WHEN** an administrator opens how a result came about, whose score "SKD" a colleague gave as 350 and, after the release, as 450 with the reason "Typed wrong"
- **THEN** the change from 350 to 450 stands first, with the colleague, the reason, and the final score from 28.455 to 35.727, then who released the result, and then the score 350 with the colleague

#### Scenario: Question annulled and then corrected
- **WHEN** an administrator opens how a result came about, whose question 12 a colleague annulled with the reason "B and C are both right", and which was then rescored with a corrected version of it
- **THEN** the rescoring stands first, then "Question 12: everyone got its points" with the colleague, the reason, and the score before and after, then the end of the attempt

#### Scenario: Question annulled by a system of the organisation
- **WHEN** an administrator opens how a result came about, whose question 12 another client of the kernel annulled, which gave the candidate 5 points
- **THEN** "Question 12: everyone got its points" stands there with the time at which the result took it in and the score before and after, and without a person and a reason

#### Scenario: Pass mark and a key corrected after the release
- **WHEN** an administrator opens how a result came about, whose examination a colleague had rescored after the release with version 2 of question 5, "Planets", for the reason "C is right, and not A", and then with version 4 of the test, which moves the pass mark from 75 to 81, for the reason "The decree says 81"
- **THEN** the second stands first, with the colleague, "The decree says 81", "The scoring of the test: version 4 in place of version 2", "Pass mark of Total: from 75 to 81", and "Passed: from Yes to No", and then the first, with the colleague, their reason, "Question 5 “Planets”: version 2 in place of version 1", and the total before and after

#### Scenario: Scores over all candidates computed again
- **WHEN** an administrator opens how a result came about, whose cohort scores were computed twice, the second time after another candidate was withdrawn
- **THEN** both stand with their time, the second with "Penalaran Umum" from 541.29 to 548.02, and above it the new scale

### Requirement: New scale in how a result came about
How a result came about SHALL name each scale of the cohort scores computed since that of the first release (`specs/platform/cohort-scoring` "Scales since the first release"), with its time, who asked for it and why, if anybody did, and of each standardised score that it moved the mean, the standard deviation, and the number of candidates before and after. It SHALL say that the scale counts every result as it then stood, with each mark, outside score, withdrawal, and rescoring since the last.

#### Scenario: New scale without the withdrawn candidates
- **WHEN** an administrator opens how a result came about, after a colleague had the cohort scores computed again without two of 61 candidates, withdrawn since the release, for the reason "Two candidates were withdrawn"
- **THEN** the new scale stands there with the colleague and the reason, from the mean 6.45 and the standard deviation 2.58 over 61 candidates to the mean 6.39 and the standard deviation 2.6 over 59

#### Scenario: New scale after a rescoring that changed no points
- **WHEN** an administrator opens how a result came about, whose examination was rescored after two of 61 candidates were withdrawn, by which nobody's points changed and every cohort score did
- **THEN** the new scale stands there without a person, over 61 candidates before and 59 after, and says that it counts the withdrawals since the scale before as well as the rescoring

### Requirement: Changes that reached a result at once
Where one revision of a result took in several rescorings or annulments, as those asked for before the first of them had reached it, how it came about SHALL say once, with the time of the revision, that these reached the result at once. It SHALL name each of them with who asked for it, when, and why, and what it put in the place of what, and SHALL give what became of the scores once, as what all of them together changed.

#### Scenario: Two keys corrected at once
- **WHEN** an administrator opens how a result came about, whose examination one colleague had rescored with a corrected question 1, and another 6 seconds later with a corrected question 2, before the first had reached the result, which fell from 2 to 1
- **THEN** both stand under one entry, each with its colleague, its time, its reason, and its question, and below them once that the total went from 2 to 1

#### Scenario: Annulment and a corrected key at once
- **WHEN** an administrator opens how a result came about, whose question 4 was annulled and whose question 2 was corrected at the same moment, and which fell from 4 to 3
- **THEN** both stand under one entry, and the total from 4 to 3 stands under neither, but below them as what they changed together

### Requirement: Marks that count no more
Where staff read the marks of a response, beside its score and in how the result came about, the screen SHALL say out of how many points each was given, and of a mark that its marker changed, and of one given in another range than the question has, that it does not count and why.

#### Scenario: Mark its marker changed
- **WHEN** an administrator opens the result of an attempt whose essay a marker gave 3 and two minutes later 4
- **THEN** both marks stand with their times, the 3 as one that its marker changed, and nothing of the kind stands beside the 4

#### Scenario: Mark given out of other points
- **WHEN** an administrator opens the result of an attempt whose essay was marked 5 when it was worth 10 points, and which is worth 5 since a rescoring
- **THEN** the mark stands as 5 of 10, as one that does not count, since it was given out of 10 points and the question gives 5

### Requirement: Ranks that are not final
The list of results, the result of an attempt, and the workbook of the results SHALL call a rank that is not final (`specs/platform/ranks` "Final rank") the one so far, and the result SHALL say how many are still to be ranked. The list and the result SHALL say when a final one changed.

#### Scenario: Results before the last mark
- **WHEN** an administrator opens the results of a closed examination that ranks 28 entries while one essay awaits a mark, opens the result of the first, and saves the workbook
- **THEN** the list says "rank 1 of 28 so far", the result that this is the rank so far and 1 result is still to be ranked, and the workbook heads the ranks "Rank so far"

#### Scenario: Place that a correction changed
- **WHEN** they open the results after the correction of a mark has changed the final rank of the second
- **THEN** the list and the result of the second say when their place changed

### Requirement: Ranks at the release
In an examination whose candidates read their rank, the confirmation of a release SHALL say how many results are still to be ranked, if any, and that candidates see the rank so far until then, and not who is within a cut.

#### Scenario: Release while an essay awaits a mark
- **WHEN** an administrator presses the button that releases 28 results while the essay of the 29th awaits a mark
- **THEN** the confirmation says "The ranks are not final yet: 1 result is still to be ranked.", and releases nothing until it is confirmed

### Requirement: Score that ranks
The results of an examination that ranks SHALL show of each final attempt, in the place of its total, the score that the rank compares first, by the name that candidates read it by, with its greatest value, so that the scores stand in the order of the ranks beside them. One without a value SHALL be said to have none.

#### Scenario: Rank by a score over all candidates
- **WHEN** an administrator opens the results of an examination that ranks by its cohort score `TPS`, of which one candidate has the total 95 of 500, 612.4 of 1,000 in `TPS`, and the rank 1, another the total 125, 480.2, and the rank 2, and a third the total 130, no value in `TPS`, and the rank 3
- **THEN** the row of the first shows 612.4 of 1,000 beside the rank 1, that of the second 480.2 of 1,000 beside the rank 2, that of the third says that it has no score, and none its total

### Requirement: Terminated attempts are said
Each list of results SHALL say of an attempt that a request terminated that it was ended for misconduct, which is why its entry has no rank (`specs/platform/ranks` "No rank of a terminated attempt") and no score report.

#### Scenario: Attempt ended for misconduct
- **WHEN** an administrator opens the results of an examination that ranks, in which an invigilator terminated the attempt of one of two candidates
- **THEN** the row of that candidate says that their attempt was ended for misconduct and names no rank, and the row of the other names their rank alone

### Requirement: Sections cut short are said
Where a CAT engine's failure cut a section of an attempt short, the staff interface SHALL say so in each list of results and on the result of the attempt, which SHALL name the section.

#### Scenario: Section cut short
- **WHEN** an administrator opens the results of an examination, one of whose candidates lost the section "Planets" to a failure of its CAT engine, and then that candidate's result
- **THEN** the candidate's row says that it was cut short, no other row does, and the result names "Planets"

### Requirement: Decimals of a mean and a deviation
The mean and the standard deviation from which a standardised score was computed SHALL be shown with up to 10 decimals, so that the formula gives the score to its 2 decimals.

#### Scenario: Every score computed again by hand
- **WHEN** a staff member computes the formula shown for each number of points from 0 to 65, on the scale of 500 and 100, over 33 candidates with the mean 27.2727272727 and the standard deviation 4.1580351367
- **THEN** each is the standardised score of a candidate with these points

### Requirement: How a standardised score came about
Beside each standardised score, the result of an attempt SHALL say how it was computed: the formula with the candidate's own source, the scale, and the mean and standard deviation of the cohort (`specs/platform/cohort-scoring` "Mean and deviation of the cohort"), and that it lay beyond what the test allows, where it did. Of one that the last computation left as it was, of a withdrawn candidate or a cancelled result, it SHALL say that it is of an earlier scale, and of one that is due, nothing.

#### Scenario: Standardised score computed again by hand
- **WHEN** an administrator opens the result of a candidate with 1 point in `RAW` and 293.01 in the score standardised from it on the scale of 500 and 100, over 59 candidates with the mean 6.3898305085 and the standard deviation 2.6038885469
- **THEN** the score says "Computed as 500 + 100 × (1 − 6.3898305085) ÷ 2.6038885469", and what the mean and the standard deviation are of: `RAW`, or the name that candidates read it by

#### Scenario: Standardised score beyond the maximum
- **WHEN** they open that of a candidate with 15 points, whose score is the 800 that the test allows at most
- **THEN** the score says "Computed as 500 + 100 × (15 − 6.3898305085) ÷ 2.6038885469", and that this lies beyond what the test allows, so that the score is 800

#### Scenario: Standardised score of an earlier scale
- **WHEN** they open that of a withdrawn candidate, after the cohort scores were computed again without them
- **THEN** the score says that it is of an earlier scale, and shows no formula

#### Scenario: Standardised score that is due
- **WHEN** they open that of a candidate whose source was corrected a moment ago, so that their score alone is due, or the scores of all are
- **THEN** the score says that it is awaited, and neither a formula nor an earlier scale

#### Scenario: Standardised score while that of another candidate is due
- **WHEN** they open that of the candidate with 1 point, while the score of another, whose source was corrected a moment ago, is due
- **THEN** the score says how it was computed, as before

#### Scenario: Standardised score of a reinstated candidate
- **WHEN** they open that of a candidate reinstated after a new scale, once their score is computed on it
- **THEN** the score says how it was computed on the new scale

### Requirement: What was corrected is offered to rescore with
The interface SHALL list to a staff member with `results:write`, for a published or closed examination, what was corrected since, the latest first: its name, whether it is a question or the scoring of the test and what of it changed, when, and by whom where a staff member stored it. It SHALL rescore with it by one button in each row, which asks why, or say in its place why a rescoring would be refused. Where nothing was corrected, the page SHALL say so and lead to the questions of the test.

#### Scenario: Corrected question
- **WHEN** an administrator corrects a question of a closed examination, opens Rescore of it, presses the button in the row of the question, and enters why
- **THEN** the results say that they are being rescored, and once that has ended name the question, and the row is gone from the list

#### Scenario: Rescoring without a reason
- **WHEN** an administrator presses the button in a row, and leaves the reason empty
- **THEN** nothing is rescored, and the dialog says what to enter at the reason

#### Scenario: Question worth other points
- **WHEN** a question of the examination is corrected to be worth other points, and its test is changed to hold it
- **THEN** the row of the question says that it goes with the test, and leads to the questions of the test in place of its button, and the row of the test has its button, and says that it holds 1 corrected question

#### Scenario: Question about another passage
- **WHEN** an import brings a question of the examination about another passage than before, and its test, which holds both
- **THEN** the row of the question says that it is about another passage now and goes with the test, and leads to the questions of the test in place of its button

#### Scenario: Test with another time limit
- **WHEN** the latest version of the test has a corrected conversion table and another time limit for "Reading"
- **THEN** its row says that it cannot be used, because the time limit of "Reading" changed too, and has no button

#### Scenario: Nothing corrected
- **WHEN** an administrator opens Rescore of an examination of which nothing was corrected
- **THEN** the page says so, and leads to the questions of the test

### Requirement: What a correction changes is said before the press
The row of a question SHALL say what of it changed, or that nothing that candidates read or that scores did, and which earlier version it is again. Where its text or options changed, it SHALL say that whoever has started answered it as it read before, and, for when no answer was right then, SHALL lead to the page of the question, which gives everyone its points. The row of the test, and the question why, SHALL say so of each such question that it holds, and SHALL name each that it puts back.

#### Scenario: Option reworded and made the right answer
- **WHEN** an administrator opens the list once an option of a question was reworded and made its right answer, and the test holds that version
- **THEN** the row of the question says that its right answer and its text or options changed, and that whoever has started answered it as it read before, and has a button to rescore and a link to the question; the row of the test says so with the name of the question

#### Scenario: Right answer that candidates did not have
- **WHEN** they open it once an option was added to a question and made its right answer
- **THEN** the row says that it cannot be used, since candidates did not have that option, and that the page of the question can give everyone its points, and leads there

#### Scenario: Title alone changed
- **WHEN** they open it once the title alone of a question was changed
- **THEN** the row says that nothing that candidates read and nothing that scores has changed

#### Scenario: Question put back to an earlier version
- **WHEN** they open it once an older package was imported again, after the examination was rescored with the corrected question
- **THEN** the row says that the question is version 1 again, which a rescoring here has replaced, and what of it is another

#### Scenario: Test that puts a question back
- **WHEN** they press the button in the row of a test whose latest version has a corrected conversion table and holds that question
- **THEN** the row and the dialog say that this puts an earlier version of the question back, and to look at the row of the question first

### Requirement: What a rescoring undoes is said before the press
The row of a question or a test, a version like which was used here until a rescoring replaced it, SHALL say who asked for that, when, and why, where the assessment platform knows it. The row of a question that is annulled here, and the question why, SHALL say that everyone has its points and that rescoring with it takes them back, and the row SHALL NOT lead to giving everyone its points.

#### Scenario: Version that a colleague took back
- **WHEN** an administrator opens the list after a colleague rescored the examination with the earlier version of a question, for the reason "The meeting keeps B"
- **THEN** the row of the later version says that it was used here until a rescoring replaced it, with the name of the colleague, the time, and that reason

#### Scenario: Question mended after everyone got its points
- **WHEN** they open it once a question that is annulled here has another key and another text, and press the button in its row
- **THEN** the row and the dialog say that everyone has its points here and that rescoring takes them back, and the row does not lead to giving everyone its points

### Requirement: Rescoring is of what the list said
As its dialog is confirmed, the interface SHALL read again what the list says of the question or the test. Where that has changed, it SHALL rescore nothing, show the list as it is now, and say what the examination was rescored with since, or whose points everyone was given, by whom, and why, once that has ended. What a colleague asks for between the reading and the rescoring goes unseen: both are carried out.

#### Scenario: Two administrators rescore at once
- **WHEN** an administrator presses the button in a row that a colleague has rescored with since the list was read, and enters why
- **THEN** the page says so, and shows the list as it is now, without the row

#### Scenario: Everyone given the points while the reason is entered
- **WHEN** an administrator presses the button of a corrected question, a colleague then gives everyone its points, and the administrator enters why
- **THEN** nothing is rescored, so that everyone keeps the points, the page says so and who gave them, when, and why, and the row says that everyone has its points here and that rescoring takes them back

#### Scenario: Everyone being given the points as the reason is entered
- **WHEN** what the colleague asked for has not ended as the administrator presses
- **THEN** nothing is rescored either, the page says that somebody else is rescoring, and once that has ended who, and why

#### Scenario: Question put back while the reason is entered
- **WHEN** a colleague rescores with the corrected question in that time, and then with its earlier version again
- **THEN** nothing is rescored, the page says so, and names the colleague, the version, and the reason of the last, and the list is as it is now

### Requirement: Corrected passage is offered to whoever begins
In a published examination that list SHALL say of each corrected passage that whoever begins from now on reads it, that whoever has begun keeps theirs, and that no score changes. One button SHALL store the test's next version, which holds the passage, and rescore with it once asked why; to a staff member without `content:write` the row SHALL say that an author changes the test first. The question that asks why a question is taken SHALL name each corrected passage that is not taken with it.

#### Scenario: Passage corrected in an open examination
- **WHEN** an administrator who is an author too presses the button in the row of a corrected passage of a published examination, and enters why
- **THEN** the test has a next version, the dialog has asked whether whoever begins from now on is shown the passage, and the examination is rescored with that version

#### Scenario: Passage left half-way
- **WHEN** they cancel that dialog
- **THEN** nothing is rescored, and the row of the test names the passage and has its own button

#### Scenario: Picture of the instructions
- **WHEN** they open the list once a package was imported again in which nothing is another but a picture that the instructions of the test show, and press the button in the row of the test
- **THEN** the row and the dialog say that whoever begins from now on gets another picture, sound, or style in the instructions or the feedback of the test

#### Scenario: Question corrected beside its passage
- **WHEN** they press the button in the row of a corrected question of the same examination
- **THEN** the dialog says that whoever begins still reads the earlier version of the passage beside it

#### Scenario: Passage read by an administrator who is no author
- **WHEN** an administrator without `content:write` opens the list
- **THEN** the row of the passage has no button, and says that an author can put the correction into the test

### Requirement: Changes that a rescoring does not take
Beside each change that a rescoring of a published examination would be refused for, as of a question set or of the order of the test, the list SHALL say that the examination goes on with the earlier version, and SHALL lead a staff member with `examinations:write` to making another examination like it. Where the pass mark was taken out, it SHALL say that one which everyone reaches lets everyone pass.

#### Scenario: Pass mark taken out
- **WHEN** an administrator opens Rescore of an examination whose test had a pass mark, which its latest version lacks
- **THEN** the row says that it cannot be used, since the pass mark is gone, and that everyone passes once the test has one that everyone reaches, such as 0, and it is rescored with that

#### Scenario: Question taken out of a question set
- **WHEN** an administrator opens Rescore of a published examination, of whose test an author has taken a question out of a question set
- **THEN** the row of the set says that it cannot be used, since its questions changed, and that the examination goes on with the earlier version, and leads to making another examination like it

### Requirement: Question annulled in another examination
The list of what was corrected since an examination SHALL say of a question annulled in another one in which examination, when, by whom, and why, and SHALL lead a staff member who reads the item bank to the page of the question, which annuls it here too ("Points of a faulty question for everyone" of `specs/platform/staff-interface/questions`), in place of the button that rescores.

#### Scenario: Question annulled in session A
- **WHEN** an administrator opens Rescore of session B, one of whose questions was annulled in session A
- **THEN** its row names session A and the reason, and has a link to the question and no button

### Requirement: Keys in doubt are said before the release
The confirmation of a release SHALL say that the answers are still being counted, by which the keys are checked, or how many keys are in doubt.

#### Scenario: Release within the first seconds
- **WHEN** an administrator closes an examination of 30 candidates, opens its results, and presses "Release 30 results" while the answers are being counted
- **THEN** the confirmation says that the keys are not checked yet, and the results are released once it is confirmed

#### Scenario: Release with a key in doubt
- **WHEN** they press it once the answers are counted, and put 2 keys in doubt
- **THEN** the confirmation says "The keys of 2 questions may be wrong."

### Requirement: Corrections are said before the release
The confirmation of a release SHALL say first which questions were annulled in another examination, which were corrected since or put back to an earlier version, or how many where their titles are not told, and that the scoring of the test was, where this examination does not take it over, or that it could not be checked. It SHALL lead a staff member with `results:write` to the page that rescores, and SHALL tell any other to ask an administrator.

#### Scenario: Release of session B
- **WHEN** an administrator presses the button that releases the results of session B, a question of which was annulled in session A and another corrected since
- **THEN** the confirmation names both questions before anything else, with a link to Rescore, and releases nothing until it is confirmed

#### Scenario: Release of session B by the results role
- **WHEN** a staff member holding only the results role presses that button
- **THEN** the confirmation names the question that was annulled, says "1 question corrected since this examination, but not used here.", and tells them to ask an administrator, without a link

#### Scenario: Scoring corrected before the release
- **WHEN** an administrator has corrected the scoring of the test after the close, and presses that button
- **THEN** the confirmation says that the scoring of the test was corrected and is not used here, and does not name the test among the questions

#### Scenario: Question put back before the release
- **WHEN** they press that button where the examination was rescored with a corrected question, which was then put back
- **THEN** the confirmation says "Put back since to a version that a rescoring here replaced", names the question, does not say that it was corrected, and leads to Rescore, where nothing is chosen

#### Scenario: Corrections that could not be checked
- **WHEN** the assessment platform counts a release without what was corrected
- **THEN** the confirmation says that it could not be checked whether a question was corrected

### Requirement: What a rescoring changed is shown
As soon as a rescoring has ended, the examination's results SHALL say how many scores and ranks it changed, and lead to a page of them (`specs/platform/rescoring` "What a rescoring changed"). The page SHALL say what the examination was rescored with, or which question was annulled, by whom, as the role may read it, when, and why, and how many rows are gone; of rescorings compared as one it SHALL say so. While its cohort scores are computed, the results SHALL say that instead.

#### Scenario: Changes read by the results role
- **WHEN** a staff member holding only the results role opens what a rescoring changed that Citra Dewi asked for
- **THEN** the page says that a colleague asked for it, with the time and the reason

#### Scenario: Candidate withdrawn after a rescoring
- **WHEN** a rescoring changed 40 scores, and one of the candidates is then withdrawn
- **THEN** the page is still headed by the 40, and says that 1 of these results is no longer listed, and why

#### Scenario: Rescoring that changed nothing
- **WHEN** a rescoring with a version that corrects a word of a question ends
- **THEN** the results and the page say that no score and no rank changed, and the page does not say who sees a new score

#### Scenario: Points of a faulty question for everyone
- **WHEN** an administrator opens what changed after Rina Halim annulled "Public policy cycle" for the reason "B and C are both right"
- **THEN** the page says that everyone who got the question was given its points by Rina Halim, with the time and the reason, and names no version

#### Scenario: Two rescorings that ran at once
- **WHEN** two administrators rescored an examination with one question each, the second before the rescoring of the first had ended
- **THEN** the page names both questions, each with who asked for it, and says that the changes are those of the two together

#### Scenario: Rescoring of an examination with cohort scores
- **WHEN** a rescoring of an examination that states a cohort score ends
- **THEN** its results say that the cohort scores are being computed, and once they are, without being loaded again, how many scores and ranks changed

#### Scenario: Everyone whose result changed is gone
- **WHEN** a rescoring changed the scores of 2 candidates, and both are then withdrawn
- **THEN** the page says once that everyone whose result changed has left the examination, and offers no workbook

### Requirement: Whether candidates have read a changed score
The page of what a rescoring changed SHALL say whether anybody may have read a score: once a result is released, that whoever has theirs sees the new score, or the one that stands now where the row has changed again; before that, where candidates may cancel a result, that nothing is released, but they may have read their earlier score to choose; otherwise that nobody has seen a score. Where candidates read `nothing`, or it lists no row, it SHALL say none of these.

#### Scenario: Results not released
- **WHEN** no result of the examination is released, and its candidates may not cancel one
- **THEN** the page says that no candidate has seen a score yet

#### Scenario: Results released by staff
- **WHEN** staff have released a result of the examination
- **THEN** the page says that whoever has their result sees the new score

#### Scenario: Results released at completion
- **WHEN** the results are released `at_completion`, and one candidate has ended the attempt
- **THEN** the page says that whoever has their result sees the new score

#### Scenario: Score read before the choice
- **WHEN** a candidate has read 3 points and cancelled the result, no result of the examination is released, and a rescoring gives them 4
- **THEN** the page says that no result is released yet, but that candidates may have read their earlier score, and not that nobody has seen one

### Requirement: Candidates who cancelled on the old score
Where candidates may cancel a result, the page of what a rescoring changed SHALL ask staff, before a release and after it, to tell whoever cancelled theirs, if its score changed, that the same code now shows the new one and lets them keep it. Where it lists no row, it SHALL NOT.

#### Scenario: Result cancelled on the old score
- **WHEN** a candidate has cancelled a result of 3 points, staff have released the others, and a rescoring gives the candidate 4
- **THEN** the page says that whoever has their result sees the new score, and asks to tell whoever cancelled theirs that the same code now shows the new score and lets them keep the result

### Requirement: Who passes after a rescoring
Where results that passed before a rescoring do not any more, or the other way round, the page of what it changed SHALL say how many there are of each, and that they lead the list.

#### Scenario: Results that no longer pass
- **WHEN** a corrected key changed 30 scores, by which 8 results no longer pass and 2 now do
- **THEN** the page says so, and lists the 8 first and then the 2

### Requirement: What a rescoring changed while scores are computed
While an examination is rescored again, or its cohort scores are computed, the page of what the last rescoring changed SHALL begin with that, SHALL NOT say who has read a score, and SHALL list what has changed once that has ended, without being loaded again. While every result waits for its cohort scores, it SHALL say so, and lead to them.

#### Scenario: Cohort scores refused after the first rescoring
- **WHEN** an examination is rescored for the first time, and the computation of its cohort scores is then refused
- **THEN** the page says that every result waits for the cohort scores, with a link to them

#### Scenario: Rescored again while the page is open
- **WHEN** an administrator reads what a rescoring changed, and a colleague rescores the examination again
- **THEN** the page says first how many results are rescored, that none has a score until that is done, and that what follows is of the rescoring before, and then lists what the second rescoring changed

### Requirement: Who asked for a rescoring
The page of what a rescoring changed SHALL call whoever asked for a rescoring by the name that they have now, or by that of a former staff member ("Former staff members are told apart" of `specs/platform/staff-interface/settings`).

#### Scenario: Rescoring that a former staff member asked for
- **WHEN** the name of the administrator who asked for a rescoring is removed, and another opens what it changed
- **THEN** the page says that a former staff member rescored the examination, with the last 4 characters of their identifier

### Requirement: Rows of what a rescoring changed
Each row of what a rescoring changed SHALL hold the candidate, the total before and after, or the one that stayed, with its name if candidates read it by one, both ranks, and by its name each other score that changed, SHALL say where the candidate cancelled the result or the row has changed again since, and SHALL lead to it. The page SHALL offer the whole list as a workbook.

#### Scenario: Scores and ranks after a corrected key
- **WHEN** an administrator opens what a rescoring changed that Citra Dewi asked for with version 3 of "Public policy cycle", for the reason "C is right, and not B", and that moved one candidate from 3 to 4 points and from rank 2 to 1, and another, whose 3 points stayed, from rank 2 to 3
- **THEN** the page is headed "1 score and 2 ranks changed", names the question, the version, and Citra Dewi with the time and the reason, and lists the first with "3 to 4" and "rank 2 to 1", and the second with "Still 3" and "rank 2 to 3"

#### Scenario: Rescored test without a total
- **WHEN** an administrator opens what a rescoring changed of a test that has the scores "TPS" and "Literasi" and no total, and that moved the "TPS" of one candidate from 612 to 640
- **THEN** the row of the candidate says "TPS: 612 to 640"

#### Scenario: Cancelled result among those that changed
- **WHEN** a rescoring gives a point to a candidate who had read 3 points at the end of the attempt and cancelled the result
- **THEN** the row of the candidate has "3 to 4" and "Cancelled by the candidate", and no rank

#### Scenario: Cohort scores computed again after a rescoring
- **WHEN** a rescoring changed the score "Standard score" of a candidate from 548.51 to 569.08 and the total "Points" from 8 to 9, and the cohort scores are then computed again, which gives them 578
- **THEN** the row still says "Standard score: 548.51 to 569.08" and "Points: 8 to 9", and beside them "Changed again since"

#### Scenario: Changes as a workbook
- **WHEN** an administrator saves the changes of 250 candidates
- **THEN** the workbook has a row for each, with the number, the name, whether the result is cancelled, whether it has changed again since, both scores, and both ranks as numbers

### Requirement: Rescoring that goes on is said
While an examination is rescored, its results and the result of each attempt SHALL say how far that is, and that until it has ended none has a score and none can be released (`specs/platform/rescoring` "Results while a rescoring goes on"), and SHALL show what it changed once it has ended. A page that is open as the rescoring begins SHALL say so within 15 seconds while it is shown, without a reload.

#### Scenario: Result opened while its examination is rescored
- **WHEN** an administrator opens the result of an attempt while a rescoring of its examination has done 1 of 2 attempts, and leaves it open
- **THEN** the result says so in the place of the score, and once the rescoring has ended shows the new score and the rank, and says nothing of it any more

#### Scenario: Rescoring begun while a result is open
- **WHEN** an administrator has the result of an attempt open, and a colleague has its examination rescored
- **THEN** within 15 seconds the result says so in the place of the old score, and once the rescoring has ended shows the new one

### Requirement: Results that wait for cohort scores
While every result of a closed examination awaits its cohort scores and none is being computed (`specs/platform/cohort-scoring` "Cohort scores that count no more"), its results and the result of each attempt SHALL say so and SHALL lead to its cohort scores, which SHALL say what they wait for, or why the last computation was refused and what mends it, with a link to the result of the attempt that the refusal names.

#### Scenario: Computation refused
- **WHEN** an administrator opens the results of a closed examination whose last cohort score computation was refused with `source_missing`, and from there its cohort scores
- **THEN** the results say that every one of them waits for the cohort scores, and these that one attempt has no value of the outcome standardised or waits for a score it rests on, and that this score is to be given, or the test corrected and the examination rescored

### Requirement: Scores a rescoring left are said
Where a rescoring left the score of a question as it was (`specs/platform/rescoring` "Scores a rescoring left"), the result of the attempt SHALL say, with the question, which version it was not scored with and why, and what can be done, and SHALL lead a staff member with `results:write` to the question, to correct it once more.

#### Scenario: Rescoring that left a score
- **WHEN** an administrator opens the result of a candidate who tried a question twice, in an examination that was then rescored with version 2 of it
- **THEN** the result says with the question that version 2 did not score it, since they tried it more than once, and leads to the question

#### Scenario: Rescoring with a version that shows other numbers
- **WHEN** an administrator opens the result of a candidate to whom version 2 of a question would have shown other numbers, in an examination that was then rescored with it
- **THEN** the result says so with the question, and that a correction that keeps the numbers the candidate saw can score it

### Requirement: Scores of a CAT engine a rescoring left are said
Where a rescoring outdated a score that a CAT engine computed (`specs/platform/rescoring` "Scores of a CAT engine a rescoring left"), the result SHALL say so with the score, and to a staff member with `results:write` that whoever runs the engine computes it again and that it is entered by "Change". The window that gives everyone the points of a question, and the screen that rescores with a corrected one, SHALL say before that such a score stays.

#### Scenario: Ability from before a corrected key
- **WHEN** an administrator opens the screen that rescores an adaptive test with a corrected question, and then the result of a candidate whose ability a CAT engine computed by the old key
- **THEN** the screen says that a score of the engine stays as it was, and the result says so with the ability, and what to do

### Requirement: Results with a score a rescoring left are found
The results of an examination SHALL say in how many of them a rescoring left a score (`specs/platform/rescoring` "Results with a score a rescoring left"), and SHALL lead to those alone. Each list of results SHALL say so of the attempt.

#### Scenario: Results that kept a score
- **WHEN** a rescoring left the score of one of two candidates, and an administrator opens the results of the examination and chooses those that kept a score
- **THEN** the results say that 1 kept a score, the row of that candidate alone says so, and it alone is shown once chosen

### Requirement: Score from outside the test
The result of an attempt that awaits a score from outside the test SHALL name it. It SHALL offer a staff member with `results:write` to give one its CAT engine left out a value, for which it says the range, or to go without it, once it has said what goes with it, and later to change it, for which it asks the reason once the result is released. For a score from elsewhere, which the entry holds, it SHALL lead them to the screen of the candidate, to enter it and to change it.

#### Scenario: Score of an earlier stage
- **WHEN** an administrator opens a result that awaits "Nilai SKD", which its test needs from elsewhere, and opens it again once the entry holds 350
- **THEN** it leads to the screen of the candidate, first beside the name of the score it waits for, and then beside 350 to change it

#### Scenario: Ability the CAT engine left out
- **WHEN** an administrator opens a result that awaits "Ability", from -4 to 4, enters 5, then 0.7, and later goes without it
- **THEN** the screen refuses 5 beside the field with the range, takes 0.7 and awaits nothing more, then says that the scores computed from "Ability", the rank, and the report may go with it, and once this is confirmed that the result goes without "Ability"

### Requirement: Solutions with the result
The settings of an examination SHALL offer that candidates read the solutions with their result only where they see it as soon as they end, and SHALL say beside that choice that whoever has finished can tell the others the answers. Beside the choice that candidates see their rank they SHALL say from when, and by which attempt.

#### Scenario: Practice test with explanations at once
- **WHEN** an administrator prepares a practice test that may be taken 3 times and ranks by the total, lets candidates see their result as soon as they end, and chooses the solutions with it
- **THEN** the settings say that whoever has finished can tell the others the answers, and of the rank that it goes by the first attempt, so far as soon as they end and for good after the close, and they are saved

#### Scenario: Release given back to staff
- **WHEN** the same administrator then has the result shown once staff release it
- **THEN** the solutions are shown after the close, and nothing asks when

### Requirement: Solutions that the test does not allow
Where an examination is to show its candidates the solutions, and its test shows none, its creation, its settings, and the page that publishes it SHALL say so, with what candidates see instead and, while it is a draft, what would change it. None of them SHALL list when candidates see the solutions among what a publication fixes.

#### Scenario: Test that does not allow its solutions
- **WHEN** an administrator makes an examination of an imported test that declares no `show-solution`, and has its candidates see the solutions
- **THEN** the screen says that the test does not allow its solutions to be shown, that candidates see their score and answers without them, and that `show-solution` is set in the program the test came from; and it says nothing of it once candidates are to see their score and answers

#### Scenario: Last look before solutions that nobody would see
- **WHEN** the administrator opens the page of that draft to publish it
- **THEN** it says above Publish what the creation said, and names no time at which candidates see the solutions

#### Scenario: Published examination whose test allows no solutions
- **WHEN** the administrator opens the settings of that examination after its publication, which fixed its test
- **THEN** they say that candidates see their score and answers without the solutions, and tell nobody to change the test

### Requirement: Result withdrawn after the close
The result of an attempt of a closed examination SHALL offer who may release results to withdraw the candidate, and SHALL then say that they are withdrawn, since when, by whom, and why, and offer the way back. Each SHALL ask for a reason, and say who reads it and what follows for the candidate's result, for their score report and rank and the ranks of the others where a rank or a report changes, and for the cohort scores of an examination that has them.

#### Scenario: Result withdrawn and given back
- **WHEN** an administrator opens a released result of a closed examination, chooses to withdraw the candidate, writes the reason, and confirms, and later chooses the way back with another reason
- **THEN** the result says first that the candidate is withdrawn, with the reason and the administrator's name, and at the end no longer, and its history lists both with their reasons

#### Scenario: Withdrawn by a colleague meanwhile
- **WHEN** an administrator who has written why a candidate is withdrawn presses the button after a colleague has withdrawn them for another reason, and presses it again
- **THEN** the screen says each time that they were withdrawn already and that the reason was not kept, shows the colleague's, and does not reinstate them

#### Scenario: Verdict taken back where nobody is ranked
- **WHEN** an administrator opens the way back for a withdrawn candidate, or for a terminated one, in an examination without ranks, score reports, and cohort scores
- **THEN** the screen names none of the three

#### Scenario: Terminated candidate reinstated
- **WHEN** an administrator opens the way back for a withdrawn candidate whose attempt was also terminated, in an examination with ranks and score reports
- **THEN** the screen promises neither a rank nor a score report

#### Scenario: Withdrawn candidate in the list of results
- **WHEN** an administrator opens the results of an examination, one of whose entries was withdrawn after the close
- **THEN** the row of that candidate says that they are withdrawn, and gives them no rank

#### Scenario: Cohort scores after a withdrawal
- **WHEN** an administrator opens the cohort scores of a closed examination
- **THEN** the screen says that withdrawn candidates are left out from the next computation on, beside the control that computes the scores again

### Requirement: Termination lifted on a result
The result of an attempt that a request terminated SHALL say that it was ended for misconduct, and SHALL offer whoever may release results to clear the candidate (`specs/platform/invigilation` "Lifting a termination"). The screen SHALL ask for a reason, and say who reads it, that it cannot be undone, and what follows, as "Result withdrawn after the close" states it.

#### Scenario: Candidate cleared of misconduct
- **WHEN** an administrator opens the result of a candidate whose attempt was terminated, chooses to clear them, writes the reason, and confirms
- **THEN** the result no longer says that the attempt was ended for misconduct, and offers only to withdraw the candidate

#### Scenario: Result read by who releases none
- **WHEN** a staff member with `results:read` and not `results:release` opens that result before
- **THEN** it says that the attempt was ended for misconduct, and offers nothing

### Requirement: Results as a workbook
The table that the results of an examination offer for download SHALL be an Excel workbook, with headings and states in the language of the interface, each outcome under the label the test gives it, each moment by the clock of whoever downloads it, whose time zone its heading names, a number as a number, and a candidate's number as it was entered. Its name, and a heading beside those of its first sheet, SHALL say when it was asked for, by the same clock.

#### Scenario: Results opened in a spreadsheet
- **WHEN** an administrator downloads in Indonesian the results of an examination in which the candidate `0042`, in the room "Lab 1", has 32.0909 in the outcome labelled "Nilai akhir", on a computer in the time zone `Asia/Jayapura`
- **THEN** the workbook has the columns "Nomor", "Ruang", "Mulai (WIT)", and "Nilai akhir" among others, and in the candidate's row the text 0042, "Lab 1", the state "Final", and the number 32.0909

#### Scenario: Results saved twice
- **WHEN** a teacher downloads in Indonesian the results of "Kimia XI" on 11 January 2027 at 16:41, on a computer in the time zone `Asia/Jakarta`, and again after a rescoring on the next day
- **THEN** the first file is called "hasil Kimia XI 2027-01-11 16.41.xlsx", the last heading of its first sheet reads "Keadaan per Sen, 11 Jan 2027, 16.41 WIB", and those of the second file name the next day

#### Scenario: Grade with a sign
- **WHEN** an administrator saves the results of a test that gives one candidate the grades "-" and "+1", and the two fields "A" and "B" in one outcome
- **THEN** the cells of the workbook hold the texts "-", "+1", and "A, B"

### Requirement: Candidates without an attempt in the workbook
The sheet of the results SHALL also hold a row for each candidate who has made no attempt and is not withdrawn, with how they stand in the words of the list of the candidates, and no score.

#### Scenario: Class of which two did not sit
- **WHEN** an administrator downloads in Indonesian the results of an examination that Ani took, to which Budi never came, and to which Citra was not admitted
- **THEN** Budi and Citra each have a row without a score, with "Tidak hadir" and "Ditolak" once the examination is closed, and with "Belum datang" for Budi before that

### Requirement: Scores of the workbook in the words of the screens
A score without a label SHALL be headed in the workbook as "Total" or "Passed", or, for whoever may read the test, by the title of its test part or section. One that repeats another SHALL be left out, as that of the only section of a test; beside a total out of 100, where it differs from it, it SHALL stand once, headed as the points.

#### Scenario: Workbook of a test of one section that nobody named
- **WHEN** a teacher downloads in Indonesian the results of a test assembled of one test part with one section and a pass mark, whose candidates read nothing
- **THEN** the sheet has the columns "Total" and "Lulus", and none for the test part or the section

#### Scenario: Workbook with points beside a score out of 100
- **WHEN** a teacher downloads in Indonesian the results of such a test, in which a candidate has 26 of 35 points, and whose total is a score out of 100
- **THEN** the candidate's row holds 74.29 under "Total" and 26 under "Poin", once

#### Scenario: Workbook of a test of two sections
- **WHEN** a teacher downloads the results of a test of the sections "Membaca" and "Menulis", whose candidates read the total alone
- **THEN** the scores of the sections stand under "Membaca" and "Menulis"

#### Scenario: Workbook for the results role
- **WHEN** a staff member holding only the results role, who may not read the test, downloads the results of the same test as in the first scenario
- **THEN** the columns are "Total", "Lulus", and the identifiers of the test part and the section

### Requirement: Questions and answers in the workbook
The workbook SHALL also hold a sheet with a row for each question, how many opened it, how many were right, how often each answer was given, and the share of the points of the other questions that those who were right have on average, and that of the rest; and a sheet with a row for each answer. A candidate SHALL count by their first attempt. What was asked and answered SHALL be left out for whoever may not read it.

#### Scenario: Questions and answers in a spreadsheet
- **WHEN** a teacher downloads in Indonesian the results of an examination, in which one of two candidates chose the right "C" in question 1, and the other "B"
- **THEN** the sheet "Soal" says of question 1 that 2 opened it, 1 was right, 50 %, and "B: 1; C: 1", and the sheet "Jawaban" has a row for each answer, with the key, "Ya" or "Tidak", and the points

#### Scenario: Questions of a candidate with two attempts
- **WHEN** a candidate answered question 1 right in their first attempt and wrong in their second
- **THEN** the sheet of the questions counts them once, among those who were right, and that of the answers holds both

#### Scenario: Typed answer that reads as something else
- **WHEN** candidates typed `{"base":{"string":`, `=1+1`, and a text of 10,000 characters as their answers, and an administrator downloads the results
- **THEN** the sheet of the answers holds each as it was typed, and that of the questions names the last by its first 99 characters and `…`

### Requirement: What the shares of a question are of
The share of right answers to a question SHALL be of the answers known to be right or wrong. The share of the points of the other questions SHALL be of those that have points and a greatest score.

#### Scenario: Question of which some await a mark
- **WHEN** 4 candidates opened a question, 1 was right, 1 was wrong, and 2 await its mark
- **THEN** the sheet of the questions says that 4 opened it, that 1 was right, and 50 %

#### Scenario: Question without a greatest score
- **WHEN** a candidate has 1 of 1 and 3 of 4 points in two questions, and 1 point in a third that declares no greatest score
- **THEN** they have 80 % of the points beside the third question, and 75 % beside the first

### Requirement: Results without their answers
Where the answers cannot be read, or their table is longer than the longest text a browser holds, of 536,870,888 bytes, which some 4,000,000 short answers fill, the workbook SHALL hold the results alone, and the page SHALL say so and offer the table of the answers for download by itself.

#### Scenario: More answers than a workbook takes
- **WHEN** an administrator downloads the results of an examination whose table of the answers has 536,870,889 bytes
- **THEN** a workbook of the results is saved, and the page says that it holds no answers, beside a control that saves their table

#### Scenario: Answers that cannot be given
- **WHEN** an administrator downloads the results of an examination, and the assessment platform answers the request for its answers with an error
- **THEN** a workbook of the results is saved, and the page says that it holds no answers, beside a control that saves their table

### Requirement: Questions named to look at
The sheet of the questions SHALL name, of those not annulled, one as perhaps wrongly keyed where the assessment platform has its key in doubt (`specs/platform/results-release` "Key in doubt"); else, with 30 answers or more known to be right or wrong, as perhaps too hard where fewer than 3 in 10 were right, and as perhaps too easy where more than 9 in 10 were. Until the answers are counted, its heading SHALL say so. The results SHALL lead there from the questions to check.

#### Scenario: Question with a wrong key
- **WHEN** an administrator downloads the results of an examination of 30 candidates, and the key of its question 1 is in doubt
- **THEN** question 1 is named "Perhaps the key is wrong", also where 2 of the 30 cancelled their result, and the sheet then names no other question

#### Scenario: Wrong key of a shuffled test
- **WHEN** a staff member holding only the results role downloads the results of a closed examination of 40 candidates who saw its two questions in an order of their own, and the key of "Tides" is in doubt
- **THEN** "Tides" is named "Perhaps the key is wrong", as in the workbook of an administrator

#### Scenario: Workbook before the answers are counted
- **WHEN** an administrator downloads the results of an open examination whose results staff release
- **THEN** the column of what to look at is headed "Look at it (keys not checked yet)"

### Requirement: Standardised scores compare within one examination
The page that sets the cohort scores of an examination, and, where one of them is `standardised`, its settings and the control that downloads its results, SHALL say that a standardised score compares the candidates of that examination alone, and that sessions to be compared belong in one examination, each in a room with hours of its own.

#### Scenario: Results of two examinations to be ranked together
- **WHEN** an administrator opens the download of the results of an examination with a `standardised` cohort score, to rank them with those of another
- **THEN** the page says that the standardised scores compare the candidates of this examination alone

#### Scenario: Make-up of an examination with a standardised score
- **WHEN** an administrator opens the settings of an examination with a `standardised` cohort score, to make another like it for those who were absent
- **THEN** the settings say that its standardised scores compare its own candidates alone, and that sessions to be compared belong in one examination, each in a room with hours of its own

### Requirement: Score reports downloaded in one file
The results of an examination that issues score reports SHALL offer, behind "More", the download of its reports in one file to print, or of those of one room where it has several, and SHALL say that whoever has none is listed first, with the reason.

#### Scenario: Reports of one room
- **WHEN** an administrator opens "More" on the results of an examination with the rooms "Lab 1" and "Lab 2", chooses "Lab 2", and downloads the score reports
- **THEN** the browser saves one PDF document of the reports of that room, named after it
