# platform/score-reports Specification

## Purpose

Defines the score report of a released result: a numbered document that its candidate and staff download, signed under a key of the organisation, with a QR code that opens a public page showing what the report shows, so that whoever holds it can verify it.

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
In an examination whose `score_reports` is true, the assessment platform SHALL issue one report for each completed attempt of a released entry not withdrawn, whose result is `final` and neither cancelled nor open to a choice to cancel it (`specs/platform/results-release` "Cancelling a result"), within 60 seconds of the latest of its release, its becoming `final`, the end of that choice, and the entry's reinstatement, but for "No report of a terminated attempt" and "No report without a score".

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
A report SHALL hold its number, the organisation's name, the examination's title, the candidate's name and reference, the entry number, the date the attempt was completed, the outcomes a candidate reads of the result (`specs/platform/results-release` "Scores without a value") with their values, and with the labels, ranges, and least scores that pass of the version of the test that scored it, and the time it was issued, and nothing else of the result.

#### Scenario: Report of SKD CPNS
- **WHEN** the entry numbered 4817 of Budi Santoso, reference `2027-0042`, is released with `SCORE` 412 of 550, `TWK` 95 of 150, `TIU` 115 of 175, and `TKP` 202 of 225, all final
- **THEN** within 60 seconds a report is issued holding those four values with their labels and maxima, 4817, the name, the reference, and the completion date, and no response, no rank, and no other outcome of the test

#### Scenario: Report of the subjects a candidate chose
- **WHEN** a test declares 23 scores for candidates, and a report is issued of a candidate who took 5 of its subjects
- **THEN** the report holds those five scores, and no line for the other 18

### Requirement: No report without a score
The assessment platform SHALL issue no report of a result that has a value for none of the outcomes its candidate reads, and SHALL say to the candidate that none is issued for want of a score.

#### Scenario: Report of a result without a score
- **WHEN** staff go without the ability of a CAT engine from which a released result computes every outcome that its candidate reads
- **THEN** no report is issued, the candidate reads that none is issued without a score, and the document of the examination's reports lists the entry with "Has no score"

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
A report number SHALL be 16 symbols of the alphabet of access codes (`specs/platform/entries` "Access codes"), drawn at random, unique among the reports of the installation, and printed in four groups of four. It SHALL be read as an access code is.

#### Scenario: Number typed in lower case
- **WHEN** a report's number is `7K3M9QX2T4HW8RNC` and a person types `7k3m-9qx2-t4hw-8rnc` into the lookup page
- **THEN** the lookup returns that report

### Requirement: Signed statement of a report
Each report SHALL carry a JSON Web Signature in its compact serialisation (RFC 7515, section 7.1), with the algorithm `Ed25519` (RFC 9864, section 2.2), under the organisation's current report key, which its `kid` names. Its payload SHALL hold the identifiers of the organisation and the examination, the number, the title, the name, the entry number, the times of completion and issue, and each outcome the report shows, with its identifier, label, value, range, and least score that passes.

#### Scenario: Value changed in the statement
- **WHEN** a person changes, each in its own copy of a report's signature, `SCORE` from 412 to 482, its maximum from 550 to 450, and the examination's title from "Tryout SKD 3" to "SKD CPNS 2027"
- **THEN** none of the three verifies under any key the organisation has published

### Requirement: QR code of a report
A report's QR code SHALL hold, at the error correction level M, the address of its lookup page, with the number in the path and the signature of "Signed statement of a report" in the fragment, so that a reader with the organisation's published keys verifies the report without a connection to the assessment platform.

#### Scenario: Report verified offline
- **WHEN** a reader decodes the QR code of a report and verifies the signature in its fragment against the key its `kid` names in the organisation's published keys
- **THEN** the signature is valid, and its payload holds the number, the examination's title, the name, the entry number, the date, and the labels, values, ranges, and least scores that pass the printed report shows

### Requirement: Report whose statement a QR code cannot hold
Where the address of "QR code of a report" is longer than 2,331 bytes, the most a QR code holds in byte mode at level M (DENSO WAVE, "Information capacity and versions of QR Code", version 40, read on 2026-12-19), the QR code SHALL hold the address without the fragment, and the report SHALL say that it is verified on its lookup page.

#### Scenario: Statement too long for a QR code
- **WHEN** a report is issued whose lookup address, with the statement in its fragment, is 2,400 bytes long
- **THEN** its QR code holds the address of its lookup page without the fragment, and the report says that it is verified on that page

