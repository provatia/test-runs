# platform/rescoring Specification

## Purpose

Defines how an examination is scored again with a corrected question, the corrected scoring of its test, or the points of a faulty question for everyone, what that changed, and what its results say of a score that the rescoring left as it was.

## Requirements

### Requirement: Rescoring an examination
A request with `results:write` SHALL rescore a published or closed examination, through the kernel, with a version of an item of the item bank in the place of the one its test presents, or with a version of its test whose scoring, or items, were corrected, for a reason of 1 to 500 characters, and SHALL return the kernel's refusal. It SHALL refuse one as `specs/platform/cohort-scoring` "New scale while a counted result lacks a score" says.

#### Scenario: Wrong answer key
- **WHEN** an administrator rescores a closed examination of 30 completed attempts with version 2 of the item `q7`, whose correct response differs from version 1's, and the rescoring ends
- **THEN** each attempt whose score for `q7` changed is returned with its new `SCORE`, and the candidate of a released entry reads the new score

#### Scenario: Rescoring without a reason
- **WHEN** an administrator asks to rescore an examination with a version of a question, and then with one of its test, without a reason
- **THEN** the assessment platform refuses both, naming the reason, and no result changes

#### Scenario: Wrong conversion table
- **WHEN** an administrator rescores a closed examination whose results are released with version 2 of its test, whose conversion table is corrected
- **THEN** once the rescoring has ended, each candidate reads the score, the label, and the range that version 2 gives, and the cohort scores, the rank, and the export hold the new scores

#### Scenario: Question worth other points
- **WHEN** the first of two questions of 1 point each is corrected to be worth 3, the test of a closed examination is changed to hold it, and an administrator asks to rescore the examination with the question, and then with the test
- **THEN** the first request is refused, and after the second a candidate with both answers right has 4 of 4, and before it 2 of 2

#### Scenario: Replacement the kernel refuses
- **WHEN** an administrator rescores an examination with a version of `q7` that declares another response
- **THEN** the assessment platform refuses with the kernel's reason, and no result changes

#### Scenario: Rescored while a released result lacks a score
- **WHEN** an administrator rescores an examination in which a released candidate's interview, which the cohort score counts, was set to none
- **THEN** the assessment platform refuses with 409 and the code `source_missing`, naming the attempt, and no result changes

#### Scenario: Answer of the kernel lost
- **WHEN** the kernel accepts a rescoring with version 2 of the item `q7`, the assessment platform fails before it records it, and a second administrator rescores the examination with version 3 within 2 minutes
- **THEN** the audit trail holds a record of each rescoring, each naming the administrator who asked for it

#### Scenario: Answer lost of a rescoring of the other kind
- **WHEN** the kernel accepts a rescoring with version 2 of the examination's test, the assessment platform fails before it records it, and a second administrator rescores the examination with version 2 of the item `q7` within 2 minutes
- **THEN** the audit trail holds a record of each rescoring, each naming the administrator who asked for it

#### Scenario: Rescored by one of two whose answers are lost
- **WHEN** two administrators ask to rescore an examination with the same version of `q7`, both read a failure, and the kernel received the second alone
- **THEN** the audit trail holds one record of the rescoring, which names the second administrator

#### Scenario: Rescoring the kernel never received
- **WHEN** a request to rescore an examination with the version of `q7` that an earlier rescoring put in place is lost before the kernel receives it
- **THEN** the audit trail holds the record of the earlier rescoring alone

### Requirement: Final result that a rescoring opens again
A result that was final SHALL be so no more where the processing of the version that a rescoring puts in place stops, until a later rescoring scores it, and where that version gives an outcome another range than its mark was given in, until the response is marked again or a later version gives that range (`specs/platform/marking` "Marks in another range").

#### Scenario: Final result that awaits its score again
- **WHEN** an administrator rescores a closed examination that ranks its entries with a version of `q7` whose response processing stops at the kernel's bound on its work (`specs/kernel/results` "Processing that stopped"), and then with one whose processing ends
- **THEN** after the first rescoring an entry that answered `q7` has no rank and a release that names it is refused with `result_not_final`, and after the second it is ranked and released

