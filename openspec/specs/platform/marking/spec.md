# platform/marking Specification

## Purpose

Defines how the responses of an examination that no machine scores receive their scores: marking queues by item, the candidate's identity hidden from markers, one or two markers, the resolution of two marks, and adjudication.

## Requirements

### Requirement: Marking settings
An examination SHALL state the number of markers, 1 or 2, and, with 2 markers alone, a tolerance of 0 or more and a resolution, `higher` or `mean`. It SHALL have 1 marker unless the request states another number.

#### Scenario: Two markers without a resolution
- **WHEN** an invigilator creates an examination with 2 markers and no resolution
- **THEN** the assessment platform refuses with 422, naming `/marking/resolution`

#### Scenario: One marker with a tolerance
- **WHEN** an invigilator creates an examination with 1 marker and a tolerance of 1
- **THEN** the assessment platform refuses with 422, naming `/marking/tolerance`

### Requirement: Responses to mark
A response to mark SHALL be one item of the result of one attempt of an examination, other than a preview attempt, that has an externally scored outcome awaiting its score. It SHALL exist from the completion of its attempt.

#### Scenario: Essay in a completed attempt
- **WHEN** 30 attempts of an examination whose test has one essay item and nineteen machine-scored items are completed
- **THEN** the examination has 30 responses to mark, all of the essay item

### Requirement: Examinations to mark
The assessment platform SHALL list to a request with `marks:write` the examinations that have a response its marker can mark or adjudicate, each with its identifier, its title, and its responses counted as "Marking progress" counts them, and with no entry, candidate record, or window.

#### Scenario: Marker signed in
- **WHEN** a staff member holding only the marker role lists the examinations to mark, in an organisation where one examination has 18 responses awaiting a first mark and another has no response to mark
- **THEN** the first is returned with its title and 18 awaiting a first mark, and the second is not returned

#### Scenario: Everything marked by this marker
- **WHEN** a marker has given the first mark of each of the 4 responses of an examination with 2 markers, and they and a second marker list the examinations to mark
- **THEN** the examination is not returned to the first, and is returned to the second with 4 awaiting a second mark

### Requirement: Marking progress
The assessment platform SHALL return to a request with `marks:write`, for an examination, each item that has responses to mark, with its title and its number in the test, and with how many responses its marker can give a first mark, can give a second mark, and can adjudicate, how many await another since that marker has marked them, and how many have the scores that their marks give, whether or not the kernel holds them yet, each response counted once.

#### Scenario: Marking half done
- **WHEN** 12 of the 30 responses of an essay item in an examination with 1 marker have been marked
- **THEN** the item is returned with 18 awaiting a first mark and 12 settled

#### Scenario: Counts of each marker
- **WHEN** in an examination with 2 markers one marker has marked all 4 responses of an essay item, and a second has marked 1 of them, too far apart from the first
- **THEN** the progress counts 4 awaiting another for the first marker, 3 awaiting a second mark and 1 awaiting another for the second, and 3 awaiting a second mark and 1 awaiting adjudication for a third

### Requirement: Numbers of items
An item's number SHALL be that of its first question in the test, as the kernel gives it to the candidate (`specs/kernel/candidate-session` "Questions an item stands for"). It SHALL have none in a test that may give each attempt its items in an order of its own, or not all of them, as one that shuffles, selects, or skips items by a pre-condition or a branch rule does, or whose sections stand in documents of their own; and an item that stands for no question SHALL have none.

#### Scenario: Test that may pass over an item
- **WHEN** a marker reads the progress of an examination whose test is linear and holds an item with a pre-condition
- **THEN** the items are named by their titles and have no number

#### Scenario: Essay after an item of several questions
- **WHEN** a marker reads the progress of an examination whose test holds an item that states 10 questions, and then an essay
- **THEN** the essay has the number 11

#### Scenario: Essay after a page that asks nothing
- **WHEN** a marker reads the progress of an examination whose test holds an item that states 0 questions, and then an essay
- **THEN** the essay has the number 1

### Requirement: Taking a response
A request with `marks:write` SHALL take the next response of an item of an examination, which reserves it to that marker for 30 minutes. A reserved response SHALL be given to no other marker, and a marker SHALL be given no response that they have marked.

