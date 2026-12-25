# platform/rescoring Specification

## Purpose

Defines how an examination is scored again with a corrected question or the corrected scoring of its test, and what its results say of a score that the rescoring left as it was.

## Requirements

### Requirement: Rescoring an examination
A request with `results:write` SHALL rescore a published or closed examination, through the kernel, with a version of an item of the item bank in the place of the one its test presents, or with a version of its test whose scoring, or items, were corrected, and SHALL return the kernel's refusal. A final result whose processing stops with that version SHALL be final no more until a later rescoring scores it.

#### Scenario: Wrong answer key
- **WHEN** an administrator rescores a closed examination of 30 completed attempts with version 2 of the item `q7`, whose correct response differs from version 1's, and the rescoring ends
- **THEN** each attempt whose score for `q7` changed is returned with its new `SCORE`, and the candidate of a released entry reads the new score

#### Scenario: Wrong conversion table
- **WHEN** an administrator rescores a closed examination whose results are released with version 2 of its test, whose conversion table is corrected
- **THEN** once the rescoring has ended, each candidate reads the score, the label, and the range that version 2 gives, and the cohort scores, the rank, and the export hold the new scores

#### Scenario: Question worth other points
- **WHEN** the first of two questions of 1 point each is corrected to be worth 3, the test of a closed examination is changed to hold it, and an administrator asks to rescore the examination with the question, and then with the test
- **THEN** the first request is refused, and after the second a candidate with both answers right has 4 of 4, and before it 2 of 2

#### Scenario: Final result that awaits its score again
- **WHEN** an administrator rescores a closed examination that ranks its entries with a version of `q7` whose response processing stops at the kernel's bound on its work (`specs/kernel/results` "Processing that stopped"), and then with one whose processing ends
- **THEN** after the first rescoring an entry that answered `q7` has no rank and a release that names it is refused with `result_not_final`, and after the second it is ranked and released

#### Scenario: Replacement the kernel refuses
- **WHEN** an administrator rescores an examination with a version of `q7` that declares another response
- **THEN** the assessment platform refuses with the kernel's reason, and no result changes

#### Scenario: Answer of the kernel lost
- **WHEN** the kernel accepts a rescoring with version 2 of the item `q7`, the assessment platform fails before it records it, and a second administrator rescores the examination with version 3 within 2 minutes
- **THEN** the audit trail holds a record of each rescoring, each naming the administrator who asked for it

#### Scenario: Answer lost of a rescoring of the other kind
- **WHEN** the kernel accepts a rescoring with version 2 of the examination's test, the assessment platform fails before it records it, and a second administrator rescores the examination with version 2 of the item `q7` within 2 minutes
- **THEN** the audit trail holds a record of each rescoring, each naming the administrator who asked for it

#### Scenario: Rescoring the kernel never received
- **WHEN** a request to rescore an examination with the version of `q7` that an earlier rescoring put in place is lost before the kernel receives it
- **THEN** the audit trail holds the record of the earlier rescoring alone

### Requirement: Progress of a rescoring
An examination SHALL report the progress of a rescoring, as the kernel reports it, until every reading gives what the rescoring changed: the replacements, the version whose scoring gives the results, and the ranks computed from the new scores. Between the kernel's end of it and that moment, it SHALL report 0 attempts rescored, skipped, and remaining.

#### Scenario: Results read as a rescoring ends
- **WHEN** an examination ranks three entries of 1, 0, and 0 right answers, a rescoring with a corrected answer key gives them 0, 1, and 0, and an administrator reads its results as soon as it reports no rescoring
- **THEN** the second entry has the score 1 and the rank 1, and the others the score 0 and the rank 2

#### Scenario: End the assessment platform has not read
- **WHEN** the kernel has ended a rescoring whose events the assessment platform has not read, and an administrator reads the examination
- **THEN** it reports a rescoring with 0 attempts remaining, and none once the events are read

### Requirement: Replacements and the end of a rescoring
An examination SHALL list the item versions its rescorings put in the place of those its test presents, each by the item's title, QTI identifier, and version, as the kernel lists them for its delivery, and SHALL name the version of its test whose scoring a rescoring put in place, once that rescoring has ended. When the kernel records the end of a rescoring, the assessment platform SHALL record one `examination.rescored` event, with itself as the actor, holding the examination with both.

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

### Requirement: Scores a rescoring left
Where a rescoring leaves an item out of a result (`specs/kernel/results` "Items a rescoring leaves out"), the result of the attempt SHALL name with the item the version it was not scored with and the reason, `tried_more_than_once`, `shown_otherwise`, or `score_out_of_range`, until a later rescoring scores the item.

#### Scenario: Item tried more than once
- **WHEN** an administrator rescores an examination with a new version of an adaptive item, which one of two candidates tried twice and the other once, and the rescoring ends
- **THEN** the result of the first keeps its score and names that version and `tried_more_than_once` with the item, and the result of the second has its new score and names neither

#### Scenario: Item the version shows otherwise
- **WHEN** an administrator rescores an examination with a version of an item that prints another number than the one a candidate answered
- **THEN** the result of the candidate keeps its score and names that version and `shown_otherwise` with the item

#### Scenario: Mark above what the version allows
- **WHEN** an administrator rescores an examination with a version of an essay that allows 12 points at most, and the essay of a candidate holds 15
- **THEN** the result of the candidate keeps the 15 and names that version and `score_out_of_range` with the essay

#### Scenario: Item scored again by a later rescoring
- **WHEN** that examination is then rescored with a version of the item that is not adaptive
- **THEN** the result of the first candidate has the score of their last answer and names no version it was not scored with

### Requirement: Results with a score a rescoring left
The results of an examination and those of a candidate record SHALL say of each attempt whether a rescoring left the score of an item of it ("Scores a rescoring left"), and those of an examination SHALL be filterable by it. Counting a release SHALL state of how many results of the examination, but those cancelled, that is so.

#### Scenario: Results with a score left counted and found
- **WHEN** a rescoring left the score of one of the two results of an examination, and that of a cancelled one, and a later rescoring then scores each
- **THEN** the examination counts 1 such result and lists it alone after the first rescoring, and counts and lists none after the second