#### Scenario: Essay worth fewer points
- **WHEN** the test of a closed examination counts a question of 2 points, one of 5 twice, and an essay of 10 points, one candidate has 22 of 22 with the mark 10, another 18 of 22 with the mark 8, both released and ranked, and an administrator rescores the examination with a version of the test whose essay is worth 8
- **THEN** neither has a rank, and both await a mark, their totals without a value for staff and for the candidates, until the essays are marked 8 and 4 and the first is first with 20 of 20 and the second has 14 of 20

### Requirement: Annulling a question
A request with `results:write` SHALL annul a question of a published or closed examination, through the kernel (`specs/kernel/results` "Annulling an item"), with a reason of 1 to 500 characters, so that everyone who was given it has its points. The audit trail SHALL name who annulled which question, and the result of each attempt that has its points SHALL give who annulled it, when, and why, also once a later rescoring took its place.

#### Scenario: Two right answers found after the release
- **WHEN** Rina Halim annuls a question worth 5 points of a closed examination whose results are released, with the reason "B and C are both right", and one candidate chose C and another never opened it
- **THEN** once the rescoring has ended each has 5 points more, their candidates read the new scores, and each result names Rina Halim, the time, and the reason

#### Scenario: Question corrected after it was annulled
- **WHEN** the examination is then rescored with a version of the question whose key is C
- **THEN** the second candidate has the score they had at first, and the result still gives the annulment with its reason

#### Scenario: Annulment without a reason
- **WHEN** an administrator annuls a question without a reason
- **THEN** the assessment platform refuses, naming the reason, and no result changes

#### Scenario: Two administrators annul one question
- **WHEN** two administrators annul the same question of an examination at once
- **THEN** one is accepted and the other refused, and the audit trail names the one alone, with the examination and with the question

#### Scenario: Answer lost of an annulment
- **WHEN** the kernel accepts an annulment, and the assessment platform fails before it records it
- **THEN** the audit trail holds, within 3 minutes, a record that names the administrator and the question

### Requirement: Whom an annulment reaches
Before a question is annulled, a request with `results:write` SHALL read how many candidates of the examination were given it, by now, how many of them still write, and the points it gives them, or why it cannot be annulled: `annulled`, where it is so already, `marked`, where a person gives its score, or `no_highest_score`, where it does not say how many points it gives at most.

#### Scenario: Candidate who still writes
- **WHEN** of the four candidates of an examination two have ended their attempts, one still writes, and one has not started, and an administrator asks whom annulling a question worth 5 points reaches
- **THEN** the answer is 3 candidates, 1 of whom still writes, and 5 points

#### Scenario: Essay that a person marks
- **WHEN** an administrator asks whom annulling an essay reaches
- **THEN** the answer is `marked`, and no points

### Requirement: Progress of a rescoring
An examination SHALL report the progress of a rescoring, as the kernel reports it, from when it is asked for until every reading gives what it changed: the replacements, the version whose scoring gives the results, and the ranks computed from the new scores. Until the kernel is known to have accepted it, and between the kernel's end of it and that moment, it SHALL report 0 attempts rescored, skipped, and remaining.

#### Scenario: Results read as a rescoring ends
- **WHEN** an examination ranks three entries of 1, 0, and 0 right answers, a rescoring with a corrected answer key gives them 0, 1, and 0, and an administrator reads its results as soon as it reports no rescoring
- **THEN** the second entry has the score 1 and the rank 1, and the others the score 0 and the rank 2

#### Scenario: End the assessment platform has not read
- **WHEN** the kernel has ended a rescoring whose events the assessment platform has not read, and an administrator reads the examination
- **THEN** it reports a rescoring with 0 attempts remaining, and none once the events are read

### Requirement: Results while a rescoring goes on
While a rescoring of an examination goes on ("Progress of a rescoring"), no result of it SHALL count, since some scores are those of the corrected version and others are not: each SHALL be returned without the value of an outcome and, unless it is cancelled, with the status `awaiting_rescoring`, to its candidate, to staff, and on the score board, and none SHALL be ranked, nor released, kept, or cancelled by a request.

#### Scenario: Results read while a rescoring goes on
- **WHEN** a rescoring doubles the points of a test of 2 points, and has revised the first of two released results with every answer right, and not the second
- **THEN** both are returned with the status `awaiting_rescoring` and without a score, to their candidates and to staff, until it has ended

#### Scenario: Release while a rescoring goes on
- **WHEN** an administrator releases one of two results of a closed examination, rescores it, and asks to release every result, and then the other by its entry, before the rescoring has ended
- **THEN** the first request releases nothing more and names the other entry with `result_not_final`, and the second is refused, until the rescoring has ended

