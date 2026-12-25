# platform/rescoring Specification

## Purpose

Defines how an examination is scored again with another version of a question, and what its results say of a score that the rescoring left as it was.

## Requirements

### Requirement: Rescoring an examination
A request with `results:write` SHALL rescore a published or closed examination with a version of an item of the item bank in the place of the version its test presents, through the kernel, and SHALL return the kernel's refusal of a replacement the kernel does not accept. The examination SHALL report the progress of a rescoring as the kernel reports it. A final result whose processing stops with that version SHALL be final no more until a later rescoring scores it.

#### Scenario: Wrong answer key
- **WHEN** an administrator rescores a closed examination of 30 completed attempts with version 2 of the item `q7`, whose correct response differs from version 1's, and the rescoring ends
- **THEN** each attempt whose score for `q7` changed is returned with its new `SCORE`, and the candidate of a released entry reads the new score

#### Scenario: Final result that awaits its score again
- **WHEN** an administrator rescores a closed examination that ranks its entries with a version of `q7` whose response processing stops at the kernel's bound on its work (`specs/kernel/results` "Processing that stopped"), and then with one whose processing ends
- **THEN** after the first rescoring an entry that answered `q7` has no rank and a release that names it is refused with `result_not_final`, and after the second it is ranked and released

#### Scenario: Replacement the kernel refuses
- **WHEN** an administrator rescores an examination with a version of `q7` that declares another response
- **THEN** the assessment platform refuses with the kernel's reason, and no result changes

#### Scenario: Answer of the kernel lost
- **WHEN** the kernel accepts a rescoring with version 2 of the item `q7`, the assessment platform fails before it records it, and a second administrator rescores the examination with version 3 within 2 minutes
- **THEN** the audit trail holds a record of each rescoring, each naming the administrator who asked for it

#### Scenario: Rescoring the kernel never received
- **WHEN** a request to rescore an examination with the version of `q7` that an earlier rescoring put in place is lost before the kernel receives it
- **THEN** the audit trail holds the record of the earlier rescoring alone

### Requirement: Replacements and the end of a rescoring
An examination SHALL list the item versions its rescorings put in the place of those its test presents, each by the item's QTI identifier and version, as the kernel lists them for its delivery. When the kernel records the end of a rescoring, the assessment platform SHALL record one `examination.rescored` event, with itself as the actor, holding the examination with those item versions.

#### Scenario: Replacements listed
- **WHEN** an administrator reads an examination rescored with version 2 of the item `q7`
- **THEN** the examination lists version 2 of `q7` among its replacements

#### Scenario: Examination never rescored
- **WHEN** an administrator reads an examination that was never rescored
- **THEN** the examination lists no replacement

#### Scenario: Rescoring ended
- **WHEN** an administrator rescores an examination of 30 completed attempts, and the kernel's rescoring ends
- **THEN** the log holds no `examination.rescored` event while attempts remain to be re-evaluated, and one once the rescoring has ended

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