### Requirement: Published report keys
The assessment platform SHALL publish, at an address that needs no token and no sign-in, each organisation's report keys as a JSON Web Key Set (RFC 7517, section 5) with the organisation's name: its current key and every earlier key that is not revoked, whether or not a report it signed is still held, each with its `kid` and its public part only.

#### Scenario: Key set after a rotation
- **WHEN** an organisation's report key is rotated after 300 reports were issued under the first key
- **THEN** the key set holds both keys, and the 300 reports still verify

#### Scenario: Key whose reports are erased
- **WHEN** every report that an organisation's first key signed is erased with its examination, and the key has been rotated since
- **THEN** the key set still holds the first key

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
When a value, label, range, or least score that passes, as an issued report holds it, changes, by a mark, a correction of `specs/platform/marking` "Correcting a score", a rescoring, a change of its candidate record's name or reference, or a change of the examination's title, the assessment platform SHALL withdraw that report and issue another with a new number within 60 seconds. A withdrawn report SHALL keep its number and the times of its issue and of its withdrawal, and nothing else.

#### Scenario: Score corrected after the report
- **WHEN** an administrator corrects a score of a released result whose report shows `SCORE` 32, so that it becomes 33
- **THEN** within 60 seconds the report shows as withdrawn on its lookup page, which says that a newer one has taken its place, and a new report with another number shows 33, and the first's number with the day it was withdrawn

#### Scenario: Name corrected after the report
- **WHEN** an administrator corrects the name "Budi Santosa" of a candidate record to "Budi Santoso", whose report is issued
- **THEN** within 60 seconds the report shows as withdrawn, and a new report with another number holds "Budi Santoso"

#### Scenario: Name corrected while its report is made
- **WHEN** the assessment platform is asking the kernel for the result of the first report of a candidate record named "Budi Santosa" as the name is corrected to "Budi Santoso"
- **THEN** within 60 seconds a report holding "Budi Santoso" is issued, and none holding "Budi Santosa" stays issued

#### Scenario: Label corrected
- **WHEN** an examination is rescored with a version of its test that labels the outcome `SCALED` "Skor TOEFL ITP" in place of "Skor", and changes no score
- **THEN** each issued report that shows `SCALED` stays issued until the rescoring has ended, and within 60 seconds after that it is withdrawn, and the one issued in its place has the new label

#### Scenario: Rescoring that changes no value of the report
- **WHEN** a rescoring changes an item's outcome `RAW` that the examination does not give its candidates, and no value a report shows
- **THEN** every report keeps its number

### Requirement: Report that replaces another
A report issued of an attempt after another was withdrawn SHALL name the number of the last withdrawn and the day it was, on its document, on its lookup page, and beside its download on the candidate's page. The lookup page of a withdrawn report SHALL say whether a newer one of the same result is issued, without its number.

#### Scenario: First report withdrawn without another
- **WHEN** an entry whose report is issued is withdrawn, and an employer looks its number up
- **THEN** the page says that the report was withdrawn, and of no newer one

#### Scenario: Mark given again alike
- **WHEN** a rescoring lets go the mark of a released result whose report is issued, another has the mark count again with the same score, and the candidate reads the result
- **THEN** beside the download of its new report stand the number of the first and when it was withdrawn

#### Scenario: Reinstated after its report
- **WHEN** an invigilator withdraws an entry whose report is issued, reinstates it after the report is withdrawn, and the candidate enters the code again
- **THEN** beside the download of its new report stand the number of the first and when it was withdrawn

### Requirement: Report of a result that is final no more
Where the result of an issued report is `final` no more, since a mark of it was let go or its cohort scores count no more (`specs/platform/cohort-scoring` "Cohort scores that count no more"), the assessment platform SHALL withdraw the report within 60 seconds, and SHALL issue another once the result is `final`. While the examination is rescored or its cohort scores are computed, it SHALL leave each report as it is, so that one whose values these leave keeps its number.

#### Scenario: Cohort scores computed again to the same values
- **WHEN** an administrator has the cohort scores of an examination computed again whose released results are issued as reports, and no score changes
- **THEN** every report keeps its number

### Requirement: Report of a renamed organisation
A report SHALL name the organisation as it was named when the report was issued. Renaming the organisation SHALL withdraw no report, and a report issued after it SHALL hold the new name.