#### Scenario: Delivery deleted while a rescoring goes on
- **WHEN** another client of the kernel deletes the delivery of an examination before a rescoring of it has ended
- **THEN** the rescoring ends, and a release of the examination's completed entries releases them

### Requirement: Version that gave a score
Each result SHALL be returned with the labels, the maxima, and the outcomes for candidates that the version of the test declares which gave its scores, also where a rescoring skipped its attempt (`specs/kernel/results` "Rescoring progress and replacements"): to its candidate, to staff, in a document, and in a score report.

#### Scenario: Result of an attempt that a rescoring skipped
- **WHEN** a rescoring that doubles the points of a test of 2 points has ended, and skipped the second of two results with every answer right
- **THEN** the first is returned with 4 of 4 and the second with 2 of 2

### Requirement: Replacements and the end of a rescoring
An examination SHALL list the item versions its rescorings put in the place of those its test presents, each by the item's title, QTI identifier, and version, as the kernel lists them for its delivery, and SHALL name the version of its test whose scoring a rescoring put in place, once that rescoring has ended. When the kernel records the end of a rescoring, the assessment platform SHALL record one `examination.rescored` event of its own, holding both and each rescoring so far.

#### Scenario: Replacements listed
- **WHEN** an administrator reads an examination rescored with version 2 of the item `q7`
- **THEN** the examination lists version 2 of `q7` among its replacements

#### Scenario: Scoring of the test corrected
- **WHEN** an administrator rescores an examination with version 2 of its test, and the rescoring ends
- **THEN** the examination names version 2 as the version of its test that scores it, which it did not before the end, and the `examination.rescored` event holds it

#### Scenario: Examination never rescored
- **WHEN** an administrator reads an examination that was never rescored
- **THEN** the examination lists no replacement

#### Scenario: Rescoring ended
- **WHEN** an administrator rescores an examination of 30 completed attempts, and the kernel's rescoring ends
- **THEN** the log holds no `examination.rescored` event while attempts remain to be re-evaluated, and one once the rescoring has ended

### Requirement: Last rescoring named
Once a rescoring that a request asked for has ended, an examination SHALL name it to a request with `results:read`, with who asked for it, why, when it ended, and how many scores and ranks it changed, until another has ended. Where its results then await cohort scores, it SHALL name it once they do no more (`specs/platform/cohort-scoring` "Cohort scores that count no more"). Rescorings of which one is asked for before another is named SHALL be named, in the kernel's order, and compared as one.

#### Scenario: Annulment named
- **WHEN** Rina Halim annuls the question "Oxide", worth 5 points, for the reason "B and C are both right", in an examination of two candidates of whom one answered it wrong and the other never opened it, and the rescoring ends
- **THEN** the examination names the question, Rina Halim, and the reason, and no version, with 2 scores changed, and the `examination.rescored` event says that the question was annulled

#### Scenario: Last rescoring and the invigilator role
- **WHEN** a staff member holding only the invigilator role reads that examination
- **THEN** it names no rescoring that has ended

#### Scenario: Second rescoring before the first has ended
- **WHEN** an administrator rescores an examination with version 2 of the item `q7`, another rescores it with version 2 of `q9` before the first rescoring has ended, and both end
- **THEN** the examination names both, each with who asked for it, and the list compares with what stood before the first

#### Scenario: Two versions of a question at the same moment
- **WHEN** two administrators each rescore an examination with another version of a question at the same moment, and the kernel accepts first what was asked for last
- **THEN** the examination names last the version that the kernel accepted last, which scores every result

#### Scenario: Refused rescoring after one that ended
- **WHEN** an examination was rescored with version 2 of `q7`, and the kernel refuses the next rescoring
- **THEN** the examination still names the first, and its list is as it was

#### Scenario: Examination with cohort scores
- **WHEN** an examination ranks two candidates by a `standardised` cohort score with the mean 500 and the standard deviation 100, which gives the first 600 and the second 400, and a rescoring takes from the first the one point that parted them
- **THEN** the examination names no rescoring that ended while the cohort scores are computed again, and then this one with 2 scores and 1 rank changed: the list holds the second with 400 and then 500 and the rank 2 and then 1, and the first with 600 and then 500