#### Scenario: Two markers at once
- **WHEN** two markers take the next response of the same item at the same moment
- **THEN** each receives a different response

#### Scenario: Reservation lapsed
- **WHEN** a marker takes a response and records no mark for 31 minutes, and another marker takes the next response
- **THEN** the second marker can receive that response

#### Scenario: Outcomes that their item leaves to a program
- **WHEN** the two outcomes of an essay item are declared `externalMachine`, a program with a platform credential of `marks:write` marks one of its two responses, takes the other, and records nothing for 31 minutes, and a marker takes the next response
- **THEN** the marker receives the other response, each mark of both outcomes settles its response, and the kernel's results hold both marks

#### Scenario: Nothing left for this marker
- **WHEN** a marker who gave the first mark of every response of an item takes the next response, in an examination with 2 markers
- **THEN** the assessment platform answers that no response awaits this marker

### Requirement: What a marker is shown
A taken response SHALL hold the item in the kernel's `scorer` view, with its title and its number in the test as the marking progress gives them, the candidate's response and files, and each outcome to mark with its type and range. It SHALL hold no name, reference, or candidate identifier, no identifier of the entry, the attempt, or the result, and, other than in an adjudication, no mark of another marker.

#### Scenario: Essay with a rubric
- **WHEN** a marker takes a response of an essay item whose outcome `SCORE` has a maximum of 5
- **THEN** the response holds the item with its scorer rubric, the candidate's text, and `SCORE` with the range 0 to 5, and names the response only by an identifier of its own

#### Scenario: Second marker
- **WHEN** the second marker takes a response whose first mark was 4
- **THEN** the response holds no mark and no sign that it was marked before

### Requirement: Marker's own mark that counts no more
Where its marker gave the response a mark that counts no more ("Scores that a rescoring lets go"), a taken response SHALL hold the last such mark, with its comment, and SHALL NOT say which score was refused, since another marker may have given it.

#### Scenario: Mark that a rescoring let go
- **WHEN** a rescoring lets go a marker's mark of 5 with a comment, and another marker takes the response and returns it, and then the first takes it
- **THEN** the other marker is shown no mark, and the first their 5 and their comment

#### Scenario: Colleague's mark that a rescoring let go
- **WHEN** of two marks of 3 and 5, resolved by the higher, a rescoring lets go the score of 5, since its version allows 4, and the marker of the 3 takes the response again
- **THEN** they are shown their 3, and nothing that names a score of 5

### Requirement: Name of a file a marker is given
Of the name that the candidate gave a file, which may be their own, a taken response SHALL hold the extension alone, and the staff interface SHALL give it to the file a marker saves, so that the marker's device finds the program that opens it. The button that saves the file SHALL name the extension, since the file may be a program itself.

#### Scenario: File that no browser knows
- **WHEN** a marker takes a response whose file, of the media type `application/octet-stream`, the candidate named `Budi Santoso.IPYNB`, and saves the file
- **THEN** the response holds `ipynb` and nothing else of that name, and the name of the saved file ends in `.ipynb`

#### Scenario: Program handed in as a document
- **WHEN** a marker takes a response whose file, of the media type `application/pdf`, the candidate named `essay.exe`
- **THEN** the button that saves the file names `.exe`, and not the media type

### Requirement: Reading a taken response
A marker SHALL read again, by its identifier, a response reserved to them, as it was given when they took it.

#### Scenario: Page reloaded while marking
- **WHEN** a marker takes a response and reads it again by its identifier 10 minutes later
- **THEN** the same response is returned, still reserved to the marker until 30 minutes after it was taken

#### Scenario: Response of another marker
- **WHEN** a marker reads by its identifier a response reserved to another marker
- **THEN** the assessment platform responds with 404

### Requirement: Recording a mark
A marker SHALL record, for a response they have taken, a value for each outcome to mark and optionally a comment of at most 2,000 characters. The assessment platform SHALL refuse a value that is not of the outcome's type or lies outside its range, and a mark for a response another marker has taken since the reservation lapsed.

#### Scenario: Mark above the maximum
- **WHEN** a marker records 7 for an outcome whose maximum is 5
- **THEN** the assessment platform refuses with 422, naming the outcome, and the response is still reserved to the marker

