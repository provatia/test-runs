# platform/results-documents Specification

## Purpose

Defines how results leave the assessment platform as documents of QTI Results Reporting 3.0, which another system reads without knowing this one.

## Requirements

### Requirement: Result as a QTI document
The assessment platform SHALL return to a request with `results:read` the current result of a completed attempt as an `assessmentResult` document that is valid against the XSD of QTI Results Reporting 3.0. Its `testResult` SHALL name the test by its QTI identifier and hold each outcome of the test with its value, its cardinality and base type, and the maximum, the views, and the interpretation the test declares for it.

#### Scenario: Total and section scores
- **WHEN** a platform credential reads as a QTI document the result of an attempt at the test `algebra-1`, whose `SCORE` is 47 of 60
- **THEN** the document's `testResult` has the identifier `algebra-1` and an outcome `SCORE`, a single float, of the value 47 and the `normalMaximum` 60

#### Scenario: Attempt in progress
- **WHEN** a platform credential reads as a QTI document the result of an attempt that is not completed
- **THEN** the assessment platform responds with 404, as it does for the result itself

### Requirement: Items of a QTI document
To a request that also has `content:read`, the document SHALL hold an `itemResult` for each item presented, in the order presented and named by its reference in the test, with the candidate's response, the values of its outcomes and template variables, the number of tries, and the time spent. To any other request it SHALL hold the `testResult` alone.

#### Scenario: Response to a choice
- **WHEN** a platform credential with both scopes reads the document of an attempt whose second item, `I2`, was answered with the option `B` and scored 1
- **THEN** the second `itemResult` is `I2` with the `sequenceIndex` 2, the response `B`, and `SCORE` 1

#### Scenario: Credential without the content scope
- **WHEN** a platform credential with `results:read` alone reads the same document
- **THEN** it holds the `testResult` and no `itemResult`

#### Scenario: Recorded answer
- **WHEN** a candidate answered an item with a recording
- **THEN** its `itemResult` names the file by the path at which the platform's API returns it, and does not hold the file

### Requirement: Candidate of a QTI document
The document SHALL name the candidate by the identifier of the candidate record as `sourcedId` and the attempt as `sessionIdentifier`, and SHALL hold no name, reference number, photo, access need, comment, or right answer.

#### Scenario: What a receiver learns
- **WHEN** the candidate "Ani Wulandari" with the reference number `2027-0118` and additional time writes a comment on an item, and the attempt's document is read
- **THEN** it holds the identifiers of the record and of the attempt, and neither the name, the number, the additional time, the comment, nor any `correctResponse`

#### Scenario: Receiver that has to know who it is
- **WHEN** an administrator downloads the results of an examination both as a table and as QTI documents
- **THEN** the column `attempt_id` of the table holds the identifier each document has as its `sessionIdentifier`

### Requirement: Scores a document waits for
An outcome of the test or of an item that rests on a score still awaited (`specs/platform/results` "Scores still awaited") SHALL hold no value. An `itemResult` that waits for a score SHALL have the `sessionStatus` `pendingExternalScoring`, and every other `final`. Each result SHALL have as `datestamp` the time of the revision it holds, so that a later document of the same attempt is known as the later.

#### Scenario: Essay not marked yet
- **WHEN** the document of an attempt is read before and after its essay is marked 7 of 10
- **THEN** the essay is `pendingExternalScoring` in the first, where neither its `SCORE` nor the test's holds a value, and `final` with 7 in the second, whose `datestamp` is later

### Requirement: Cancelled result as a QTI document
The assessment platform SHALL refuse the document of a cancelled result with 409 and the code `result_cancelled`, since the format has no word for one.

#### Scenario: Cancelled result asked for
- **WHEN** a platform credential reads as a QTI document a result its candidate cancelled
- **THEN** the assessment platform refuses with 409 and `result_cancelled`

### Requirement: Results of an examination as QTI documents
The export of the results of an examination SHALL be available as a ZIP archive of one document for each attempt that has a result, named by the attempt's identifier, cancelled results and those of withdrawn entries left out, which the format has no word for. It SHALL be sent and recorded in the audit trail as the export of the table is (`specs/platform/results` "Export sent as it is written").

#### Scenario: Thirty attempts, one cancelled
- **WHEN** an administrator exports as QTI documents the results of an examination of 30 completed attempts, one of them cancelled
- **THEN** the archive holds 29 documents, each valid against the XSD, and the audit trail holds one `examination.export_results` record

#### Scenario: Withdrawn entry left out of the archive
- **WHEN** one of 2 entries with a final result is withdrawn after the close, and an administrator exports the results as QTI documents, and reads the document of the withdrawn one's attempt by itself
- **THEN** the archive holds the document of the other alone, and the single document is returned

#### Scenario: Kernel gone during the export
- **WHEN** the kernel fails to answer the second request for results of such an export
- **THEN** the answer ends before the directory of the archive, which a receiver reads as damaged