#### Scenario: Cohort scores that await a mark
- **WHEN** a rescoring lets go the mark of an essay that every cohort score counts with, and three days later a marker marks it, or an administrator takes the cohort scores from the examination
- **THEN** the examination names no rescoring that ended for those three days, and within a minute of the mark or the change this one, with what each score and rank was before it and is since

#### Scenario: Second rescoring before the cohort scores are computed
- **WHEN** a rescoring of an examination with cohort scores has ended, and the kernel accepts another before the cohort scores are computed again
- **THEN** the examination names neither until the second has ended and the cohort scores are computed, and then both, and the list compares with what stood before the first

#### Scenario: Refused rescoring before the cohort scores are computed
- **WHEN** the kernel refuses that other rescoring
- **THEN** the examination names the first once the cohort scores are computed

### Requirement: What a rescoring changed
A request with `results:read` SHALL list each result whose score, or by which the rank of its entry, was another at the end than when the rescoring was asked for, with both, and whether it is cancelled: first those without a rank before or after, then from the greatest rise in rank to the greatest fall. The scores are the numbers and truth values a result holds for `SCORE` and the outcomes its candidates read. An entry's rows SHALL go when it is withdrawn or its candidate erased.

#### Scenario: Scores and ranks before and after
- **WHEN** an examination ranks Ana with 4 points, and Budi, Citra, and Dedi with 3 each, and an administrator rescores it with a corrected answer key that gives Budi a point and takes one from Dedi
- **THEN** once the rescoring has ended, the examination names it with 2 scores and 3 ranks changed, and the list holds Budi with 3 and then 4 and the rank 2 and then 1, Citra with 3 before and after and the rank 2 and then 3, and Dedi with 3 and then 2 and the rank 2 and then 4, in this order

#### Scenario: Score taken by a rescoring
- **WHEN** the response processing of the version that the four are rescored with stops for Citra
- **THEN** the list starts with Citra, with 3 and the rank 2 before and neither after

#### Scenario: Cohort score at work as a rescoring is asked for
- **WHEN** a released candidate is given another score for the interview, and an administrator asks for a rescoring that takes a point from them before their cohort score is computed from it
- **THEN** the list holds them without a cohort score before the rescoring and with the one after it, and gives the point they had and that it is gone

#### Scenario: Mark given while a rescoring runs
- **WHEN** the result of an entry awaits a mark as the rescoring is asked for, and is final at its end
- **THEN** the list does not hold it

#### Scenario: Cancelled result
- **WHEN** Ana has cancelled their result, and a rescoring takes a point from it and gives half a point to Budi
- **THEN** the list holds both, Ana's as cancelled and without a rank

#### Scenario: Candidates gone since
- **WHEN** Budi's candidate record is erased, and Citra's entry is withdrawn
- **THEN** the list holds Dedi alone, and nothing kept of the comparison tells what the scores or the ranks of the other two were

### Requirement: Results that a rescoring has pass or not
Ahead of all others, the list of "What a rescoring changed" SHALL have the results that passed the test before the rescoring, as its outcome `PASS` has it, and do not any more, and then those that pass and did not, both in the order stated there. The examination SHALL give how many there are of each, as the comparison counted them.

#### Scenario: Key corrected at the pass mark
- **WHEN** a corrected answer key takes a point from Dedi, who passed and does not any more, and gives one to Budi, who passes before and after, and one to Citra, who did not and now does
- **THEN** the examination gives 1 result that passed and does not any more and 1 that did not and now does, and the list holds Dedi, Citra, and then Budi and whoever Budi overtook

### Requirement: Rows of a rescoring's changes
Each score in "What a rescoring changed" SHALL have the label that candidates read it by, if they do. Of each row, the list SHALL say whether a score or a rank in it has changed since the rescoring, as by a mark, a withdrawal, or a computation of the cohort scores; of a score that the next rescoring changes, as soon as the assessment platform has taken it in. The examination SHALL give, beside how many scores and ranks the rescoring changed, how many rows have gone since.

#### Scenario: Changed again after a rescoring
- **WHEN** a rescoring changed the cohort scores of all three entries of an examination and moved Budi from the third rank to the second, and the first ranked is then withdrawn
- **THEN** the examination gives one result as no longer listed, and the list says that Budi's row has changed since, and says it of the other one left only once the cohort scores are computed again