#### Scenario: Organisation renamed after the report
- **WHEN** the operator renames the organisation "Northfield" to "Northfield Board" after a report is issued, and a reference it holds is corrected later
- **THEN** the report shows "Northfield" until the correction withdraws it, and the report issued in its place shows "Northfield Board"

### Requirement: Report of a cohort that has changed
A report SHALL say how many candidates a standardised score compares (`specs/platform/cohort-scoring` "How many candidates a standardised score compares") as they were when the report was issued. Another number of them alone SHALL withdraw no report.

#### Scenario: Smaller cohort at the same score
- **WHEN** two of the four candidates of an examination are withdrawn after its reports are issued, its cohort scores are computed again, and the score of a third stays at 600
- **THEN** that candidate's report keeps its number and says that the score compares 4 candidates, and their result says 2

### Requirement: Looking up a report
The assessment platform SHALL return, to a request that names a report's number and carries no token and no sign-in, the values the report holds except the candidate's reference, and that it is issued, or, for a withdrawn report, that it is withdrawn, since when, and whether a newer one is issued, and nothing more. It SHALL answer a number that names no report, or one of a report erased, with the same 404.

#### Scenario: Report looked up by its number
- **WHEN** an employer opens the address in the QR code of a report that is still issued
- **THEN** the page shows the organisation's name, the examination's title, the candidate's name, the entry number, the completion date, the outcomes with their labels, maxima, and least scores that pass, the time of issue, and that the report is issued

#### Scenario: What the lookup never holds
- **WHEN** a person reads the answer the lookup page of a report is drawn from
- **THEN** it holds no reference, access code, candidate identifier, attempt identifier, photo, response, rank, or outcome the report does not show

#### Scenario: Lookup page without a number
- **WHEN** a person opens `/reports/`, or the page by the address of its file, finds the field empty, types a report's number with the keyboard alone, and confirms it
- **THEN** the page shows the report of that number, as the address in its QR code does

#### Scenario: Number of no report
- **WHEN** a person types a number that no report has
- **THEN** the assessment platform answers 404, and the page says that no report has that number

#### Scenario: Withdrawn report
- **WHEN** a person looks up a report withdrawn at 2027-02-03T10:00:00Z
- **THEN** the page says that the report was withdrawn at that time and shows no outcome and no name

### Requirement: Number that names no report
Of a number that names no report the lookup page SHALL say that none has it and to check it, that where it is right the report may be genuine and no longer kept, and to ask the organisation that issued it.

#### Scenario: Report of a deleted examination
- **WHEN** an employer opens the page of a report whose examination has been deleted since
- **THEN** the page says that no report has the number, that the report may be genuine and no longer kept, and to ask the organisation, and nowhere that it is false

### Requirement: Statement of a report that is not kept
Where a number names no report and the address holds the statement of that number, the lookup page SHALL verify it in the browser against the keys of the organisation that it names. Of one that verifies, it SHALL show the values, and the organisation's present name, and SHALL say that the organisation signed it and no longer keeps the examination or the candidate's record, that nobody can see there whether the report was withdrawn or replaced before that, and to ask the organisation.

#### Scenario: Genuine report of a deleted examination
- **WHEN** an employer scans the QR code of a report whose examination has been deleted since
- **THEN** the page shows the organisation, the title, the name, the entry number, the dates, and the scores that the statement holds, and says that the organisation signed them, and what cannot be seen any more

### Requirement: Statement that does not verify
Of a statement that the published key it names does not verify, the lookup page SHALL say that the organisation did not sign it. Of one under a key that the organisation does not publish, as after its revocation, it SHALL say that the QR code shows neither that the report is genuine nor that it is false, and to ask the organisation. It SHALL show no value of either.

#### Scenario: Changed statement of a deleted examination
- **WHEN** a person changes the score in the statement of a report whose examination has been deleted, and an employer opens the address
- **THEN** the page says that the organisation did not sign what the QR code states, and shows no score

#### Scenario: Report under a key revoked since
- **WHEN** an examination is deleted, the key that signed its reports is revoked later, and an employer scans the QR code of one
- **THEN** the page says that the code shows neither that the report is genuine nor that it is false

### Requirement: Statement that says nothing
A statement of another number than the one looked up, one that is cut off, one whose organisation is removed, and one in a browser without Ed25519 SHALL change nothing of what the lookup page says of a number that names no report.

