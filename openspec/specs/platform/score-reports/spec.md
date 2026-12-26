# platform/score-reports Specification

## Purpose

Defines the score report of a released result: a numbered document that its candidate downloads, signed under a key of the organisation, with a QR code that opens a public page showing what the report shows, so that whoever holds it can verify it.

## Requirements

### Requirement: Reports of an examination
An examination SHALL state as `score_reports` whether its released results are issued as reports, `false` unless the request states otherwise. It MAY be `true` only where its candidates read anything but `nothing`, and is set to `true` only with `results:release` (`specs/platform/access` "Write scopes of results and records"), since a report discloses a result to whoever its candidate shows it to.

#### Scenario: Reports where candidates read nothing
- **WHEN** an administrator creates an examination whose candidates read `nothing`, with `score_reports` true
- **THEN** the assessment platform refuses with 422, naming `score_reports`

#### Scenario: What candidates read changed to nothing
- **WHEN** an administrator sets `candidates_read` to `nothing` on a draft examination whose `score_reports` is true
- **THEN** the assessment platform refuses with 422, naming `candidates_read`, and the examination is as before

#### Scenario: Reports set by an invigilator
- **WHEN** a staff member holding only the invigilator role creates an examination with `score_reports` true
- **THEN** the assessment platform refuses with 403 and names `results:release`, and creates no examination

### Requirement: Reports turned off
Once `score_reports` is set to `false`, the assessment platform SHALL issue no further report of the examination, and SHALL keep each one issued until "Report withdrawn when its values change" withdraws it.

#### Scenario: Reports turned off
- **WHEN** an administrator sets `score_reports` to `false` in an examination whose only report is issued, and corrects the name of its candidate a day later
- **THEN** the report stays issued for the day, is withdrawn within 60 seconds of the correction, and none is issued in its place

### Requirement: Issuing a report
In an examination whose `score_reports` is true, the assessment platform SHALL issue one report for each completed attempt of a released entry that is not withdrawn, whose result is `final` and neither cancelled nor open to a choice to cancel it (`specs/platform/results-release` "Cancelling a result"), within 60 seconds of the latest of the release, the result becoming `final`, the end of that choice, and the entry's reinstatement, except for an attempt of "No report of a terminated attempt".

#### Scenario: Result released before its mark
- **WHEN** an entry is released at completion while its essay awaits a mark, and the essay is marked 2 hours later
- **THEN** no report exists for the 2 hours, and one is issued within 60 seconds of the mark

#### Scenario: Second attempt before its choice
- **WHEN** a candidate of an examination whose candidates may cancel a result, released with the result they kept of a first attempt, ends a second one whose result is `final`, and keeps it 10 minutes later
- **THEN** the report of the first attempt is the only one for the 10 minutes, and one of the second is issued within 60 seconds of the choice

#### Scenario: Second attempt not chosen by the close
- **WHEN** that candidate chooses nothing, and the examination closes at 12:00, which keeps the result
- **THEN** no report of the second attempt exists before 12:00, and one is issued by 12:01

### Requirement: What a report holds
A report SHALL hold its number, the organisation's name, the examination's title, the candidate's name and reference, the entry number, the date the attempt was completed, the outcomes a candidate reads of the result (`specs/platform/results-release` "Scores without a value") with their values, and with the labels and maxima of the version of the test that scored it, and the time it was issued, and nothing else of the result.

#### Scenario: Report of SKD CPNS
- **WHEN** the entry numbered 4817 of Budi Santoso, reference `2027-0042`, is released with `SCORE` 412 of 550, `TWK` 95 of 150, `TIU` 115 of 175, and `TKP` 202 of 225, all final
- **THEN** within 60 seconds a report is issued holding those four values with their labels and maxima, 4817, the name, the reference, and the completion date, and no response, no rank, and no other outcome of the test

#### Scenario: Report of the subjects a candidate chose
- **WHEN** a test declares 23 scores for candidates, and a report is issued of a candidate who took 5 of its subjects
- **THEN** the report holds those five scores, and no line for the other 18

### Requirement: No report of a terminated attempt
The assessment platform SHALL issue no report for an attempt that a request of `specs/platform/invigilation` "Terminating an attempt" completed, whatever its release.

#### Scenario: Candidate removed from the room
- **WHEN** an invigilator terminates the attempt of a candidate found with a second telephone, and the administrator releases the examination's results
- **THEN** the candidate reads the result as the examination allows, and no report of that attempt exists, for download or lookup