#### Scenario: Mark after the reservation passed to another marker
- **WHEN** a marker records a mark 40 minutes after taking a response that another marker took 5 minutes earlier
- **THEN** the assessment platform refuses with 409 and the code `response_not_reserved`

### Requirement: Marker told who reads the comment
A taken response SHALL say, as `comment_shown`, whether the candidate may read the comment of its mark with their result: what the examination's `marker_comments_shown` stated when the marker took it, whatever it states later, and the same whether the mark is the first, the second, or an adjudication. The mark SHALL keep what its marker was told.

#### Scenario: Choice turned on while a response is taken
- **WHEN** a marker takes a response, an administrator sets `marker_comments_shown` to true, and the marker reads the response again and records a mark with a comment
- **THEN** both readings say that the candidate does not read the comment with their result, and the released result holds none

#### Scenario: Response passed to another marker
- **WHEN** that marker returns the response instead, and another takes it
- **THEN** the other marker is told that the candidate may read the comment with their result

### Requirement: Returning a response
A marker SHALL be able to return a response they have taken without marking it, which ends its reservation. It SHALL be given to them again only when no other response of the item awaits them.

#### Scenario: Marker knows the candidate's handwriting
- **WHEN** a marker returns a taken response
- **THEN** the response awaits a mark again and another marker can take it

#### Scenario: Program that cannot tell
- **WHEN** a program takes the responses of an item one after another, marks 1 of the 3 and returns the others, and stops at the first that it is given a second time
- **THEN** it has been given each of the 3 before that one, and a marker can take both that it returned

### Requirement: One marker
In an examination with 1 marker, a recorded mark SHALL settle its response, and the assessment platform SHALL supply its values to the kernel as the external scores of the outcomes, up to 100 of them in one request.

#### Scenario: Last essay marked
- **WHEN** a marker records 4 for the only outcome awaiting a score in a result
- **THEN** the kernel's result holds 4 for that outcome and is `final`

#### Scenario: Essay marked on two outcomes
- **WHEN** a marker records 4 for one outcome of a response and 2 for the other
- **THEN** the kernel's result gains one revision, which holds both scores

### Requirement: Two markers
In an examination with 2 markers, a response SHALL be marked by two different markers, and the assessment platform SHALL supply nothing to the kernel before the second mark is recorded.

#### Scenario: First of two marks
- **WHEN** the first marker records 4 for a response
- **THEN** the response awaits a second mark and the kernel's result is still `pending_external_scoring`

### Requirement: Resolution of two marks
For each outcome of a response with two marks, the score SHALL be the common value when they are equal and, when they differ by no more than the tolerance, the higher or the mean, as the examination's resolution states; their difference and the tolerance SHALL be compared to 8 decimals. A response whose every outcome has a score by this rule SHALL be settled and its scores supplied to the kernel.

#### Scenario: Equal marks
- **WHEN** both markers record 4, with a tolerance of 0
- **THEN** the response is settled with the score 4

#### Scenario: Within the tolerance, higher
- **WHEN** the markers record 3 and 4, with a tolerance of 1 and the resolution `higher`
- **THEN** the response is settled with the score 4

#### Scenario: Within the tolerance, mean
- **WHEN** the markers record 3.0 and 4.0 for an outcome of base type `float`, with a tolerance of 1 and the resolution `mean`
- **THEN** the response is settled with the score 3.5

#### Scenario: One mark computed in two ways
- **WHEN** the markers record 10 and 9.99999999999998, which is 0.1 added a hundred times in floating-point arithmetic, with a tolerance of 0 and the resolution `higher`
- **THEN** the response is settled with the score 10

### Requirement: Responses sent to adjudication
A response SHALL await adjudication when the two marks of any of its outcomes differ by more than the tolerance, when the resolution is `mean` and the mean of two marks of an outcome of base type `integer` is not a whole number, or when the score that they give an outcome lies outside its range, as a rescoring between them may have narrowed it.

#### Scenario: Beyond the tolerance
- **WHEN** the markers record 2 and 5, with a tolerance of 1
- **THEN** the response awaits adjudication and nothing is supplied to the kernel

#### Scenario: Mean of an integer outcome
- **WHEN** the markers record 3 and 4 for an outcome of base type `integer`, with a tolerance of 1 and the resolution `mean`
- **THEN** the response awaits adjudication