#### Scenario: Code of another report
- **WHEN** a person takes the address in the QR code of a withdrawn report, and changes a letter of the number in its path so that it names no report
- **THEN** the page says that no report has that number, and shows nothing of the statement

#### Scenario: Organisation that is gone
- **WHEN** an employer scans the QR code of a report whose organisation the operator has removed
- **THEN** the page says that no report has the number, that the report may be genuine and no longer kept, and to ask the organisation

### Requirement: Statement kept in the browser
The lookup page SHALL send nothing of the statement but the identifier of the organisation, by which it reads the keys, and that only where the number names no report.

#### Scenario: Requests of the lookup page
- **WHEN** an employer scans the QR code of a report whose examination has been deleted since
- **THEN** the page asks for the report by its number and for the keys of the organisation, and no request holds a name, a score, or the signature

### Requirement: How long a report is shown on its page
The PDF document of a report SHALL say that its lookup page shows it as long as the organisation keeps the examination and the candidate's record, and to ask the organisation how long that is. It SHALL name no day, since staff may change the retention, or delete the examination, on any.

#### Scenario: Report of an organisation with a retention
- **WHEN** a candidate downloads the report of an examination in an organisation that deletes closed examinations after 365 days
- **THEN** the document says on what its page depends and whom to ask, and names no day of a deletion

### Requirement: Reports erased with their results
The assessment platform SHALL erase the reports of an attempt when its candidate record is erased (`specs/platform/candidates` "Erasure of a candidate record") or its examination deleted, after which a lookup of their numbers SHALL be answered as for a number of no report.

#### Scenario: Candidate record erased
- **WHEN** an administrator erases a candidate record that has an issued report, and a person looks up its number
- **THEN** the assessment platform answers 404

### Requirement: Report downloaded by its candidate
An entry token of a released entry SHALL download each report issued for the entry, as a PDF document of one A4 page holding the report's values, its number, and its QR code. Its candidate SHALL find the download on the page of `specs/platform/candidate-interface` "Released result", beside each final result that has a report, and beside any other the reason for none: that a report is issued once the result is final, or that the attempt was terminated.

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

### Requirement: Download said beside the result
The page of a released result SHALL say beside it that the report it downloads is awaited, and, where it is not downloaded, that it is not; of a report withdrawn since the page was opened, it SHALL say so, and that the access code shows the result as it is now. In Safe Exam Browser, which leaves a download on the computer of the room or refuses it, the page SHALL offer none, and SHALL say that the access code downloads the report in the candidate's own browser.

#### Scenario: Report not downloaded
- **WHEN** the assessment platform answers a candidate's download with 503, and answers the next
- **THEN** the page says beside the result that the report could not be downloaded, keeps the result, and downloads the report at a second press

#### Scenario: Report withdrawn while the page is open
- **WHEN** a candidate opens the page of a result, a correction withdraws its report and issues another, and the candidate then downloads the first
- **THEN** the page says beside the result that the report was withdrawn, and to enter the same code again

#### Scenario: Report in Safe Exam Browser
- **WHEN** a candidate reads a released result that has a report in Safe Exam Browser
- **THEN** the page offers no download, and says that the same code downloads the report in the candidate's own browser

### Requirement: Report downloaded by staff
A request with `results:read` SHALL download each issued report of the organisation by its number, as the PDF document that its candidate downloads, in the language and the time zone the request names.

#### Scenario: Report printed for its candidate
- **WHEN** a staff member with `results:read` downloads the report 7K3M9QX2T4HW8RNC, and its candidate does, both in Indonesian and in the time zone `Asia/Jakarta`
- **THEN** both receive the same PDF document

#### Scenario: Report no longer issued
- **WHEN** a staff member with `results:read` asks for the document of a report that is withdrawn, of one that another organisation issued, and of a number of no report
- **THEN** each is refused with the same 404

### Requirement: Reports of an examination in one document
A request with `results:read` SHALL download the issued reports of a published or closed examination, or of one of its rooms, as one PDF document to print: a page for each report, as "Report downloaded by staff" gives it, in the order of the entry numbers. The assessment platform SHALL record the download in the audit trail. One document SHALL hold at most 10,000 reports; the assessment platform SHALL refuse more with 422 and `too_many_reports`.