#### Scenario: Candidate taken ill
- **WHEN** an invigilator moves a candidate taken ill during their attempt to the make-up examination, the candidate completes its attempt there, and both examinations' results are released
- **THEN** a report of the make-up attempt is issued, and none of the first

#### Scenario: Attempt completed by a move that was undone
- **WHEN** an invigilator deletes the entry that a move of a candidate taken ill added to a draft, reinstates the first entry, and the administrator releases the results of the closed examination
- **THEN** a report of the attempt the move completed is issued

#### Scenario: Attempt ended by a close on request
- **WHEN** an administrator closes an examination on request while an attempt is in progress, and its entry is released with a final result
- **THEN** a report of that attempt is issued

### Requirement: Report numbers
A report number SHALL be 16 symbols of the alphabet of access codes (`specs/platform/entries` "Access codes"), drawn at random, unique among the reports of the installation, and printed in four groups of four. It SHALL be read without regard to case, spaces, or hyphens, as an access code is.

#### Scenario: Number typed in lower case
- **WHEN** a report's number is `7K3M9QX2T4HW8RNC` and a person types `7k3m-9qx2-t4hw-8rnc` into the lookup page
- **THEN** the lookup returns that report

### Requirement: Signed statement of a report
Each report SHALL carry a JSON Web Signature in its compact serialisation (RFC 7515, section 7.1), with the algorithm `Ed25519` (RFC 9864, section 2.2), under the organisation's current report key, whose `kid` header names that key and whose payload holds the report's number, the examination's identifier and title, the candidate's name, the entry number, the completion date, the time of issue, and the identifier, label, value, and maximum of each outcome the report shows.

#### Scenario: Value changed in the statement
- **WHEN** a person changes, each in its own copy of a report's signature, `SCORE` from 412 to 482, its maximum from 550 to 450, and the examination's title from "Tryout SKD 3" to "SKD CPNS 2027"
- **THEN** none of the three verifies under any key the organisation has published

### Requirement: QR code of a report
A report's QR code SHALL hold, at the error correction level M, the address of its lookup page, with the number in the path and the signature of "Signed statement of a report" in the fragment, so that a reader with the organisation's published keys verifies the report without a connection to the assessment platform.

#### Scenario: Report verified offline
- **WHEN** a reader decodes the QR code of a report and verifies the signature in its fragment against the key its `kid` names in the organisation's published keys
- **THEN** the signature is valid, and its payload holds the number, the examination's title, the name, the entry number, the date, and the labels, values, and maxima the printed report shows

### Requirement: Report whose statement a QR code cannot hold
Where the address of "QR code of a report" is longer than 2,331 bytes, the most a QR code holds in byte mode at level M (DENSO WAVE, "Information capacity and versions of QR Code", version 40, read on 2026-12-19), the QR code SHALL hold the address without the fragment, and the report SHALL say that it is verified on its lookup page.

#### Scenario: Statement too long for a QR code
- **WHEN** a report is issued whose lookup address, with the statement in its fragment, is 2,400 bytes long
- **THEN** its QR code holds the address of its lookup page without the fragment, and the report says that it is verified on that page

### Requirement: Published report keys
The assessment platform SHALL publish, at an address that needs no token and no sign-in, each organisation's report keys as a JSON Web Key Set (RFC 7517, section 5): its current key and every earlier key, not revoked, that signed a report not yet withdrawn or erased, each with its `kid` and its public part only.

#### Scenario: Key set after a rotation
- **WHEN** an organisation's report key is rotated after 300 reports were issued under the first key
- **THEN** the key set holds both keys, and the 300 reports still verify

#### Scenario: Private part
- **WHEN** a person reads the key set of an organisation
- **THEN** no key in it holds the member `d`

### Requirement: First report key
The assessment platform SHALL create an organisation's first report key as it issues the organisation's first report.

#### Scenario: Key of the first report
- **WHEN** an organisation that has issued no report issues its first
- **THEN** the organisation's key set holds one key, whose `kid` the report's signature names

### Requirement: Report key rotation
The assessment platform SHALL rotate an organisation's report key when an operator runs the command of `provatia-platform` that stores a new report key for it, as the LTI tool's key is (`specs/lti/messages` "Signing key rotation"): it SHALL publish the new key once the command completes, and sign with it on every instance from 1 minute after, withdrawing no key that signed a report still issued.

#### Scenario: Report issued after a rotation
- **WHEN** an operator rotates an organisation's report key, and a report is issued 2 minutes later
- **THEN** the report's signature names the new key in its `kid`, which the organisation's key set holds

