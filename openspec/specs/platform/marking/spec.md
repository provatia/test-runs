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

### Requirement: Responses to mark
A response to mark SHALL be one item of the result of one attempt of an examination, other than a preview attempt, that has an externally scored outcome awaiting its score. It SHALL exist from the completion of its attempt, and SHALL change its state only as shown:

```mermaid
stateDiagram-v2
  state "awaiting first mark" as first
  state "awaiting second mark" as second
  state "awaiting adjudication" as adjudication
  [*] --> first: the kernel completes the attempt, an outcome awaiting a score
  first --> settling: marked, with one marker
  first --> second: marked, with two
  second --> settling: marked, and the two resolved
  second --> adjudication: marked, and the two too far apart
  adjudication --> settling: marked by a third, or one of the two marks changed, and they are resolved
  settling --> settled: the kernel holds the scores
  settled --> settling: a mark changed, or a score corrected, or let go by a rescoring
  settled --> adjudication: one of two marks changed, and they are too far apart
  second --> first: a rescoring gives another range
  adjudication --> first: a rescoring gives another range
  settling --> first: a rescoring gives another range
  settled --> first: a rescoring gives another range
  first --> settling: a rescoring gives the range of earlier marks again
```

#### Scenario: Essay in a completed attempt
- **WHEN** 30 attempts of an examination whose test has one essay item and nineteen machine-scored items are completed
- **THEN** the examination has 30 responses to mark, all of the essay item

### Requirement: Response whose result is given up
While the entry of a response is withdrawn, as by a move to another examination, or its candidate has cancelled the result, the assessment platform SHALL give the response to no marker and count it nowhere as one that awaits a mark. Once the entry is reinstated, it SHALL await its mark again.

#### Scenario: Candidate moved with an essay written
- **WHEN** a candidate whose essay awaits a mark is moved to a make-up examination, their entry is reinstated, and they cancel the result
- **THEN** after the move and after the cancellation the essay is given to no marker, nor counted in what the examination awaits, in its marking progress, or among the examinations to mark, and after the reinstatement it is

### Requirement: Examinations to mark
The assessment platform SHALL list to a request with `marks:write` the examinations that have a response its marker can mark or adjudicate, each with its identifier, its title, and its responses counted as "Marking progress" counts them, and with no entry, candidate record, or window.

#### Scenario: Marker signed in
- **WHEN** a staff member holding only the marker role lists the examinations to mark, in an organisation where one examination has 18 responses awaiting a first mark and another has no response to mark
- **THEN** the first is returned with its title and 18 awaiting a first mark, and the second is not returned

#### Scenario: Everything marked by this marker
- **WHEN** a marker has given the first mark of each of the 4 responses of an examination with 2 markers, and they and a second marker list the examinations to mark
- **THEN** the examination is not returned to the first, and is returned to the second with 4 awaiting a second mark

### Requirement: Examinations that a marker has marked
The assessment platform SHALL list to a request with `marks:write` the examinations that have no response left for its marker ("Examinations to mark") and a mark of theirs that they may still change ("Mark changed by its marker"), the newest first, each with its identifier and its title.

#### Scenario: Last response marked
- **WHEN** a marker gives the last response left to them in each of two examinations a mark, and an administrator then releases the results of the first
- **THEN** both are returned after the marks, the newer first, and neither among those to mark, and after the release the second alone is

#### Scenario: Examination with responses left
- **WHEN** a marker has marked one of the two responses of an examination, and a second marker none
- **THEN** the examination is returned to neither among those marked, and to both among those to mark

### Requirement: Marking progress
The assessment platform SHALL return to a request with `marks:write`, for an examination, each item that has responses to mark, with its title and its number in the test, and with how many responses its marker can give a first mark, a second mark, and an adjudication, how many they have marked await another's mark, and how many are marked, whether or not the kernel holds their scores yet, each counted once. One that awaits an adjudicator SHALL count as marked to the markers of its two marks.

#### Scenario: Marking half done
- **WHEN** 12 of the 30 responses of an essay item in an examination with 1 marker have been marked
- **THEN** the item is returned with 18 awaiting a first mark and 12 marked

#### Scenario: Counts of each marker
- **WHEN** in an examination with 2 markers one marker has marked all 4 responses of an essay item, and a second has marked 1 of them, too far apart from the first
- **THEN** the progress counts 3 awaiting another and 1 marked for the first marker, 3 awaiting a second mark and 1 marked for the second, and 3 awaiting a second mark and 1 awaiting adjudication for a third

