## ADDED Requirements

### Requirement: Mark changed by its marker
A marker SHALL replace the values and the comment of a mark that they gave and that counts, until the result it belongs to is released. The assessment platform SHALL refuse it with 409 and the code `mark_stands` once that result is released, a score of the response is corrected, or, but for the adjudicator's own mark, a third marker has taken the response for adjudication or settled it, and with `response_not_settled` while its scores wait for the kernel.

#### Scenario: Wrong key
- **WHEN** a marker records 3, the only mark its response awaits, and replaces it with 5 before the release
- **THEN** the result is `final` with 5, in a revision that is a `mark` as the one before it, and the marks of the response read 3, with the time it was replaced, and 5

#### Scenario: First of two marks changed
- **WHEN** the first of two markers replaces 2 with 4 while the response awaits a second mark, and the second records 4, with a tolerance of 0
- **THEN** the response is settled with the score 4

#### Scenario: Two marks that differ once one is changed
- **WHEN** two markers have settled a response with 4 and 4, with a tolerance of 1, one of them replaces theirs with 1, and an administrator releases the results of the closed examination
- **THEN** the response awaits adjudication, the release leaves its entry out with `result_not_final`, and the 3 that a third marker records settles it with 3

#### Scenario: Response taken for adjudication
- **WHEN** a third marker has taken a response marked 2 and 5, and the marker of the 2 replaces it with 5
- **THEN** the change is refused with 409 and the code `mark_stands`, and the third marker decides between 2 and 5

#### Scenario: Result released
- **WHEN** a marker replaces their mark of 3 after the result is released, and an administrator then corrects the score to 4 with a reason
- **THEN** the first is refused with 409 and the code `mark_stands`, and the second is taken

#### Scenario: Change whose answer was lost
- **WHEN** a marker sends the same change of 3 to 5 twice
- **THEN** both are answered with the mark of 5, the kernel's result gains one revision, and one mark is returned as replaced

### Requirement: Marks that their marker may change
The assessment platform SHALL name to a marker, with the marking progress of an examination and with each response they take, the last mark that they gave in it and may still change, with its response, its item, and its values. It SHALL return such a response to that marker by its identifier as it was given to them, with their mark, its comment, and its time, with the mark they gave before it, and with nothing that tells whether another marked it.

#### Scenario: Marks of an evening
- **WHEN** a marker who gave three responses 5, 3, and 4, one after another, and whose colleague marked others between them, takes the next, reads the response of the mark that it names, and goes on so
- **THEN** 4, 3, and 5 are named in this order, the 5 names none before it, and none names the colleague's

#### Scenario: Mark that a colleague's differs from
- **WHEN** the marker of a 2 reads its response, which awaits adjudication between 2 and 5
- **THEN** the response holds the item, the candidate's answer, and their 2, and nothing that names a 5 or an adjudication

#### Scenario: Response that somebody else marked
- **WHEN** a marker reads by its identifier a response that they neither hold nor marked
- **THEN** the assessment platform responds with 404

### Requirement: Agreement kept from both markers
The assessment platform SHALL answer the marker of one of two marks, recorded or changed, alike whether or not the two give a score, and no count SHALL tell that marker, so that nobody finds out by trying other values how a colleague marked.

#### Scenario: Second mark that differs
- **WHEN** the second marker of a response whose first mark is 2 records 2, or 5, with a tolerance of 1, and reads the marking progress
- **THEN** either is answered with the identifiers of the mark and of the response alone, and the response is counted to that marker as marked

### Requirement: Marker told that a mark stands at once
A taken response SHALL say, as `stands_at_once`, whether the result it belongs to is released already, as one released at completion is, so that its marker knows before they record a mark that they cannot change it.

#### Scenario: Results released at completion
- **WHEN** a marker takes a response of an examination whose results are released at completion, and one of an examination whose results staff release
- **THEN** the first says that its mark stands at once, and the second that it does not

### Requirement: Markers of an examination
A staff session of an administrator SHALL choose, in any state of an examination, which staff members with the marker role and which platform credentials with `marks:write` mark it, up to 1,000, and SHALL read whom it chose. While some are chosen, the assessment platform SHALL give the responses of the examination to them and to administrators alone, and SHALL refuse them to any other marker with 403 and the code `not_assigned`; while none is, to every marker.

#### Scenario: Teacher of the subject
- **WHEN** an administrator chooses "Dewi" for the examination "Chemistry", which has 14 responses awaiting a first mark, and the marker "Rudi" lists the examinations to mark, reads the marking progress of "Chemistry", and takes its next response
- **THEN** the examination is not listed to "Rudi", the other two are refused with 403 and the code `not_assigned`, and "Dewi" and the administrator each take a response

#### Scenario: Program chosen
- **WHEN** an administrator chooses for one of two examinations nobody but a platform credential with `marks:write`
- **THEN** no staff member but an administrator is given its responses, and those of the other examination still go to every marker

#### Scenario: Choice taken back
- **WHEN** an administrator who chose "Dewi" chooses nobody
- **THEN** "Rudi" takes the next response

#### Scenario: Chosen by an invigilator
- **WHEN** a staff member holding only the invigilator role reads and chooses the markers of an examination
- **THEN** both are refused with 403 and the code `administrator_required`

#### Scenario: Staff member who does not mark
- **WHEN** an administrator chooses "Dewi" and "Sari", who holds the invigilator role alone
- **THEN** the assessment platform refuses with 422, naming `/markers/1`, and the choice stays as it was

### Requirement: Marker who is not chosen any more
Once an administrator leaves a marker out of the choice, a response reserved to that marker SHALL be free for others, and the marker SHALL give and change no mark of the examination. The marks they gave SHALL count. A chosen marker who is deactivated or loses the role SHALL stay chosen, alone or beside others whom an administrator adds, so that the examination is not opened to every marker unseen.