#### Scenario: Whole mean of an integer outcome
- **WHEN** the markers record 3 and 5 for an outcome of base type `integer`, with a tolerance of 2 and the resolution `mean`
- **THEN** the response is settled with the score 4

#### Scenario: Maximum lowered between two marks
- **WHEN** the first marker records 5, a rescoring lowers the maximum of the outcome to 4, and the second marker records 4, with a tolerance of 1 and the resolution `higher`
- **THEN** the response awaits adjudication, and the 3 that a third marker records settles it

### Requirement: Adjudication
A response awaiting adjudication SHALL be taken by a request for the next adjudication of an item, apart from the request for the next response to mark, and only by a marker who gave neither of its marks, who SHALL be shown both marks with their comments and without their markers, and whose values SHALL settle the response and be supplied to the kernel.

#### Scenario: Third marker decides
- **WHEN** a third marker takes a response marked 2 and 5 and records 4
- **THEN** the response is settled with the score 4, and the kernel's result holds 4 for the outcome

#### Scenario: Marker of the response
- **WHEN** the marker who recorded 2 takes the next response awaiting adjudication and only that response awaits it
- **THEN** the assessment platform answers that no response awaits this marker

### Requirement: Scorer identifier
The assessment platform SHALL supply to the kernel, as the scorer identifier of every score of a response, the identifier of that response to mark, and SHALL return to a request with `marks:read` the marks of a response with their markers, times, values, and comments.

#### Scenario: From a result to its markers
- **WHEN** an administrator reads a result whose essay score has the scorer identifier `rsp_09` and then reads the marks of `rsp_09`
- **THEN** two marks are returned, each with its marker's identifier, its time, and its value

### Requirement: Correcting a score
A request with `results:write` SHALL replace the score of an outcome of a settled response with a value and a reason of 1 to 2,000 characters, which the assessment platform SHALL supply to the kernel. The marks of the response SHALL remain as they were recorded.

#### Scenario: Appeal upheld
- **WHEN** an administrator replaces the score 3 of a settled response with 4, with the reason "Appeal 2027-014 upheld"
- **THEN** the kernel's result gains a revision with the score 4, the response's two marks still read 3 and 3, and the correction is returned with its reason and the administrator's identifier

### Requirement: Range of a score
A mark, the score that marks give, and a correction SHALL each lie in the range that the version of the item which scores the response declares, from 0 where it declares a maximum alone, or, from the acceptance of a rescoring, in that of the version it puts in place. The range of a response that the rescoring left out (`specs/kernel/results` "Items a rescoring leaves out") SHALL stay that of the version which scores it.

#### Scenario: Correction of an essay that a rescoring left out
- **WHEN** an essay out of 5 that prints a number is left out of a rescoring with a version out of 4 that prints another, and an administrator corrects its score to 4.5
- **THEN** the correction is taken, and the kernel's result holds 4.5

#### Scenario: Score below 0
- **WHEN** a marker gives -1 for an outcome that declares the maximum 5 and no minimum, and an administrator corrects the score of a settled one to -1
- **THEN** the assessment platform refuses each with 422, as not from 0 to 5

### Requirement: Scores that wait for the kernel
The assessment platform SHALL keep a mark and a correction that a request gave whether or not the kernel then answers, and SHALL supply the scores they give at once and, while the kernel does not take them, again until it does. Until then the response SHALL take no other mark and no correction, a release SHALL leave its entry out, and its examination's cohort scores SHALL NOT be computed; a rank and an export SHALL count its result as the kernel holds it, which is not final while a mark waits.

#### Scenario: Kernel gone once an adjudication is recorded
- **WHEN** the kernel stops answering as a third marker's mark is recorded, and an administrator releases the results of the closed examination before it answers again, and once more after it has
- **THEN** the marker is told that the mark settles the response, the first release leaves the entry out with `result_not_final`, and the second releases it with the score of that mark

#### Scenario: Kernel gone once a correction is recorded
- **WHEN** the kernel stops answering as an administrator's correction is recorded, and another correction of the response is asked for before it answers again
- **THEN** the first is returned as recorded, the second is refused with 409 and the code `response_not_settled`, and once the kernel answers its result gains one revision, with the score of the first