### Requirement: Markers beside each other
The assessment platform SHALL return to a request with `marks:read`, for each item of an examination that more than one marker has marked or returned a response to, each of its markers, with how many of their marks count, from 20 on the mean of these for each outcome, and how many of its responses they returned and have not marked since. It SHALL return the mean of all marks that count, and how many markers mark each response. It SHALL judge no marker by them.

#### Scenario: Marker stricter than another
- **WHEN** one marker has given 24 essays 4 points each, another has given 20 others 2 points each and returned 3, of which they marked 1 later, a third has given 2 others 5 points each, and a fourth has returned 2 and marked none, and an administrator compares the markers of the examination
- **THEN** the essay is returned with 24 marks, whose mean is 4, 20 marks, whose mean is 2, and 2 returned, 2 marks without a mean, and no mark and 2 returned, and the mean of all, 3.17

### Requirement: Marks that decide are compared with none
A mark that decided between two others ("Adjudication") SHALL be counted apart in the comparison of "Markers beside each other", and be in no mean of it, since only responses whose marks lie too far apart are decided.

#### Scenario: Marks that decided between two
- **WHEN** two markers have given the same 21 essays 4 points and 1 point each, and a third has decided one of them
- **THEN** the third stands with no mark and 1 decided, and the mean of all is 2.5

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
A taken response SHALL hold the item in the kernel's `scorer` view, with its title and its number in the test as the marking progress gives them, the candidate's response and files, and each outcome to mark with its type, its range, and the label its item gives it. It SHALL hold no name, reference, or candidate identifier, no identifier of the entry, the attempt, or the result, and, other than in an adjudication, no mark of another marker.

#### Scenario: Essay with a rubric
- **WHEN** a marker takes a response of an essay item whose outcome `SCORE` has a maximum of 5
- **THEN** the response holds the item with its scorer rubric, the candidate's text, and `SCORE` with the range 0 to 5, and names the response only by an identifier of its own

#### Scenario: Guide corrected before a response is taken
- **WHEN** an examination is rescored with a version of its essay that has another prompt and another rubric for scorers, and a marker takes a response written before
- **THEN** the response holds the prompt that its candidate read and the rubric of that version

#### Scenario: Second marker
- **WHEN** the second marker takes a response whose first mark was 4
- **THEN** the response holds no mark and no sign that it was marked before

### Requirement: Nothing of when a candidate answered
What a marker reads of a response SHALL NOT tell when its candidate answered or ended, by which someone who saw them leave would know whose it is: the identifiers of the response and of its files SHALL be random, a response SHALL be taken at random among those that await a mark, and no time but those of the marker's own reservation and marks SHALL stand beside it.

#### Scenario: Marker who saw a candidate leave
- **WHEN** a marker takes the essay and the drawing of a candidate whose attempt they saw end
- **THEN** no part of the identifiers of the two responses and of the file is a time

### Requirement: Marker's own mark that counts no more
Where its marker gave the response a mark in another range than it has ("Marks in another range"), a taken response SHALL hold the last such mark, as `earlier_mark`, with its comment and the range that it was given in, and SHALL NOT tell of a colleague's.

#### Scenario: Mark that a rescoring let go
- **WHEN** a marker gives 5 out of 5 with a comment, a rescoring puts a version in place that gives 4 at most, another marker takes the response and returns it, and then the first takes it
- **THEN** the other marker is shown no mark, and the first their 5 out of 5 and their comment

#### Scenario: Colleague's mark that a rescoring let go
- **WHEN** a response has two marks of 3 and 5 out of 5, a rescoring puts a version in place that gives 4 at most, and the marker of the 3 takes the response again
- **THEN** they are shown their 3, and nothing that names a 5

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
A taken response SHALL say, as `comment_shown`, whether the candidate may read the comment of its mark with their result, where a score rests on the mark (`specs/platform/results-release` "Marks that a score rests on"): what the examination's `marker_comments_shown` stated when the marker took it, whatever it states later, and the same whether the mark is the first, the second, or an adjudication. The mark SHALL keep what its marker was told.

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
A response SHALL await adjudication when the two marks of any of its outcomes differ by more than the tolerance, or when the resolution is `mean` and the mean of two marks of an outcome of base type `integer` is not a whole number.

#### Scenario: Beyond the tolerance
- **WHEN** the markers record 2 and 5, with a tolerance of 1
- **THEN** the response awaits adjudication and nothing is supplied to the kernel

#### Scenario: Mean of an integer outcome
- **WHEN** the markers record 3 and 4 for an outcome of base type `integer`, with a tolerance of 1 and the resolution `mean`
- **THEN** the response awaits adjudication