#### Scenario: Taken off while a response is open
- **WHEN** an administrator leaves "Rudi", who gave 25 marks and holds a response, out of the choice, and "Rudi" records a mark for it and changes one of the 25
- **THEN** both are refused with 403 and the code `not_assigned`, "Dewi" can take the response at once, and the 25 marks count

#### Scenario: Only chosen marker deactivated
- **WHEN** "Dewi", the only marker chosen, is deactivated, and "Rudi" takes the next response
- **THEN** the assessment platform refuses with 403 and the code `not_assigned`, and an administrator takes it

#### Scenario: Another chosen beside a marker who has left
- **WHEN** an administrator reads the choice of "Dewi", deactivated since, and of "Ani", who marks no more, and sends it back with "Budi" added
- **THEN** all three are chosen, and once "Dewi" is left out, naming "Dewi" again is refused with 422

## MODIFIED Requirements

### Requirement: Scores that wait for the kernel
The assessment platform SHALL keep a mark and a correction that a request gave whether or not the kernel then answers, and SHALL supply the scores they give at once and, while the kernel does not take them, again until it does. Until then the response SHALL take no other mark, no change of one, and no correction, a release SHALL leave its entry out, and its examination's cohort scores SHALL NOT be computed; a rank and an export SHALL count its result as the kernel holds it.

#### Scenario: Kernel gone once an adjudication is recorded
- **WHEN** the kernel stops answering as a third marker's mark is recorded, and an administrator releases the results of the closed examination before it answers again, and once more after it has
- **THEN** the mark is recorded, the first release leaves the entry out with `result_not_final`, and the second releases it with the score of that mark

#### Scenario: Kernel gone once a correction is recorded
- **WHEN** the kernel stops answering as an administrator's correction is recorded, and another correction of the response is asked for before it answers again
- **THEN** the first is returned as recorded, the second is refused with 409 and the code `response_not_settled`, and once the kernel answers its result gains one revision, with the score of the first

#### Scenario: Kernel gone once a mark is changed
- **WHEN** the kernel stops answering as a marker changes the mark of 3 that settled a response to 5, and before it answers again the marker changes it to 4 and an administrator releases the results of the closed examination
- **THEN** the first change is returned, the second is refused with 409 and the code `response_not_settled`, the release leaves the entry out with `result_not_final`, and once the kernel answers its result is `final` with 5

### Requirement: Scores that a rescoring lets go
Where a rescoring narrows the range of an outcome, so that the kernel lets go the score of a response (`specs/kernel/results` "External scores outside a replacement's range"), or refuses the one that its marks give, the marks and the corrections of the response SHALL be returned with the reason, as `refused`, and SHALL count as none. The response SHALL await a first mark again, from any marker, one who marked it before included.

#### Scenario: Mark that a rescoring has put outside the range
- **WHEN** the kernel stops answering as a marker's mark of 5 is recorded, the only one its response awaits, and answers again once a rescoring has lowered the maximum of the outcome to 4
- **THEN** the mark is returned with the reason `5 exceeds the declared maximum 4`, the response awaits a first mark, and a mark of 4 settles it

#### Scenario: Changed mark that a rescoring has put outside the range
- **WHEN** the kernel stops answering as a marker changes the mark of 3 that settled a response to 5, and answers again once a rescoring has lowered the maximum of the outcome to 4
- **THEN** the 5 is returned with the reason `5 exceeds the declared maximum 4`, the response awaits a first mark, and its result is not final, although the kernel holds the 3, until a mark of 4 settles it

#### Scenario: Mark that a rescoring lets go
- **WHEN** a mark of 5 has settled a response, and a rescoring lowers the maximum of the outcome to 4
- **THEN** the mark is returned with the reason `5 exceeds the declared maximum 4`, the response awaits a first mark, and a mark of 4 by the same marker settles it

#### Scenario: Correction that a rescoring lets go
- **WHEN** the score 3 of two marks was corrected to 5, and a rescoring lowers the maximum of the outcome to 4
- **THEN** the marks and the correction are returned with the reason `5 exceeds the declared maximum 4`, and the response awaits a first mark

### Requirement: Marking progress
The assessment platform SHALL return to a request with `marks:write`, for an examination, each item that has responses to mark, with its title and its number in the test, and with how many responses its marker can give a first mark, a second mark, and an adjudication, how many they have marked await another's mark, and how many are marked, whether or not the kernel holds their scores yet, each counted once. One that awaits an adjudicator SHALL count as marked to the markers of its two marks.

#### Scenario: Marking half done
- **WHEN** 12 of the 30 responses of an essay item in an examination with 1 marker have been marked
- **THEN** the item is returned with 18 awaiting a first mark and 12 marked

#### Scenario: Counts of each marker
- **WHEN** in an examination with 2 markers one marker has marked all 4 responses of an essay item, and a second has marked 1 of them, too far apart from the first
- **THEN** the progress counts 3 awaiting another and 1 marked for the first marker, 3 awaiting a second mark and 1 marked for the second, and 3 awaiting a second mark and 1 awaiting adjudication for a third

### Requirement: Scorer identifier
The assessment platform SHALL supply to the kernel, as the scorer identifier of every score of a response, the identifier of that response to mark, and SHALL return to a request with `marks:read` the marks of a response with their markers, times, values, and comments, one that its marker replaced with the time it was replaced.

#### Scenario: From a result to its markers
- **WHEN** an administrator reads a result whose essay score has the scorer identifier `rsp_09` and then reads the marks of `rsp_09`
- **THEN** two marks are returned, each with its marker's identifier, its time, and its value