#### Scenario: Ability that is due since a rescoring
- **WHEN** a rescoring lets the mark of a result go whose ability is to be written again once it is marked, and staff read what changed before that
- **THEN** the row gives the ability before and none after, and does not say that it has changed since

#### Scenario: Total that candidates read by a name
- **WHEN** candidates read the `SCORE` of the test as "Points"
- **THEN** each row gives that score the label "Points"

### Requirement: Score that a rescoring lets go
Where a result awaits a score or a run of processing that ends, before a rescoring or after it, the list of "What a rescoring changed" SHALL give each score that does not rest on it as it stands then, and no value of the others. Of a result that awaited a mark before, it SHALL compare the scores that it held then, and no rank. One whose settled mark is being changed at either time SHALL be compared by the mark it has, and one whose cohort score is due at the end without it, both by no rank.

#### Scenario: Mark outside the range of the new version
- **WHEN** a result holds 5 for an essay and, for the candidate to read, `SCORE` and the points of the question on moons, and the examination is rescored with a version of the essay worth 4 at most
- **THEN** the list gives `SCORE` before and no value after, and the points of the question on moons both before and after

#### Scenario: Result that awaits its mark
- **WHEN** a result holds 0 for the question on moons and its essay awaits a mark, and the examination is rescored with a version that gives everyone the point of the question on moons
- **THEN** the list gives the points of that question as 0 and then 1, and no `SCORE`

#### Scenario: Processing of another question stopped
- **WHEN** Dedi's `SCORE` is 1, and the examination is rescored twice with a version of a question outside `SCORE` whose response processing stops
- **THEN** the first list gives Dedi's `SCORE` as 1 before and after, and a rank before alone, and the second list does not hold them

#### Scenario: Mark on its way as a rescoring is asked for
- **WHEN** a changed mark of Ana, whose `SCORE` is 4, awaits an adjudication as an administrator asks for a rescoring that gives everyone the point of the question on moons
- **THEN** the list gives Ana's `SCORE` as 4 before and after, the points of that question as 0 and then 1, and no rank

#### Scenario: Adjudication that lasts through a rescoring
- **WHEN** a settled mark of Budi is changed while the rescoring runs, and nobody has adjudicated it at its end
- **THEN** the list says neither that Budi's `SCORE` has gone nor that the rank has

#### Scenario: Point taken from a candidate without an interview
- **WHEN** a cohort score is computed from a total that adds an interview, a candidate reinstated after the release has one answer right and no interview, and a rescoring with a corrected answer key takes the point
- **THEN** the list gives their `SCORE` before and after, no cohort score, and no rank

#### Scenario: One of two marks let go
- **WHEN** an essay has 4 for `SCORE` and 5 for `STYLE`, on which the `SCORE` of the test does not rest, and the examination is rescored with a version in which `STYLE` is worth 4 at most
- **THEN** the list gives `SCORE` as 4 before and after

### Requirement: What was corrected since an examination
A request with `results:write` SHALL list what was corrected since a published or closed examination, as the kernel lists the corrected content of its delivery (`specs/kernel/results` "Corrected content of a delivery"), each with the name of the staff member who stored it. Where a credential or the operator stored it, or the staff member is removed, it SHALL name nobody.

#### Scenario: Question and test corrected
- **WHEN** Rina Halim corrects a question of a closed examination, and Dewi Lestari then imports its test with a corrected conversion table
- **THEN** the list has the test with "conversion table" and Dewi Lestari, and then the question with Rina Halim, each with the time

#### Scenario: Correction stored by a program
- **WHEN** a platform credential stores the next version of a question of the examination
- **THEN** the question is listed with the time, and names nobody

#### Scenario: Corrections of a draft
- **WHEN** an administrator asks for what was corrected since a draft
- **THEN** the assessment platform refuses with `examination_not_published`, as it refuses to rescore a draft

### Requirement: What a later version changes
Each question that "What was corrected since an examination" lists, and each that its test there holds, SHALL say what of it is another than in the version that scores the examination, as the kernel compares them (`specs/kernel/results` "Corrected content of a delivery"): its right answer, another rule of its scoring, what a candidate reads, a file, its explanation, or its guide for markers.

#### Scenario: Option reworded and made the right answer
- **WHEN** the option "Saturn" of a question is reworded to "Mars" and made its right answer, and of another question the title alone is changed
- **THEN** the list says of the first that its right answer and its text changed, and of the second that nothing did, and the release names the first alone