### Requirement: Scores that a rescoring lets go
Where a rescoring narrows the range of an outcome, so that the kernel lets go the score of a response (`specs/kernel/results` "External scores outside a replacement's range"), or refuses the first it is sent, the marks and the corrections of the response SHALL be returned with the reason, as `refused`, and SHALL count as none. The response SHALL await a first mark again, from any marker, one who marked it before included.

#### Scenario: Mark that a rescoring has put outside the range
- **WHEN** the kernel stops answering as a marker's mark of 5 is recorded, the only one its response awaits, and answers again once a rescoring has lowered the maximum of the outcome to 4
- **THEN** the mark is returned with the reason `5 exceeds the declared maximum 4`, the response awaits a first mark, and a mark of 4 settles it

#### Scenario: Mark that a rescoring lets go
- **WHEN** a mark of 5 has settled a response, and a rescoring lowers the maximum of the outcome to 4
- **THEN** the mark is returned with the reason `5 exceeds the declared maximum 4`, the response awaits a first mark, and a mark of 4 by the same marker settles it

#### Scenario: Correction that a rescoring lets go
- **WHEN** the score 3 of two marks was corrected to 5, and a rescoring lowers the maximum of the outcome to 4
- **THEN** the marks and the correction are returned with the reason `5 exceeds the declared maximum 4`, and the response awaits a first mark

### Requirement: Correction that the kernel refuses
A correction that the kernel refuses for its range while it holds another score of the outcome SHALL be returned with the reason, as `refused`, and SHALL count as none under every later version too, and the outcome SHALL keep the score it has.

#### Scenario: Correction that a rescoring has put outside the range
- **WHEN** the kernel stops answering as a correction of the score 3 to 5 is recorded, and answers again once a rescoring has lowered the maximum of the outcome to 4
- **THEN** the correction is returned with the reason `5 exceeds the declared maximum 4`, and the outcome still has the score 3

#### Scenario: Refused correction that a later version allows
- **WHEN** a response has 3 in `SCORE` and in `STYLE`, its correction of `SCORE` to 5 is refused so, `STYLE` is then corrected to 1, a further rescoring lets go the 3, since its version allows 2, and another puts in place a version that allows 5
- **THEN** the response has 3 in `SCORE` and 1 in `STYLE` again, and its correction to 5 still has its reason

### Requirement: Marks that count again
The marks and the corrections that a rescoring had count as none SHALL count again, with no reason, and give the response its score without another mark, once a further rescoring puts a version in place that allows it, unless the response has been given a mark since.

#### Scenario: Maximum lowered by mistake and raised again
- **WHEN** a rescoring lets go the mark of 5 of each of two responses, since its version allows 4, a marker gives the first response 4 anew, and a further rescoring puts in place a version that allows 5
- **THEN** the second response is settled with its 5, which no longer has a reason, and the first keeps the 4 given since

#### Scenario: Version of the mark put back
- **WHEN** a rescoring with version 2 of an essay lets go a mark of 5 given in version 1, and a further rescoring puts version 1 back in its place
- **THEN** the kernel's result holds the 5 and is final

### Requirement: Recorded spoken answer heard by the marker
A taken response whose file is a recorded spoken answer (`specs/player/rendering` "Recorded spoken answer") SHALL give the file with its media type, and the staff interface SHALL show its length as the browser reads it from the file, parsing nothing on the server, and SHALL play it to the marker beside the outcomes to mark, with controls that play, pause, and move within it, which the keyboard and a screen reader operate, in each browser `docs/player.md` supports, whichever of them recorded it.

#### Scenario: Spoken answer marked
- **WHEN** a marker takes a response whose file is a recording of 45 seconds
- **THEN** the response holds the file with its media type, and the staff interface shows a length of 45 seconds and plays it beside the outcomes to mark

#### Scenario: Recording made in another browser
- **WHEN** a marker using Safari 16.4 takes a response recorded in Chrome 135, and another marker using Chrome 135 one recorded in Safari 16.4
- **THEN** each recording plays from its start to its end

#### Scenario: Recording by the keyboard
- **WHEN** a marker, with the keyboard alone, plays a recording, pauses it, and moves 10 seconds back
- **THEN** the recording plays from 10 seconds before the pause, and a screen reader reads each control with its state