### Requirement: Report key revoked
An operator SHALL revoke an organisation's earlier report key by the command of `provatia-platform` that revokes it, which SHALL refuse the current key. Before the command completes, the assessment platform SHALL sign each issued report that the key signed again under the current key, keeping its number, and SHALL then remove the key from the organisation's key set; the lookup page of each such report SHALL say that a QR code printed before the revocation no longer verifies without a connection.

#### Scenario: Key revoked after a leak
- **WHEN** an operator rotates an organisation's report key after its private part leaked, and revokes the earlier key, which signed 300 issued reports
- **THEN** the key set no longer holds the earlier key, the 300 reports keep their numbers and verify under the current key, and a statement forged under the earlier key verifies under no published key

### Requirement: Report withdrawn when its values change
When a value, a label, or a range that an issued report holds changes, by a mark, a correction of `specs/platform/marking` "Correcting a score", a rescoring, a change of its candidate record's name or reference, or a change of the examination's title, the assessment platform SHALL withdraw that report and issue another with a new number within 60 seconds. A withdrawn report SHALL keep its number and the times of its issue and of its withdrawal, and nothing else.

#### Scenario: Score corrected after the report
- **WHEN** an administrator corrects a score of a released result whose report shows `SCORE` 32, so that it becomes 33
- **THEN** within 60 seconds the report shows as withdrawn on its lookup page, and a new report with another number shows 33

#### Scenario: Name corrected after the report
- **WHEN** an administrator corrects the name "Budi Santosa" of a candidate record to "Budi Santoso", whose report is issued
- **THEN** within 60 seconds the report shows as withdrawn, and a new report with another number holds "Budi Santoso"

#### Scenario: Name corrected while its report is made
- **WHEN** the assessment platform is asking the kernel for the result of the first report of a candidate record named "Budi Santosa" as the name is corrected to "Budi Santoso"
- **THEN** within 60 seconds a report holding "Budi Santoso" is issued, and none holding "Budi Santosa" stays issued

#### Scenario: Label corrected
- **WHEN** an examination is rescored with a version of its test that labels the outcome `SCALED` "Skor TOEFL ITP" in place of "Skor", and changes no score
- **THEN** within 60 seconds each issued report that shows `SCALED` is withdrawn, and the one issued in its place has the new label

#### Scenario: Rescoring that changes no value of the report
- **WHEN** a rescoring changes an item's outcome `RAW` that the examination does not give its candidates, and no value a report shows
- **THEN** every report keeps its number

### Requirement: Report of a renamed organisation
A report SHALL name the organisation as it was named when the report was issued. Renaming the organisation SHALL withdraw no report, and a report issued after it SHALL hold the new name.

#### Scenario: Organisation renamed after the report
- **WHEN** the operator renames the organisation "Northfield" to "Northfield Board" after a report is issued, and a reference it holds is corrected later
- **THEN** the report shows "Northfield" until the correction withdraws it, and the report issued in its place shows "Northfield Board"

### Requirement: Looking up a report
The assessment platform SHALL return, to a request that names a report's number and carries no token and no sign-in, the values the report holds except the candidate's reference, and that it is issued, or, for a withdrawn report, that it is withdrawn and since when, and nothing more. It SHALL answer a number that names no report, or one of a report erased, with the same 404, and the lookup page SHALL then say that no report has that number.

#### Scenario: Report looked up by its number
- **WHEN** an employer opens the address in the QR code of a report that is still issued
- **THEN** the page shows the organisation's name, the examination's title, the candidate's name, the entry number, the completion date, the outcomes with their labels and maxima, the time of issue, and that the report is issued

#### Scenario: What the lookup never holds
- **WHEN** a person reads the answer the lookup page of a report is drawn from
- **THEN** it holds no reference, access code, candidate identifier, attempt identifier, photo, response, rank, or outcome the report does not show

#### Scenario: Lookup page without a number
- **WHEN** a person opens `/reports/`, types a report's number with the keyboard alone, and confirms it
- **THEN** the page shows the report of that number, as the address in its QR code does

#### Scenario: Number of no report
- **WHEN** a person types a number that no report has
- **THEN** the assessment platform answers 404, and the page says that no report has that number

#### Scenario: Withdrawn report
- **WHEN** a person looks up a report withdrawn at 2027-02-03T10:00:00Z
- **THEN** the page says that the report was withdrawn at that time and shows no outcome and no name