#### Scenario: Right answer that candidates did not have
- **WHEN** a question is given a fourth option, which is made its right answer
- **THEN** the list says that a rescoring would be refused for an option that candidates did not have, and it is refused

### Requirement: Later version that is an earlier one again
Each question and test that "What was corrected since an examination" lists, and each question that the test there holds, SHALL say which earlier version it is again, if it is one, and whether a rescoring of the examination replaced a version like it. Of each question and test listed it SHALL name who asked for the last such rescoring, when, and why, or nobody where another client of the kernel did.

#### Scenario: Wrong key put back by an older package
- **WHEN** an examination is rescored with version 2 of a question, whose key is corrected, and the package that holds version 1 is then imported again
- **THEN** the list says that the question is version 1 again, which a rescoring replaced, with who asked for it and why, the release names it as put back and not as corrected, and the key of version 2 can be said to be right

#### Scenario: Correction that was the mistake
- **WHEN** an author changes the right key of a question, an administrator rescores the examination with it, and the author then puts the first key back
- **THEN** the release names the question as put back to a version that a rescoring replaced, and once the examination is rescored with it names nothing, and everyone has the points of before

#### Scenario: Version that a colleague took back
- **WHEN** an examination is rescored with version 2 of a question, and Rina Halim then rescores it with version 1 for the reason "B stays"
- **THEN** the list has version 2 as one that Rina Halim had replaced, with the time and that reason

#### Scenario: Question put back that the test holds
- **WHEN** the latest version of the test has a corrected conversion table, and holds a question that is an earlier version again
- **THEN** the test names the question, and that it is version 1 again

### Requirement: Passages and question sets changed since an examination
Of a published examination, "What was corrected since an examination" SHALL also hold each passage and each question set that whoever starts next is presented as it was (`specs/kernel/results` "Changed stimuli and sections of a delivery"), and the test SHALL name each corrected passage that it holds, and say whether it shows another file itself. A rescoring with that version of the test SHALL present them to whoever starts afterwards, and no result SHALL say that it was corrected by them.

#### Scenario: Passage corrected while a practice examination is open
- **WHEN** one candidate has read their result and another is in the middle as an author corrects the passage of a question, an administrator stores the test's next version and rescores the examination with it, and a third candidate then starts
- **THEN** the list holds the passage, which goes with a version of the test, then the test, which names the passage and no scoring, and then nothing; the third reads the corrected passage and the second the one they began with; no score and no rank has changed, and the result of the first says nothing of a correction

#### Scenario: Picture of the instructions while an examination is open
- **WHEN** the package of the test of a published examination is imported again in which nothing is another but a picture that the instructions of a section show
- **THEN** the list holds the test alone, which says that it shows another file, names no scoring, no item, and no passage, and goes with a rescoring

#### Scenario: Question about another passage
- **WHEN** the package of the test of a published examination is imported again with its passage under another identifier, and the examination is then closed
- **THEN** the list holds the question, which goes with a version of the test, and the test, which holds it and names the passage; once the examination is closed the test names no passage, and the release names the question alone

#### Scenario: Question taken out of a set while an examination is open
- **WHEN** an author takes one of two questions out of a question set of the test of a published examination, and the examination is then closed
- **THEN** the list holds the set, which a rescoring would be refused for its questions, and nothing once it is closed

### Requirement: Question annulled here that was corrected
Each question that "What was corrected since an examination" lists SHALL say whether it is annulled in the examination, where everyone has its points until a rescoring with the later version takes them back.

#### Scenario: Question mended after everyone got its points
- **WHEN** a question is annulled in an examination, and an author then stores a version with another key
- **THEN** the list says that the question is annulled there, and of a still later version no more once the examination is rescored with the first

### Requirement: Questions annulled in another examination
What was corrected since an examination SHALL hold before its versions each item of its test that is annulled in another examination and not in it, once, by the last annulment: with the version that scores it, when, by whom as for a version, in which examination, and with the reason. An item that the examination presents in a later version than the one annulled SHALL NOT be listed. Nothing SHALL be annulled by itself.

#### Scenario: Question annulled in session A
- **WHEN** Rina Halim annuls a question in session A, with the reason "B and C are both right", and an administrator asks for what was corrected since session B, which presents the same version of it
- **THEN** the list has the question first as annulled, with session A, Rina Halim, the time, and the reason, and the scores of session B are as they were