#### Scenario: Whole mean of an integer outcome
- **WHEN** the markers record 3 and 5 for an outcome of base type `integer`, with a tolerance of 2 and the resolution `mean`
- **THEN** the response is settled with the score 4

### Requirement: Adjudication
A response awaiting adjudication SHALL be taken by a request for the next adjudication of an item, apart from the request for the next response to mark, and only by a marker who gave neither of its marks, who SHALL be shown both marks with their comments and without their markers, and whose values SHALL settle the response and be supplied to the kernel.

#### Scenario: Third marker decides
- **WHEN** a third marker takes a response marked 2 and 5 and records 4
- **THEN** the response is settled with the score 4, and the kernel's result holds 4 for the outcome

#### Scenario: Marker of the response
- **WHEN** the marker who recorded 2 takes the next response awaiting adjudication and only that response awaits it
- **THEN** the assessment platform answers that no response awaits this marker

### Requirement: Agreement kept from both markers
The assessment platform SHALL answer the marker of one of two marks, recorded or changed, alike whether or not the two give a score, and no count SHALL tell that marker, so that nobody finds out by trying other values how a colleague marked.

#### Scenario: Second mark that differs
- **WHEN** the second marker of a response whose first mark is 2 records 2, or 5, with a tolerance of 1, and reads the marking progress
- **THEN** either is answered with the identifiers of the mark and of the response alone, and the response is counted to that marker as marked

### Requirement: Mark changed by its marker
A marker SHALL replace the values and the comment of a mark of theirs that counts, until its result is released, and never where results are released at completion or candidates may cancel theirs. After that, once a score of the response is corrected, or a third marker, who may change their own, takes it for adjudication, it SHALL be refused with 409 and `mark_stands`, and while the scores wait for the kernel with `response_not_settled`.

#### Scenario: Wrong key
- **WHEN** a marker records 3, the only mark its response awaits, and replaces it with 5 before the release
- **THEN** the result is `final` with 5, in a revision that is a `mark` as the one before it, and the marks of the response read 3, with the time it was replaced, and 5

#### Scenario: First of two marks changed
- **WHEN** the first of two markers replaces 2 with 4 while the response awaits a second mark, and the second records 4, with a tolerance of 0
- **THEN** the response is settled with the score 4

#### Scenario: Two marks that differ once one is changed
- **WHEN** two markers have settled a response with 4 and 4, with a tolerance of 1, one of them replaces theirs with 1, and an administrator releases the results of the closed examination
- **THEN** the response awaits adjudication, the release leaves its entry out with `result_not_final`, and the 3 that a third marker records settles it with 3

#### Scenario: Comment changed alone
- **WHEN** a marker whose mark of 3 settled a response replaces it with another 3 and a comment
- **THEN** the comment is returned with the mark, and the response stays settled, with nothing sent to the kernel

#### Scenario: Response taken for adjudication
- **WHEN** a third marker has taken a response marked 2 and 5, and the marker of the 2 replaces it with 5
- **THEN** the change is refused with 409 and the code `mark_stands`, and the third marker decides between 2 and 5

#### Scenario: Result released
- **WHEN** a marker replaces their mark of 3 after the result is released, and an administrator then corrects the score to 4 with a reason
- **THEN** the first is refused with 409 and the code `mark_stands`, and the second is taken

#### Scenario: Result left out of the first release
- **WHEN** an administrator releases two of the three results of an examination with cohort scores, and the marker of the third replaces their mark
- **THEN** the change is taken, and the cohort score of the third alone is computed again (`specs/platform/cohort-scoring` "Scale of the first release")

#### Scenario: Change whose answer was lost
- **WHEN** a marker sends the same change of 3 to 5 twice
- **THEN** both are answered with the mark of 5, the kernel's result gains one revision, and one mark is returned as replaced

### Requirement: Marks that their marker may change
The assessment platform SHALL list to a marker the marks they gave in an examination and may still change, the last first, and SHALL name the last with each response they take, each with its response, item, values, and time. It SHALL return such a response to that marker by its identifier as it was given to them, with their mark, its comment, and its time, with the mark they gave before it, and with nothing that tells of another's mark but what they were shown to decide.

#### Scenario: Marks of an evening
- **WHEN** a marker who gave three responses 5, 3, and 4, one after another, and whose colleague marked others between them, takes the next, reads the response of the mark that it names, and goes on so
- **THEN** 4, 3, and 5 are named in this order, the 5 names none before it, and none names the colleague's

#### Scenario: Own marks of an examination
- **WHEN** the same marker lists their marks of the examination, changes the 5 to 2, and lists them again
- **THEN** they read 4, 3, and 5, and then 2, 4, and 3, each with its time, and none of the colleague's