#### Scenario: Reports of a room printed
- **WHEN** a staff member with `results:read` downloads the reports of an examination, in which the entries 5, 10, 11, and 12 have one, and then those of the room "Lab 3", in which the entry 11 sits alone
- **THEN** the first document holds the reports of these entries in this order, each on its page, the second that of the entry 11 alone, and the audit trail records `examination.export_results` twice

#### Scenario: Reports that are not there
- **WHEN** a staff member with `results:read` asks for the reports of a room in which nobody is entered, and of an examination that issues none
- **THEN** the first is refused with 404, and the second with 409 and `reports_off`

#### Scenario: More reports than one document holds
- **WHEN** a staff member with `results:read` downloads the reports of an examination that has 10,000, of the same one once it has 10,001, and then those of its room "Lab 3", which has one
- **THEN** the first download begins, the second is refused with 422 and `too_many_reports`, and the third holds the report of the room

### Requirement: Candidates without a report listed
Before the reports, the document of an examination or of a room SHALL list each of its entries that has none, by its number and its candidate's name and reference, with the reason: withdrawn, no attempt, still writing, ended for misconduct, cancelled by the candidate, not final yet, not released, not issued yet, without a score, or with letters that cannot be printed. It SHALL leave out an entry without an attempt in a room that no assignment of the staff member covers.

#### Scenario: Candidates who have none
- **WHEN** a staff member downloads in Indonesian the reports of an examination in which the entry 1 made no attempt, and the attempt of the entry 7 awaits a mark
- **THEN** the first page lists 1 with "Tidak mengerjakan" and 7 with "Belum final", each with its candidate's name and reference, and neither has a page

#### Scenario: Cohort score that counts no more
- **WHEN** a staff member downloads in Indonesian the reports of an examination in which the entry 9 is released and has no report, while its cohort scores count no more (`specs/platform/cohort-scoring`)
- **THEN** the first page lists 9 with "Belum final"

#### Scenario: Absent candidate of another room
- **WHEN** a staff member with the roles `invigilator` and `results`, assigned to the room "Lab 2" alone, downloads the reports of an examination in whose room "Lab 3" the result of one candidate is not released, and the others, one of them withdrawn, made no attempt
- **THEN** the document lists the one, and leaves out the others

### Requirement: Letters that no font has
The PDF document of a report SHALL hold no letter without its glyph. The download of a report with letters that none of the fonts has SHALL be refused with 409 and `report_not_printable`, naming them, and the pages of the candidate and of staff SHALL say that they are to be written in Latin letters.

#### Scenario: Name in letters that no font has
- **WHEN** the candidate "ᱥᱚᱱᱛᱟᱲ", whose report is issued, or a staff member downloads it, and a staff member downloads the reports of the examination
- **THEN** each download of the report is refused with 409 and `report_not_printable`, and the document of the examination lists the entry with "Has letters that cannot be printed", a dash in the place of the name

### Requirement: Reports sent as they are drawn
The assessment platform SHALL read the entries of the document 100 at a time, right before it draws their pages, and SHALL send each page once it is drawn, in a turn of its own, so that the download of another report waits for one page at most of each such document. A failure after the first page SHALL end the answer before its last chunk, which a client reads as incomplete.

#### Scenario: Reports of a large examination
- **WHEN** a staff member downloads the reports of an examination of 10 entries, and then those of one of 110
- **THEN** the second takes at most 512 KiB of memory more than the first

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
The PDF document of a report SHALL be tagged, with its text as text, its reading order and its language stated, the strings of the locale of the pages it is downloaded from, and the completion date and the time of issue in the time zone of the browser that downloads it, named beside them.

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
The lookup page SHALL take its strings from the locale chosen in its tab (`specs/platform/candidate-interface` "Language chosen by the candidate"), otherwise from the first the browser prefers, otherwise from English, and SHALL stand the text that staff write and the candidate's name in elements whose language is stated as unknown, by an empty `lang` attribute. It SHALL ask the browser to offer no translation, after which a result might not show.

#### Scenario: Lookup in a browser set to French
- **WHEN** a person whose browser prefers French alone opens the lookup page
- **THEN** the page is English, and the browser offers no translation of it

#### Scenario: Lookup in Indonesian
- **WHEN** a person whose browser prefers Indonesian looks up a report of the examination titled "Tryout SKD 3"
- **THEN** every string of the page is Indonesian, and the title has an empty `lang` attribute