#### Scenario: Question annulled in both
- **WHEN** the question is then annulled in session B too
- **THEN** the list of session B does not hold it

#### Scenario: Question corrected after it was annulled elsewhere
- **WHEN** the question is corrected, and session C is published with the corrected version
- **THEN** the list of session C does not hold the annulment in session A

### Requirement: Marks that a corrected version has given again
Each version that "What was corrected since an examination" lists, and that a rescoring could take, SHALL say of how many responses a mark that counts was given in another range than it gives the outcome (`specs/platform/marking` "Marks in another range"), with the question, the outcome, and both ranges. The staff interface SHALL say so before the rescoring is asked for.

#### Scenario: Maximum mistyped
- **WHEN** the version of the test corrected since holds an essay whose maximum of 50 was lowered to 5 by mistake, and four responses are marked, one of them 5
- **THEN** the test is listed with 4 responses marked from 0 to 50 where it gives 0 to 5, and the staff interface says beside the button that rescores with it that 4 answers were marked out of 50 points, that this version gives 5, and that they would have to be marked again

#### Scenario: Maximum raised
- **WHEN** the version corrected since gives 55 where four responses are marked out of 50
- **THEN** it is listed with 4 responses marked from 0 to 50 where it gives 0 to 55

#### Scenario: Text corrected
- **WHEN** the version corrected since differs in the text of its essay and gives the same points
- **THEN** it is listed with no such response, and the staff interface says nothing of marks

### Requirement: Scores a rescoring left
Where a rescoring leaves an item out of a result (`specs/kernel/results` "Items a rescoring leaves out"), the result of the attempt SHALL name with the item the version it was not scored with and the reason, `tried_more_than_once`, `shown_otherwise`, or `answer_unreadable`, until a later rescoring scores the item.

#### Scenario: Item tried more than once
- **WHEN** an administrator rescores an examination with a new version of an adaptive item, which one of two candidates tried twice and the other once, and the rescoring ends
- **THEN** the result of the first keeps its score and names that version and `tried_more_than_once` with the item, and the result of the second has its new score and names neither

#### Scenario: Item the version shows otherwise
- **WHEN** an administrator rescores an examination with a version of an item that prints another number than the one a candidate answered
- **THEN** the result of the candidate keeps its score and names that version and `shown_otherwise` with the item

#### Scenario: Item scored again by a later rescoring
- **WHEN** that examination is then rescored with a version of the item that is not adaptive
- **THEN** the result of the first candidate has the score of their last answer and names no version it was not scored with

### Requirement: Scores of a CAT engine a rescoring left
Where a rescoring or an annulment outdates an outcome that a CAT engine computed (`specs/kernel/results` "Rescoring of an adaptive section"), the result of the attempt SHALL say so of the outcome, until a value is given for it, the same one included ("Giving an outcome a CAT engine left out" of `specs/platform/results`). What is read before a question is annulled, and each corrected question of "What was corrected since an examination", SHALL say whether the test has such an outcome.

#### Scenario: Key corrected in an adaptive test
- **WHEN** an administrator corrects the key of a question by which a CAT engine computed a candidate's `THETA` of 0.4, rescores the examination, and then gives `THETA` 0.4 again
- **THEN** the list of corrected content says before that such a score stays, the result names `THETA` as outdated and counts among those with a score left once rescored, and neither once it is given

### Requirement: Results with a score a rescoring left
The results of an examination and those of a candidate record SHALL say of each attempt whether a rescoring left the score of an item of it ("Scores a rescoring left"), or of a CAT engine, or the last one skipped it (`specs/kernel/results` "Attempts that cannot be re-evaluated"), and those of an examination SHALL be filterable by it. Counting a release SHALL state of how many results of the examination, but those cancelled, that is so.

#### Scenario: Results with a score left counted and found
- **WHEN** a rescoring left the score of one of the two results of an examination, and that of a cancelled one, and a later rescoring then scores each
- **THEN** the examination counts 1 such result and lists it alone after the first rescoring, and counts and lists none after the second

#### Scenario: Attempt that a rescoring skipped
- **WHEN** a rescoring skips the attempt of the one result of an examination, and a later rescoring skips none
- **THEN** the examination counts 1 such result and lists it alone after the first rescoring, and counts and lists none after the second