#### Scenario: Marks that stand
- **WHEN** a marker lists their marks of an examination after an administrator has corrected the score of one, a third marker has taken another for adjudication, and the result of a third is released
- **THEN** none of the three is listed

#### Scenario: Mark that a colleague's differs from
- **WHEN** the marker of a 2 reads its response, which awaits adjudication between 2 and 5
- **THEN** the response holds the item, the candidate's answer, and their 2, and nothing that names a 5 or an adjudication

#### Scenario: Mark of the third marker read again
- **WHEN** a third marker who decided between 2 and 5 with a 4 reads the response again
- **THEN** it holds the 2 and the 5, without their markers, and their 4

#### Scenario: Response that somebody else marked
- **WHEN** a marker reads by its identifier a response that they neither hold nor marked
- **THEN** the assessment platform responds with 404

### Requirement: Marker told that a mark stands at once
A taken response SHALL say, as `stands_at_once`, whether a mark of it stands as it is recorded, so that its marker knows before they record one that they cannot change it.

#### Scenario: Result that its candidate reads or cancels at once
- **WHEN** a marker takes a response of an examination whose results are released at completion, of one whose candidates may cancel their results, and of one that has neither
- **THEN** the first two say that their mark stands at once, and the third that it does not

### Requirement: Scorer identifier
The assessment platform SHALL supply to the kernel, as the scorer identifier of every score of a response, the identifier of that response to mark, and SHALL return to a request with `marks:read` the marks of a response with their markers, times, values, and comments, one that its marker replaced with the time it was replaced. Of a response scored on several outcomes, the result of the attempt SHALL give what its item says each means.

#### Scenario: From a result to its markers
- **WHEN** an administrator reads a result whose essay score has the scorer identifier `rsp_09` and then reads the marks of `rsp_09`
- **THEN** two marks are returned, each with its marker's identifier, its time, and its value

### Requirement: Correcting a score
A request with `results:write` SHALL replace the score of an outcome of a settled response with a value and a reason of 1 to 2,000 characters, which the assessment platform SHALL supply to the kernel. The marks of the response SHALL remain as they were recorded.

#### Scenario: Appeal upheld
- **WHEN** an administrator replaces the score 3 of a settled response with 4, with the reason "Appeal 2027-014 upheld"
- **THEN** the kernel's result gains a revision with the score 4, the response's two marks still read 3 and 3, and the correction is returned with its reason and the administrator's identifier

### Requirement: Range of a score
A mark and a correction SHALL each lie in the range that the version of the item which scores the response declares, from 0 where it declares a maximum alone, or, from the acceptance of a rescoring, in that of the version it puts in place. The range of a response that the rescoring left out (`specs/kernel/results` "Items a rescoring leaves out") SHALL stay that of the version which scores it.

#### Scenario: Correction of an essay that a rescoring left out
- **WHEN** an essay out of 5 that prints a number is left out of a rescoring with a version out of 4 that prints another, and an administrator corrects its score to 4.5
- **THEN** the correction is taken, and the kernel's result holds 4.5

#### Scenario: Score below 0
- **WHEN** a marker gives -1 for an outcome that declares the maximum 5 and no minimum, and an administrator corrects the score of a settled one to -1
- **THEN** the assessment platform refuses each with 422, as not from 0 to 5

### Requirement: Scores that wait for the kernel
The assessment platform SHALL keep a mark and a correction that a request gave whether or not the kernel then answers, and SHALL supply the scores they give at once and, while the kernel does not take them, again until it does. Until then the response SHALL take no other mark, no change of one, and no correction, a release SHALL leave its entry out, and no cohort score that rests on it SHALL be computed; a rank and an export SHALL count its result as the kernel holds it.

#### Scenario: Kernel gone once an adjudication is recorded
- **WHEN** the kernel stops answering as a third marker's mark is recorded, and an administrator releases the results of the closed examination before it answers again, and once more after it has
- **THEN** the mark is recorded, the first release leaves the entry out with `result_not_final`, and the second releases it with the score of that mark

#### Scenario: Kernel gone once a correction is recorded
- **WHEN** the kernel stops answering as an administrator's correction is recorded, and another correction of the response is asked for before it answers again
- **THEN** the first is returned as recorded, the second is refused with 409 and the code `response_not_settled`, and once the kernel answers its result gains one revision, with the score of the first

#### Scenario: Kernel gone once a mark is changed
- **WHEN** the kernel stops answering as a marker changes the mark of 3 that settled a response to 5, and before it answers again the marker changes it to 4 and an administrator releases the results of the closed examination
- **THEN** the first change is returned, the second is refused with 409 and the code `response_not_settled`, the release leaves the entry out with `result_not_final`, and once the kernel answers its result is `final` with 5