### Requirement: Reports erased with their results
The assessment platform SHALL erase the reports of an attempt when its candidate record is erased (`specs/platform/candidates` "Erasure of a candidate record") or its examination deleted, after which a lookup of their numbers SHALL be answered as for a number of no report.

#### Scenario: Candidate record erased
- **WHEN** an administrator erases a candidate record that has an issued report, and a person looks up its number
- **THEN** the assessment platform answers 404

### Requirement: Report downloaded by its candidate
An entry token of a released entry SHALL download each report issued for the entry, as a PDF document of one A4 page holding the report's values, its number, and its QR code. Its candidate SHALL find the download on the page of `specs/platform/candidate-interface` "Released result", beside the result of each attempt that has a report, and beside one that has none the reason: that a report is issued once the result is final, or that the attempt was terminated.

#### Scenario: Report downloaded
- **WHEN** a candidate of an examination whose results are issued as reports enters the access code after the release and downloads the report
- **THEN** the PDF document holds the values of the page's result, the report's number, and a QR code whose address opens the lookup page of that number

#### Scenario: Result before its report
- **WHEN** a candidate reads a released result that awaits a mark
- **THEN** the page offers no report, and says that one is issued once the result is final

#### Scenario: Terminated attempt
- **WHEN** a candidate whose attempt an invigilator terminated reads its released result
- **THEN** the page offers no report, and says that no report is issued for an attempt that was terminated

#### Scenario: Report of another entry
- **WHEN** an entry token asks for a report issued for another entry
- **THEN** the assessment platform answers 404, as for a number of no report

### Requirement: Reports of a withdrawn entry
When an entry that has an issued report is withdrawn, the assessment platform SHALL withdraw each of its reports within 60 seconds.

#### Scenario: Entry moved after its report
- **WHEN** an entry whose report is issued is moved to the make-up examination
- **THEN** within 60 seconds its report shows as withdrawn on its lookup page

### Requirement: Reports listed for staff
To a request with `results:read`, the results of an examination SHALL give, for each entry, the number, the state, and the times of issue and withdrawal of each of its reports.

#### Scenario: Report replaced after a correction
- **WHEN** an administrator lists the results of an examination in which one entry's report was withdrawn after a correction and issued again
- **THEN** that entry is listed with both numbers, the first withdrawn and the second issued, each with its times

### Requirement: Accessibility of the report document
The PDF document of a report SHALL be tagged, with its text as text, its reading order and its language stated, the strings of the locale the candidate's pages use, and the completion date and the time of issue in the time zone of the browser that downloads it, named beside them.

#### Scenario: Report read by a screen reader
- **WHEN** a candidate whose browser prefers Indonesian and whose time zone is `Asia/Jakarta` downloads the report of an attempt completed at 2027-03-14T17:30:00Z, and reads it with a screen reader
- **THEN** the screen reader reads the report's strings in Indonesian, in the order printed, with the completion date 15 March 2027 and the time zone `Asia/Jakarta`

#### Scenario: Report downloaded on a device set to an offset
- **WHEN** that candidate downloads it in a browser that names its time zone `+07:00`
- **THEN** the document prints the completion date 15 March 2027 and the time zone `+07:00`

#### Scenario: Report of an examination titled in Arabic
- **WHEN** the report of an examination titled "اختبار TOEFL" is downloaded
- **THEN** the document prints the title in the order it is read from the right, "TOEFL" at the left of "اختبار"

### Requirement: Accessibility of the lookup page
The lookup page SHALL conform to WCAG 2.2 level AA, SHALL be operable with a keyboard alone, and SHALL need no horizontal scrolling in a viewport 320 CSS pixels wide.

#### Scenario: Lookup read by a screen reader
- **WHEN** a person using a screen reader and a keyboard alone types a report's number into the lookup page and moves through the result
- **THEN** the screen reader announces whether the report is issued, then each outcome with its label, value, and maximum

### Requirement: Language of the lookup page
The lookup page SHALL take its strings from the locale chosen in its tab (`specs/platform/candidate-interface` "Language chosen by the candidate"), otherwise from the first the browser prefers, otherwise from English, and SHALL stand the text that staff write and the candidate's name in elements whose language is stated as unknown, by an empty `lang` attribute.

#### Scenario: Lookup in Indonesian
- **WHEN** a person whose browser prefers Indonesian looks up a report of the examination titled "Tryout SKD 3"
- **THEN** every string of the page is Indonesian, and the title has an empty `lang` attribute