### Requirement: Marks in another range
A mark means something only in the range it was given in. Each mark and each correction SHALL be returned with the range that each outcome had then, and SHALL count only while the version that scores the response gives each the same range. Once a rescoring puts one in place that gives another, higher or lower, they SHALL be returned with it, as `other_ranges`, and the response SHALL await a mark again, from any marker. No response SHALL be settled by marks of two ranges.

#### Scenario: Essay worth half as much
- **WHEN** four responses are settled with 10, 8, 5, and 0 out of 10, and a rescoring puts a version in place that gives 5 at most
- **THEN** each awaits a first mark and no result is final, each mark is returned as given from 0 to 10 where the version gives 0 to 5, and a 4 by the marker of the 8 settles its response

#### Scenario: Essay worth twice as much
- **WHEN** a mark of 5 out of 5 has settled a response, and a rescoring puts a version in place that gives 10 at most
- **THEN** the response awaits a first mark, and its result is not final

#### Scenario: First of two marks given in another range
- **WHEN** the first marker records 5 out of 5, a rescoring puts a version in place that gives 4 at most, and the second marker records 4, with a tolerance of 1 and the resolution `higher`
- **THEN** the response awaits a second mark, and a 3 by the first marker settles it with 4

#### Scenario: Adjudication between two marks given in another range
- **WHEN** a response awaits adjudication between 2 and 5 out of 5, with a tolerance of 1, and a rescoring puts a version in place that gives 10 at most
- **THEN** the response awaits a first mark, and is given to nobody for adjudication

#### Scenario: Correction given in another range
- **WHEN** the score 3 of two marks was corrected to 5, and a rescoring lowers the maximum of the outcome from 5 to 4
- **THEN** neither the marks nor the correction counts, and the response awaits a first mark

#### Scenario: Mark that the kernel is sent after a rescoring
- **WHEN** the kernel stops answering as a marker changes the mark of 3 that settled a response to 5, and answers again once a rescoring has lowered the maximum of the outcome from 5 to 4
- **THEN** the kernel is not sent the 5, the response awaits a first mark, and a mark of 4 settles it

### Requirement: Mark given as a rescoring begins
A mark SHALL be held to the range that its marker was shown last, and not be refused because a rescoring was accepted since: it is then returned as one that waits, and the response awaits another. One given in the range of the version that a rescoring puts in place SHALL settle the response once that has scored it.

#### Scenario: Marker who was shown the earlier range
- **WHEN** a marker takes a response whose outcome gives 5 at most, a rescoring is accepted that raises it to 10, and the marker records 4
- **THEN** the mark is recorded as 4 from 0 to 5, the response awaits a first mark, and the marker who takes it again is shown their 4 as an earlier mark out of 5

#### Scenario: Marker who is faster than the rescoring
- **WHEN** a rescoring is accepted that raises the maximum of an outcome from 5 to 10, and a marker takes a response that it has not scored yet, is shown 10, and records 8
- **THEN** the mark is kept, and the kernel's result holds the 8 once the rescoring has scored the response

#### Scenario: Correction of marks that wait
- **WHEN** a rescoring is accepted that raises the maximum of an outcome from 5 to 10, and an administrator corrects a score of 5 to 7 before it has scored the response
- **THEN** the correction is refused with 409 and the code `response_not_settled`

### Requirement: Marks that count again
The marks and the corrections that wait for the range they were given in SHALL count again, and give the response its score without another mark, once a further rescoring puts a version in place that gives it, and those given in the range between SHALL wait.

#### Scenario: Maximum lowered by mistake and raised again
- **WHEN** two responses are settled with 5 out of 5, a rescoring puts a version in place that gives 4 at most, the marker gives the first response 4, and a further rescoring puts one in place that gives 5
- **THEN** both are settled with their 5, and the 4 is returned as one that waits

#### Scenario: Version of the mark put back
- **WHEN** a rescoring with version 2 of an essay, whose maximum is another, lets a mark of 5 given in version 1 wait, and a further rescoring puts version 1 back in its place
- **THEN** the kernel's result holds the 5 and is final

#### Scenario: Correction that counts again with its marks
- **WHEN** a response has 3 in `SCORE` and in `STYLE`, its `SCORE` is corrected to 5, a rescoring lowers the maximum of both from 5 to 4, the response is given 2 in both, and a further rescoring raises the maximum to 5 again
- **THEN** the response has 5 in `SCORE` and 3 in `STYLE`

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
