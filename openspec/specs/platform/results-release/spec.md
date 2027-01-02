# platform/results-release Specification

## Purpose

Defines when the results of an examination reach its candidates: how they are held back until they are released, by staff or at completion, what a candidate then reads of scores, responses, solutions, and comments, and how a candidate may cancel a result.

## Requirements

### Requirement: When results are released
An examination SHALL state when its results are released as `results_released`: `by_staff`, by the release of "Release", or `at_completion`, as "Release at completion" states. It SHALL be `by_staff` unless the request states another, and SHALL be `by_staff` in an examination that states a `standardised` cohort score.

#### Scenario: Results released at completion
- **WHEN** an administrator creates an examination whose candidates read `score`, with `results_released` `at_completion`
- **THEN** the examination is returned with `results_released` `at_completion`

#### Scenario: Released at completion with a standardised score
- **WHEN** an administrator creates an examination with `results_released` `at_completion` and a `standardised` cohort score
- **THEN** the assessment platform refuses with 422, naming `results_released`

#### Scenario: Ability released at completion
- **WHEN** an administrator creates an examination with `results_released` `at_completion` and one `irt_2pl` cohort score
- **THEN** the examination is returned with both

### Requirement: Results are held back
Until an entry's results are released, the assessment platform SHALL give the candidate no outcome and no review of any of its attempts, except the outcomes that "Cancelling a result" gives before the choice.

#### Scenario: Access code entered after the examination
- **WHEN** a candidate enters the access code the day after the examination closed and the entry's results are not released
- **THEN** the assessment platform answers that the results are not released, and returns no outcome

#### Scenario: Outcomes before the choice
- **WHEN** a candidate of an examination whose results are released by staff and whose candidates may cancel a result ends the attempt, keeps the result, and enters the access code after the close, before the release
- **THEN** the candidate read the outcomes before the choice, and the access code entered after the close is answered that the results are not released, with no outcome

### Requirement: Release
A request with `results:release` SHALL release the results of a closed examination, for every entry that is neither withdrawn nor held back ("Holding results back") and has a completed attempt that is not cancelled and whose attempts all have the status `final` or `cancelled`, or for the entries it names, and SHALL be answered with the entries released. A release SHALL NOT be withdrawn, and SHALL release no cancelled result and no withdrawn entry.

#### Scenario: Releasing every final result
- **WHEN** an administrator releases the results of a closed examination in which 29 entries have final results and 1 awaits marking
- **THEN** 29 entries are released and the response names the 1 that was not, with the code `result_not_final`

#### Scenario: Result that rests on an unread answer
- **WHEN** an administrator releases the results of a closed examination whose one entry has a result that awaits no score, and of which the test scores an answer that the kernel could not read (`specs/kernel/attempts` "Score of an item that could not be read")
- **THEN** no entry is released, and the response names the entry with the code `result_not_final`

#### Scenario: Absent entry
- **WHEN** an administrator releases the results of a closed examination in which 1 entry made no attempt
- **THEN** that entry is not released and the response does not name it

#### Scenario: Cancelled result left out of the release
- **WHEN** an administrator releases the results of a closed examination in which 29 entries have final results and the candidate of 1 cancelled the result of its only attempt
- **THEN** 29 entries are released, the response does not name the cancelled one, and its candidate reads no outcome

#### Scenario: Entry moved before the release
- **WHEN** an administrator releases the results of a closed examination in which 29 entries have final results and a 30th, with a completed attempt, was moved to the make-up examination
- **THEN** 29 entries are released, and the moved one is neither released nor named

#### Scenario: Delivery deleted before the release
- **WHEN** another client of the tenant has deleted the delivery of a closed examination with 1 completed entry, and an administrator releases its results, and does so again
- **THEN** each request is answered with the entry as released

#### Scenario: Release repeated after a withdrawal
- **WHEN** an administrator releases the results of 2 named entries, one of them is then withdrawn, and the release is sent again with its idempotency key
- **THEN** it is answered as before, with both entries as released

#### Scenario: Result under investigation
- **WHEN** an administrator releases the results of 28 named entries, leaving out one with an incident under investigation
- **THEN** the 28 are released and the candidate of the one left out is still answered that the results are not released

#### Scenario: Examination still published
- **WHEN** an administrator releases the results of a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_not_closed`

### Requirement: Holding results back
A request with `results:release` SHALL hold back the results of the entries it names, final or not, for a reason if it gives one. Every release but one that names the entry SHALL leave them out, the assessment platform's own too, and the examination SHALL await them no more. They SHALL say since when they are held back, by whom, and why, also once released, and a second request SHALL change none of it. Released results SHALL NOT be held back.

#### Scenario: Result that a colleague holds back
- **WHEN** an administrator holds back 1 of 3 final results with the reason "Being looked into", and another counts the release and releases every final result
- **THEN** the counts are 2 to release, named, 0 not final, and 1 held back, named too, 2 entries are released, the third is named with the code `result_held`, its result says who holds it back and why, and the examination awaits nothing

#### Scenario: Result released by name after it was held back
- **WHEN** a release then names that entry
- **THEN** it is released, its candidate reads the result, and the results still say who held it back and why

#### Scenario: Result held back before its mark
- **WHEN** an administrator holds back an entry whose essay awaits a mark, the essay is marked, and another releases every final result
- **THEN** the entry is not released, and is named with the code `result_held`

#### Scenario: Result held back in an examination that releases at completion
- **WHEN** an entry of an examination whose results are released `at_completion` and whose candidates may cancel a result is held back, and the examination closes before its candidate has chosen
- **THEN** the assessment platform does not release it, and a request that names it does

#### Scenario: Results released already
- **WHEN** a request holds back 2 entries, of which 1 is released
- **THEN** the assessment platform refuses with 409 and the code `results_released`, naming that entry, and holds back neither

### Requirement: Results held back meanwhile
Where a release that names its entries asks for it, the assessment platform SHALL refuse the release if the results of one of them are held back, naming each, so that none is released that a colleague has held back since the client read the results.

#### Scenario: Result held back before a release that names it
- **WHEN** an administrator reads that 3 results are to release, a colleague holds back 1 of them, and the administrator releases the 3 by name and asks for none that is held back
- **THEN** the assessment platform refuses with 409 and the code `result_held`, naming that entry, and releases none

### Requirement: Counting a release
The assessment platform SHALL return to a request with `results:read` how many entries of an examination a release of every entry would release, which they are, and of which of them an incident is recorded; how many it would leave out, since an attempt of theirs has a status other than `final` or `cancelled`, or since they are held back; and how many are released, so that a release takes those counted. An entry whose every completed attempt is cancelled SHALL be counted in none of these.

#### Scenario: Counted before and after
- **WHEN** a request counts the release of an examination of three completed entries, two of them marked, before its release and after it
- **THEN** the counts are 2 to release, named, 1 left out, and 0 released before, and 0, 1, and 2 after

#### Scenario: Counted with an incident
- **WHEN** a request counts the release of an examination of two completed entries, both final, of one of which an invigilator recorded an incident
- **THEN** the counts are 2 to release, and that one is named as having an incident

#### Scenario: Counted with a cancelled result
- **WHEN** a request counts the release of an examination of three completed entries, all final, the only attempt of one of them cancelled
- **THEN** the counts are 2 to release, 0 left out, and 0 released

#### Scenario: Counted while cohort scores are awaited
- **WHEN** a request counts the release of an examination of 30 completed entries whose results await only their cohort scores
- **THEN** the counts are 0 to release, 30 left out, and 0 released

#### Scenario: Counted with a result released before its mark
- **WHEN** a request counts the release of an examination whose results are released `at_completion`, and whose one completed entry, released, awaits a mark
- **THEN** the counts are 0 to release, 0 left out, and 1 released

### Requirement: Ranks at a release
The counts of a release SHALL hold, in an examination that ranks, how many of its entries are still to be ranked, released or not, so that staff learn before a release that the ranks it gives are not final (`specs/platform/ranks` "Final rank").

#### Scenario: Release before the last mark
- **WHEN** a request counts the release of a closed examination that ranks two entries, once one of their two essays is marked, and again once both are
- **THEN** the counts say that 1 entry is still to be ranked, and then none

### Requirement: Corrections not taken over
While a closed examination has a result to release, the count of its release SHALL name what was corrected since, or annulled in another one, and is not in force in it (`specs/platform/rescoring` "What was corrected since an examination"): each question annulled, and the 100 other versions stored last. It SHALL leave out a question annulled in it, and one of which nothing changed that is read or that scores. Where the kernel does not say so within 1 second, the count SHALL be answered without.

#### Scenario: Key corrected before the release
- **WHEN** an administrator corrects the key of a question after the close, and counts the release of the examination
- **THEN** the count names the question, and once the examination is rescored with it names nothing

#### Scenario: Question annulled in the other session
- **WHEN** a question is annulled in session A, and an administrator counts the release of session B, which presents it
- **THEN** the count names the question as annulled, and after the release of every result names nothing

#### Scenario: Question annulled here and then mended
- **WHEN** a question of a closed examination is annulled, its next version is stored, and a request counts the release
- **THEN** the count does not name the question

#### Scenario: Counted while the kernel does not answer
- **WHEN** a request counts the release of a closed examination while the kernel does not answer
- **THEN** it is answered with the counts, and without what was corrected

### Requirement: Earlier versions among what is not taken over
Of a version that counting a release names and that is an earlier one again (`specs/platform/rescoring` "Later version that is an earlier one again"), the count SHALL say that it is, and whether a rescoring of the examination replaced that one.

#### Scenario: Older package imported before the release
- **WHEN** an examination is rescored with the corrected key of a question, the package of before is imported again, and a request counts the release
- **THEN** the count names the question as an earlier version again that a rescoring replaced

### Requirement: Titles of what is not taken over
Counting a release SHALL state the title of a question annulled in another examination ("Corrections not taken over") to a request that reads what a result was asked (`specs/platform/results` "Answers of a result"), and that of a later version, which no result shows until a rescoring takes it over, only to one with `content:read`.

#### Scenario: Titles that the results role is told
- **WHEN** a staff member holding only the results role and a program with `results:read` alone each count the release of session B once its question is annulled in session A, and again once session B is rescored with a corrected version of it and a later one is stored
- **THEN** the first count tells the staff member the title of the question and the program none, and the second tells neither the title of the later version

### Requirement: Counting right answers
The assessment platform SHALL count of each question how many candidates opened it and how many answered it right, with the greatest score declared by the version that scored it: once the examination is closed and no attempt is open, after each rescoring, and, while it is open and releases results at completion or lets candidates cancel theirs, a day after an attempt ended, once for all within it.

#### Scenario: Counted at the close
- **WHEN** an examination closes in which 40 candidates opened a question whose right option is B, of whom 2 chose B, 30 chose C, and 8 chose A
- **THEN** the question is counted as opened by 40 and answered right by 2

#### Scenario: Counted again after a rescoring
- **WHEN** that examination is rescored with C as the right option of the question
- **THEN** the question is counted as answered right by 30

#### Scenario: Attempt that the close ended
- **WHEN** staff close an examination while one candidate is still answering
- **THEN** nothing is counted until the assessment platform has learnt that their attempt is completed, and their answers are then among those counted

#### Scenario: Wrong key of a tryout that stays open
- **WHEN** an examination that is open for 6 months releases results at completion, 40 candidates end on its first day, of whom 2 chose B, which the key of a question names, and 30 chose C, and a day has passed since the first of them ended
- **THEN** counting its release states that question, and the examination is among those that await something, with 1 key in doubt

#### Scenario: Wrong key where candidates may cancel a result
- **WHEN** an examination whose results staff release, and whose candidates may cancel theirs, is open, 40 candidates have ended, of whom 2 chose B, which the key of a question names, and 30 chose C, and a day has passed since the first of them ended
- **THEN** counting its release states that question alone, and the examination is among those that await something, with 1 key in doubt

#### Scenario: Counted after the delivery is deleted
- **WHEN** another client of the tenant deletes the delivery of a closed examination with one key in doubt, an administrator says that the key is right, and the answers are due to be counted again
- **THEN** the key is no longer in doubt, the count ends, and counting the release states no question

#### Scenario: Attempt that ends during a count
- **WHEN** an examination that is open releases results at completion, a candidate's attempt ends while the answers of the others are being counted, and no attempt ends after it
- **THEN** the answers are counted again a day after it ended, and theirs are among them

### Requirement: Candidates whose answers are counted
"Counting right answers" SHALL count each candidate once, by their first completed attempt, whether or not they cancelled its result, and none who is withdrawn.

#### Scenario: Candidate with two attempts
- **WHEN** a candidate chose in their first attempt another option than the key names, read the solutions, and chose that of the key in their second
- **THEN** the question is counted as opened by them once, and not as answered right

#### Scenario: Wrong key for which candidates cancelled
- **WHEN** an examination closes in which 30 candidates opened a question whose key names B, 2 chose B, 20 chose C, and 10 of the 30 cancelled their result
- **THEN** the question is counted as opened by 30, and its key is in doubt

### Requirement: Keys that are not checked
The assessment platform SHALL leave an annulled question out of the check of the keys, and SHALL count by reason each other of which the answers say nothing: one with fewer than 30 scored answers, one of which a person or another program gives the score or a part of it, one that declares no greatest score above 0, one each of whose options gives points, so that none is wrong, and the questions that one item stands for together. An answer whose processing stopped SHALL not count.

#### Scenario: Questions of a personality test
- **WHEN** an examination holds a question whose options give 1 to 5 points, and 100 of its 812 candidates chose the one that gives 5
- **THEN** the question is not among those to check, and is counted as not checked, since every option gives points

#### Scenario: Options with points of which one is right
- **WHEN** a question gives 0, 1, 0, and 0 points for its options, and one of 32 candidates chose the second
- **THEN** its key is in doubt, and it is among those to check

#### Scenario: Trial question that counts for nothing
- **WHEN** an examination holds a question worth 0 points, of which 10 of 40 candidates chose the right option
- **THEN** the question is not among those to check, and is counted as not checked, since it has no greatest score above 0

#### Scenario: Text of ten gaps
- **WHEN** an item stands for the ten questions of a text with ten gaps, all of which 3 of 40 candidates filled right
- **THEN** it is not among those to check, and ten questions are counted as not checked

#### Scenario: Question annulled before the release
- **WHEN** the question of an examination that 2 of 40 candidates answered right is annulled, and the answers are counted again
- **THEN** the question is not among those to check, although everyone has its points, nor counted as not checked

#### Scenario: Essay not marked yet
- **WHEN** an examination closes whose essay nobody has marked
- **THEN** the essay is counted as not checked, and the questions with options are checked

#### Scenario: Essay marked by criteria
- **WHEN** a marker has given each of 40 essays 3 of 5 points, added up from what they gave for its content and its language
- **THEN** the essay is counted as not checked

### Requirement: Key in doubt
The key of a question with one right option SHALL be in doubt where a wrong one was chosen more often, and those who were right have on average a smaller share of all other points than the others, or are fewer than 5. That of any other SHALL be where nobody was right, or, unless an adaptive section chose it, those who were right have such a smaller share, with at least 5 of each. A question without a greatest score SHALL count in no share.

#### Scenario: Wrong key among harder questions
- **WHEN** the key of a question of an examination of 60 candidates names C where B is right, 36 chose B, among them the 20 best, and 18 chose C, and 9, 11, and 12 of the best alone answered three harder questions right
- **THEN** the key of that question is in doubt and none of the other three, and it stands before them among those to check

#### Scenario: Harder questions for whoever is right
- **WHEN** an adaptive section gives whoever answered a typed question right harder questions next, so that they have the smaller share of the other points, and nobody answered another typed question right
- **THEN** the key of the second is in doubt, and that of the first is not

### Requirement: Key of another paper
Counting a release SHALL state whether, of at least 10 questions with one right option whose keys were checked, a wrong option was chosen more often than the right one in more than three quarters.

#### Scenario: Key of another paper
- **WHEN** in each of 12 questions the same 10 of 40 candidates chose the option that the key names, and the 30 others one other option
- **THEN** counting the release states it, although no key of them is in doubt

#### Scenario: Hard test
- **WHEN** a wrong option was chosen more often than the right one in 9 of 12 questions
- **THEN** counting the release does not state it

### Requirement: Keys to check
Counting a release SHALL state the questions whose keys are to be checked, with both counts, and the number every candidate saw, if one: first each whose key is in doubt, then those whose wrong option chosen most lies furthest above the right one, as a share of those who opened it, then those with the lowest share right. While staff have a result to release, three, or as many as are in doubt; else those in doubt. Until the answers are counted, it SHALL say so, as SHALL a closed examination.

#### Scenario: Shifted key
- **WHEN** the key of five questions names B, and all but one of 40 candidates chose C in each
- **THEN** counting the release states all five

#### Scenario: Class of 25
- **WHEN** 25 candidates sat an examination
- **THEN** counting its release states no question to check, and counts each as not checked, and the examination does not say that any are counted

#### Scenario: Questions that not everyone opened
- **WHEN** 100 candidates opened one question, which 5 of them answered right, and 31 opened three others, each of which 14 answered right
- **THEN** counting the release states the question of the 100 first

#### Scenario: Release counted before the answers are
- **WHEN** an administrator counts the release within the second in which the examination closed
- **THEN** no question is stated, and the examination says that its right answers are being counted

#### Scenario: Every result released
- **WHEN** staff release the last result of the examination without a look at the one key in doubt, and it is then rescored for another question
- **THEN** counting its release states that question alone, before the rescoring and after it, the examination awaits it, and says in between that its right answers are being counted

### Requirement: Key found right
Whoever may rescore an examination SHALL be able to say that a key in doubt is right, which the audit trail records. Counting a release SHALL then state that question no longer, nor SHALL the examination await it, whatever later answers say, until a later version of its item is in doubt. Once a later version with another document is stored, it SHALL refuse this until a rescoring takes that version over, and counting a release SHALL say so of the question.

#### Scenario: Key found right
- **WHEN** an administrator says that the one key in doubt of an open examination is right, and 60 more candidates choose the wrong option
- **THEN** counting its release states no question, and the examination is not among those that await something

#### Scenario: Next question in the place of one found right
- **WHEN** an administrator says that the first of the three questions to check is right, whose key was in doubt, before the release
- **THEN** counting the release states the two others, and the next after them

#### Scenario: Corrected version in doubt
- **WHEN** staff said that the key of version 1 of a question is right, and most candidates choose a wrong option of version 2
- **THEN** the key of the question is in doubt again

#### Scenario: Key corrected before the rescoring
- **WHEN** an author has corrected the key of the question in doubt, nobody has rescored the examination, and an administrator says that the key is right
- **THEN** the assessment platform refuses with 422, naming `/item`, and the key stays in doubt

### Requirement: Right option beside the one chosen most
For a request that reads what a result was asked (`specs/platform/results` "Answers of a result"), counting a release SHALL state the title of each question to check and, of one with one right option, that option and the wrong one chosen most, with how many chose each. An option SHALL be named by the label that stood before it, or by its text, cut after a word at 100 characters, where the options had none or were shuffled.

#### Scenario: Key that names the wrong option
- **WHEN** an administrator counts the release of an examination of 40 results whose second question, with the options A to C, 2 candidates answered with its right option B, and 30 with C
- **THEN** the first question stated is number 2, opened by 40 and answered right by 2, with B chosen by 2 and C chosen by 30

#### Scenario: Shuffled options
- **WHEN** the options of that question were shuffled for each candidate, and read "Mercury", "Venus", and "Mars"
- **THEN** its right option is named "Venus", and the wrong one chosen most "Mars"

#### Scenario: Question of gaps
- **WHEN** one of the three is a question of three gaps
- **THEN** it is stated with its number, its title, and its counts, and with no option

#### Scenario: Role that reads results alone
- **WHEN** a staff member holding only the results role counts the release of an open examination whose results are released at completion, the key of one of whose questions is in doubt
- **THEN** the question is stated by its number and its counts, with neither its title nor an option, and not at all where its number differs between candidates

#### Scenario: Questions told to the results role after the close
- **WHEN** that staff member counts the release once the examination is closed
- **THEN** each question is stated as an administrator reads it, with its title and its options, also where its number differs between candidates

### Requirement: Naming an entry that cannot be released
A release that names an entry whose attempt has a status other than `final` or `cancelled`, or that has no completed attempt that is not cancelled, SHALL release none of the entries it names and SHALL name each such entry.

#### Scenario: Named entry awaiting marking
- **WHEN** an administrator releases 3 named entries of which 1 awaits marking
- **THEN** the assessment platform refuses with 409, naming that entry with `result_not_final`, and none of the 3 is released

#### Scenario: Named entry whose result was cancelled
- **WHEN** an administrator releases 3 named entries, the only attempt of one of which was cancelled
- **THEN** the assessment platform refuses with 409, naming that entry, and none of the 3 is released

#### Scenario: Named entry awaiting a cohort score
- **WHEN** an administrator releases 3 named entries of an examination whose cohort scores are not computed
- **THEN** the assessment platform refuses with 409, naming the 3 with `result_not_final`, and none is released

### Requirement: Release at completion
In an examination whose results are released `at_completion` ("When results are released"), the assessment platform SHALL release an entry, whatever its result's status, within 10 seconds after the kernel records the completion of its attempt, or, in one whose candidates may cancel a result, when the candidate keeps it or, without a choice, at the close ("Cancelling a result"). An entry that was withdrawn then it SHALL release within 60 seconds of its reinstatement, and one held back not at all.

#### Scenario: Score at the end
- **WHEN** a candidate of an examination whose results are released `at_completion` ends the attempt at 10:15:00 while 30 other attempts are in progress, and the result holds `SCORE` 412
- **THEN** by 10:15:10 the entry is released and its candidate reads 412, and the 30 attempts are still in progress

#### Scenario: Result released before its mark
- **WHEN** an attempt of that examination whose essay awaits a mark is completed, and the essay is marked an hour later
- **THEN** the entry is released at the completion with the status `awaiting_marking`, and after the mark its candidate reads the outcomes the mark changed, with the status `final`

#### Scenario: Waiting to go on at the close
- **WHEN** a candidate whose device failed has entered the access code on another and waits to go on with the open attempt as the examination is closed
- **THEN** the entry is released within 10 seconds of the completion of the attempt, as the others are

#### Scenario: Attempts ended by the close
- **WHEN** an examination whose candidates may cancel a result is closed while 900 attempts are in progress
- **THEN** each of the 900 entries is released

#### Scenario: Close while a rescoring goes on
- **WHEN** an examination that issues score reports, and whose candidates may cancel a result, closes before a rescoring of it has ended, and a candidate has not chosen
- **THEN** the entry is released, its candidate reads the status `awaiting_rescoring` and no score, and once the rescoring has ended the new score, with which a report is then issued

#### Scenario: Entry reinstated after the close
- **WHEN** an entry is withdrawn while its candidate has not chosen, the examination closes, and the entry is reinstated the day after
- **THEN** it is released, and its candidate reads the result

### Requirement: Result read before the close
In an examination whose results are released `at_completion`, an access code of a released entry that has no open attempt and no attempt left SHALL be accepted before the close, SHALL leave the entry's state as it is, and SHALL return an entry token with which the candidate reads what "What a candidate reads" gives. An entry whose last attempt staff terminated has none left (`specs/platform/admission` "No attempt after a termination").

#### Scenario: Code entered again after the attempt
- **WHEN** a candidate whose only attempt, of an attempt limit of 1, was completed and released at 10:15 enters the access code at 10:40, in an examination whose `closes_at` is 12:00
- **THEN** the candidate reads the result, and the entry is still `completed`

#### Scenario: Result of an attempt that staff ended
- **WHEN** an invigilator terminates the first of 2 attempts, whose result is released as it is completed, and the candidate enters the access code again before the close
- **THEN** the candidate reads the result, and that they have 0 attempts left

### Requirement: First release of an examination
With one examination read alone, the assessment platform SHALL return when its first result was released, `first_released_at`, once one is, after which what its candidates read, its cohort scores, and its rank do not change, so that a screen offers no change it would refuse.

#### Scenario: Settings fixed by the first release
- **WHEN** an administrator reads an examination before and after its first result is released at 12:05
- **THEN** the first read has no `first_released_at`, and the second has 12:05

### Requirement: Outcomes candidates read
The outcomes an examination's candidates read SHALL be the outcome variables of single cardinality its test version declares at test level whose `view` names `candidate`, in the order of their declaration, each labelled by its `interpretation`, or by its identifier where it declares none, as entry INT-102 of the interpretation record reads QTI.

#### Scenario: Section scores of SKD CPNS
- **WHEN** the test version of an examination declares `SCORE`, `TWK`, `TIU`, and `TKP` for the view `candidate`, interpreted as "Total", "Tes Wawasan Kebangsaan", "Tes Intelegensia Umum", and "Tes Karakteristik Pribadi", and `RAW` with no view
- **THEN** its candidates read those four outcomes with those labels, in that order, and not `RAW`

### Requirement: Outcomes labelled for the candidate
Of a test version that declares no outcome for `candidate`, the candidates SHALL read `SCORE` alone. That `SCORE`, and a boolean `PASS` that declares no `interpretation`, SHALL be labelled in the candidate's locale, as the score and as whether they passed.

#### Scenario: Test that declares no outcome for candidates
- **WHEN** the test version of an examination declares `SCORE` and `LULUS_PG`, neither with a view
- **THEN** its candidates read `SCORE` alone

### Requirement: What a candidate is told
From the acceptance of their access code on, the entry SHALL tell a candidate what they will read, and when.

#### Scenario: Told before the release
- **WHEN** a candidate enters an examination whose candidates read `score`, and whose results are released by staff
- **THEN** the entry says that they read the score once it is released

#### Scenario: Told of the score at the end
- **WHEN** a candidate enters an examination whose candidates read `score`, and whose results are released `at_completion`
- **THEN** the entry says that they read the score as the attempt ends

### Requirement: What a candidate reads
An access code of a released entry, where candidates read anything but `nothing`, SHALL be accepted after the close, and SHALL give, for each completed attempt not cancelled, the examination's title, the completion time, the result's status, whether the attempt is terminated, whether a CAT engine's failure cut a section short, and the outcomes of "Outcomes candidates read" with labels and maxima, as the kernel holds them. Where candidates read `nothing`, it SHALL give no part of a result.

#### Scenario: Released result
- **WHEN** a candidate whose attempt scored 32 of a declared maximum of 40 enters the access code after the release, of a test that declares no outcome for candidates
- **THEN** the candidate reads the examination's title, the completion time, and `SCORE` 32 of 40

#### Scenario: Section scores
- **WHEN** an examination's candidates read `SCORE`, `TWK`, `TIU`, and `TKP`, labelled "Total", "Tes Wawasan Kebangsaan", "Tes Intelegensia Umum", and "Tes Karakteristik Pribadi", and a released result holds 412 of 550, 95 of 150, 115 of 175, and 202 of 225
- **THEN** the candidate reads the four, in that order, each with its label, its value, and its maximum, and no other outcome of the test

#### Scenario: Test without a declared maximum
- **WHEN** the test declares `SCORE` without a maximum and the attempt scored 32
- **THEN** the candidate reads 32 and no maximum

#### Scenario: Examination whose candidates read nothing
- **WHEN** an entry of an examination whose candidates read `nothing` is released, and a person enters its access code
- **THEN** the person is answered that the examination is closed, as for an entry that is not released, and reads no score

#### Scenario: Result of an attempt ended for misconduct
- **WHEN** two candidates read their released results, in an examination that neither ranks nor issues score reports, and staff terminated the attempt of the first
- **THEN** the result of the first says that its attempt is terminated, and that of the second that it is not

### Requirement: Result corrected after its release
Once what its candidate reads of a score has changed after the release, its value, its bounds, or the least that passes, a final result SHALL give when it last did, and the page SHALL say that the result was corrected, and when. It SHALL NOT show the reason that staff gave. A score that takes the place of an awaited one corrects nothing. One that comes where none was awaited, or that goes, is a correction.

#### Scenario: Score corrected after release
- **WHEN** an administrator corrects a score of a released result so that its `SCORE` becomes 33, and the candidate enters the access code again
- **THEN** the candidate reads 33 of 40, and when the result was corrected

#### Scenario: Mark that comes after the release
- **WHEN** a result is released at completion while its essay awaits a mark, the essay is marked, and a rescoring then changes an outcome that candidates do not read
- **THEN** the candidate reads the score, and of no correction

#### Scenario: Pass mark moved after the release
- **WHEN** a released candidate has 86.29 points, and the examination is rescored with a version of its test that asks for 79 points in place of 78
- **THEN** the candidate still passes, reads "79 to pass", and reads when the result was corrected

#### Scenario: Score that nobody awaited
- **WHEN** an examination of a test without a pass mark is rescored, after the release, with a version that has one
- **THEN** the candidate reads whether they passed, where nothing stood before, and when the result was corrected

### Requirement: Scale that does not begin at 0
Where an outcome declares a least value other than 0, the results of the candidate and of staff, the score board, and the score report SHALL give it beside the greatest, and SHALL show the value on a scale from the one to the other: 31 of 68 reads as nearly half, though no answer was right.

#### Scenario: Score on a scale from 31 to 68
- **WHEN** the test declares for candidates a score from 31 to 68, and a released result without a right answer holds 31
- **THEN** the candidate reads "31 on a scale from 31 to 68", as do staff and whoever reads the report

### Requirement: What a score asks for
Where an outcome declares a `mastery-value`, the results of the candidate and of staff, the score board, and the score report SHALL give it beside the value, as the least score that passes. The entry SHALL give each such outcome that its candidates will read, by the version whose scoring gives the results, unless they read `nothing` or the kernel does not describe the test within 1 second, and the start page SHALL say what each asks for.

#### Scenario: Told what a score asks for
- **WHEN** a candidate enters an examination whose test asks for a total of 60 of 100 and for 6 of the 10 points of "Mathematics", and whose candidates read `score`
- **THEN** the start page says, before the attempt begins, "To pass, at least" 60 of 100 and 6 of 10 in "Mathematics"

#### Scenario: Told nothing of a score that nobody reads
- **WHEN** a candidate enters an examination of that test whose candidates read `nothing`
- **THEN** the entry names no score to pass

#### Scenario: Pass mark corrected before another candidate enters
- **WHEN** a test asks for 25 points, a version of it for 28 is stored and the examination rescored by it, and another candidate enters
- **THEN** their entry gives 28 as the least score that passes

### Requirement: Scores without a value
A result SHALL give the outcomes its candidates read that hold a value or rest on a score still awaited (`specs/kernel/results` "Outcomes not yet settled"), the first 20 of them, so that a candidate reads no score of a part they did not take, and SHALL give no value of one that rests on such a score. A result in which none of these outcomes does either SHALL give each with the value NULL.

#### Scenario: Subjects a candidate chose
- **WHEN** a test declares for candidates the scores of 3 compulsory subjects and of 20 to choose from, and a result is released of a candidate who took the 3 and the last 2 of the 20
- **THEN** the candidate reads those five, in the order the test declares them, and none of the other 18

#### Scenario: Score that awaits its mark
- **WHEN** a result released at completion holds `READING` 5 and awaits the mark that gives `WRITING`, which counts as 0 until then, and the mark is then given
- **THEN** the candidate reads both labels at first, `WRITING` without a value, and its value after the mark

#### Scenario: Score that never came
- **WHEN** a test declares for candidates a scale and whether they passed, both computed from the ability of a CAT engine, and staff go without the ability
- **THEN** the candidate reads both labels, each with the value NULL

#### Scenario: Score from elsewhere still to come
- **WHEN** a result released at completion, whose every answer is scored, awaits the score of an earlier stage, from which `NILAI_AKHIR` is computed
- **THEN** the candidate reads the status `awaiting_outcome`, and the label of `NILAI_AKHIR` without a value

### Requirement: Comments of markers shown
An examination SHALL state as `marker_comments_shown` whether its candidates read the comments of their markers ("Comment of a marker"), `false` unless the request states otherwise. It MAY be `true` only where its candidates read anything but `nothing`, and a request with `examinations:write` MAY change it in any state.

#### Scenario: Comments where candidates read nothing
- **WHEN** an administrator creates an examination whose candidates read `nothing`, with `marker_comments_shown` true
- **THEN** the assessment platform refuses with 422, naming `marker_comments_shown`

#### Scenario: Candidates who come to read nothing
- **WHEN** an administrator sets `candidates_read` to `nothing` on a draft examination whose `marker_comments_shown` is true
- **THEN** the assessment platform refuses with 422, naming `candidates_read`, and the examination is as before

#### Scenario: Comments turned off after the release
- **WHEN** an administrator sets `marker_comments_shown` to false on a closed examination, one of whose candidates has read a comment with their released result
- **THEN** the candidate reads the result without the comment

### Requirement: Comment of a marker
In an examination whose `marker_comments_shown` is true, a released result SHALL give its candidate, for each settled response in the order of the questions, the comments of the marks its scores rest on, in the order they were given, whose markers were told so (`specs/platform/marking` "Marker told who reads the comment"), with the question's number where every attempt has one order, and whether a score was corrected since. It SHALL give no marker, mark, or reason of a correction.

#### Scenario: Essay with a comment
- **WHEN** a marker records 4 for an essay, the third question, with the comment "Names the oxide, not how it formed.", and the result is released
- **THEN** the candidate reads the comment for question 3 with their score, and nothing that names the marker

#### Scenario: Comments of two questions
- **WHEN** the drawing of question 4 is marked with a comment before the essay of question 3 is, and the result is released
- **THEN** the candidate reads the comment on the essay first

#### Scenario: Comments of two markers and an adjudicator
- **WHEN** two markers record 2 and 5 for a response, a third settles it with 4, and each writes a comment
- **THEN** the candidate reads the third comment alone

#### Scenario: Adjudicator without a comment
- **WHEN** two markers record 2 and 5 for a response, each with a comment, and a third settles it with 4 and writes none
- **THEN** the candidate reads no comment

#### Scenario: Score corrected after the comment
- **WHEN** an administrator corrects the score 3 of a released result to 4, with a reason
- **THEN** the candidate reads the comment, that the score was corrected after it, and not the reason

#### Scenario: Comment written before the choice
- **WHEN** two essays of an examination are marked with comments, one before `marker_comments_shown` is set to true and one after, and their results are released
- **THEN** the first candidate reads no comment, and the second reads theirs

#### Scenario: Practice essay marked after the end
- **WHEN** an attempt of a practice examination ends, the candidate reads the result, and a marker then marks the essay with a comment
- **THEN** the result holds no comment at first, and the comment once the mark is recorded

#### Scenario: Comment in no document
- **WHEN** the score report of an attempt with a comment its candidate reads is downloaded and looked up
- **THEN** none of them holds the comment

### Requirement: Marks that a score rests on
The scores of a settled response SHALL rest on the adjudicator's mark alone where there is one, and else on its one mark, or, of two, on both where the resolution is `mean`, and where it is `higher` on each that gives an outcome its score, compared to 8 decimals: on both where they are equal. A mark that counts no more, since its marker changed it or a rescoring refused it, SHALL be none of them.

#### Scenario: Higher of two marks, each with a comment
- **WHEN** two markers record 4 and then 3 for one response, and 3 and then 4 for another, each with a comment, with a tolerance of 1 and the resolution `higher`
- **THEN** each candidate reads the comment of the 4 alone

#### Scenario: Higher mark without a comment
- **WHEN** of two such markers only the one who records 3 writes a comment
- **THEN** the candidate reads none

#### Scenario: Mean of two marks, each with a comment
- **WHEN** two markers record 3 and 4, each with a comment, with a tolerance of 1 and the resolution `mean`
- **THEN** the candidate reads both, the first marker's before the second's

#### Scenario: Equal marks, each with a comment
- **WHEN** two markers record 4 and 4, each with a comment, with the resolution `higher`
- **THEN** the candidate reads both

#### Scenario: Comment of the first marker alone
- **WHEN** two markers record 4 and 4 for a response, and only the first writes a comment
- **THEN** the candidate reads it

#### Scenario: Two outcomes of two marks
- **WHEN** two markers with the resolution `higher` record 4 and 3 for one outcome of a response and 2 and 3 for the other, and for another response 4 and 3 for the one and 3 and 2 for the other, each mark with a comment
- **THEN** the first candidate reads both comments, and the second the first marker's alone

#### Scenario: Higher mark changed before the release
- **WHEN** two markers record 4 and 3, each with a comment, and the first changes the 4 to 2 before the result is released
- **THEN** the candidate reads the comment of the 3 alone

#### Scenario: Higher mark refused by a rescoring
- **WHEN** a rescoring narrows the range of the outcome to 3 after a candidate has read the comment of the 4
- **THEN** the candidate reads no comment until the response has a score again, and then that of the mark it rests on

### Requirement: Comment before a result is kept
Of a result that its candidate has still to keep or cancel, the assessment platform SHALL give them no comment of a marker.

#### Scenario: Second result still to be kept
- **WHEN** a candidate keeps the result of their first attempt, an essay of their second is marked with a comment, and they read their results before and after they keep the second
- **THEN** they read the comment of the first both times, and that of the second only after

### Requirement: Review policy at the release
At the first release of an examination whose candidates read `score_and_responses` or `score_responses_and_solutions`, the assessment platform SHALL give its delivery the review policy `responses`, until "Solutions after the close" gives another. It SHALL otherwise leave the delivery's review policy `none`.

#### Scenario: Examination whose candidates read the score alone
- **WHEN** an examination whose candidates read `score` releases an entry, and the candidate enters the access code
- **THEN** the delivery's review policy is still `none` and the candidate receives no candidate session token

#### Scenario: Examination whose candidates read their responses
- **WHEN** an examination whose candidates read `score_and_responses` makes its first release
- **THEN** its delivery's review policy is `responses`

#### Scenario: First release at completion
- **WHEN** an examination whose results are released `at_completion` and whose candidates read `score_and_responses` releases its first entry while 30 attempts are in progress
- **THEN** its delivery's review policy is `responses`, and the 30 candidates' next saves are recorded

### Requirement: Tokens at the first release
At the first release that staff make of an examination, whatever its candidates read, the assessment platform SHALL first have the kernel revoke the candidate session tokens of every attempt whose `attempt.completed` event it has not applied yet, since applying one revokes them. An examination that releases `at_completion` is open at its first release, and one of these attempts may still be answered: the tokens of each end with its event alone.

#### Scenario: Release while a completion is not applied
- **WHEN** an attempt was completed while the assessment platform was stopped, the examination is then closed, and its first release leaves that entry out
- **THEN** the kernel refuses, as unauthenticated, a review requested with the candidate session token that entry's candidate held

#### Scenario: First release just after a move
- **WHEN** an entry is moved while its candidate takes an attempt, and the examination is closed and makes its first release before the assessment platform has applied the completion of that attempt
- **THEN** the kernel refuses, as unauthenticated, a review requested with the candidate session token that the entry's candidate held

### Requirement: Review policy while what candidates read changes
Once an examination has released a result, its delivery SHALL have the review policy of what its candidates read then, whatever a change of `candidates_read` or another first release did while the kernel was asked for the first. A first release that finds `candidates_read` changed since it asked the kernel SHALL release nothing before the kernel has given the policy of the new value.

#### Scenario: Slower of two first releases
- **WHEN** a first release of an examination whose candidates read the solutions waits for the kernel, `candidates_read` is changed to `score_and_responses`, another request makes the first release, and the kernel then answers the first
- **THEN** the delivery's review policy is `responses`

#### Scenario: First release whose answer came too late
- **WHEN** a first release of an examination whose candidates read the solutions waits for the kernel and gives up on its answer, `candidates_read` is changed to `score_and_responses`, another request makes the first release, and what the first asked then reaches the kernel
- **THEN** the delivery's review policy is `responses`

#### Scenario: First release cut off half-way
- **WHEN** the kernel stops once it has revoked the candidate session tokens for a first release, and the release is repeated when the kernel answers again
- **THEN** no result is released, shown, or reported before the repeat, and each is released once by it

#### Scenario: What candidates read changed during a first release
- **WHEN** `candidates_read` is changed while the kernel is asked for the release of an entry whose attempt is completed, or whose candidate keeps their result, in an examination whose results are released `at_completion`
- **THEN** the entry is released with the review policy of the new value

#### Scenario: First release as the delivery closes
- **WHEN** the assessment platform learns at once of the completion that makes the first release of an examination whose candidates read the solutions, and of the close of its delivery by the kernel
- **THEN** the delivery's review policy is `responses_and_solutions`

### Requirement: Review after release
A candidate session token for a review SHALL be issued only for a completed attempt, whose result is not cancelled, of a released entry of an examination whose candidates read their responses, so that, with the revocation of `specs/platform/admission` "Completion", the candidate of an unreleased entry holds none the kernel accepts.

#### Scenario: Review of responses
- **WHEN** an examination whose candidates read `score_and_responses` releases an entry, and the candidate enters the access code
- **THEN** the candidate receives a candidate session token with which the kernel returns each item with the candidate's response

#### Scenario: Open attempt asked for as a review
- **WHEN** an entry whose first attempt is released has a second in progress, and a browser in which its access code was entered, and which waits for admission, asks to review the second
- **THEN** the assessment platform refuses with 404, and reviews the first when asked

#### Scenario: Unreleased entry of a released examination
- **WHEN** 28 entries of an examination are released and the candidate of an unreleased entry uses a candidate session token issued during the examination
- **THEN** the kernel refuses the request as unauthenticated

### Requirement: When solutions are shown
An examination whose candidates read `score_responses_and_solutions` SHALL state as `solutions_shown` when they read the solutions and the explanations: `at_close`, for every candidate from the close, or `at_completion`, for each candidate as their result is released. It SHALL be `at_close` unless the request states another, SHALL be refused, naming it, in an examination whose candidates read no solutions, and is set to `at_completion` only with `results:release`.

#### Scenario: Solutions as each result is released
- **WHEN** a staff member creates an examination whose results are released `at_completion`, whose candidates read `score_responses_and_solutions`, and whose `solutions_shown` is `at_completion`
- **THEN** the examination is created with those settings

#### Scenario: Solutions where candidates read none
- **WHEN** an administrator creates an examination whose candidates read `score` and whose `solutions_shown` is `at_close`
- **THEN** the assessment platform refuses with 422, naming `solutions_shown`

### Requirement: Test that shows no solutions
Where the candidates of an examination read `score_responses_and_solutions`, and its test shows no solutions, as `specs/qti/content-inspection` "Solutions that a test shows" states, the entry and its results SHALL tell the candidate of their score and their responses, and of no solutions. The entry says what the examination states while the kernel does not describe the test within 1 second.

#### Scenario: Test without show-solution
- **WHEN** a candidate ends an attempt at a test that declares no `show-solution`, in an examination whose candidates read `score_responses_and_solutions`, and whose `solutions_shown` is `at_completion`
- **THEN** their entry reads `score_and_responses` without a `solutions_shown`, before the end and after it, their results say that no solutions are readable, and the review gives their responses and no correct response

### Requirement: Solutions after the close
Where an examination's candidates read `score_responses_and_solutions` and its `solutions_shown` is `at_close`, the assessment platform SHALL give its delivery the review policy `responses_and_solutions` from the later of its first release and its close, and not before, so that no candidate still answering learns a solution from one who has finished.

#### Scenario: First release at completion with solutions
- **WHEN** a candidate of an examination whose results are released `at_completion` and whose candidates read `score_responses_and_solutions` ends their attempt at 10:20, the first of the examination, while 40 others are still answering, and the examination closes at 11:40
- **THEN** from 10:20 the delivery's review policy is `responses` and the candidate reads their responses without the solutions, and from 11:40 it is `responses_and_solutions` and they read the solutions too

#### Scenario: Close by staff before anybody has finished
- **WHEN** staff close an examination whose results are released `at_completion` and whose candidates read `score_responses_and_solutions` while everybody still answers, and the attempts that this ends are released before the assessment platform has recorded the close
- **THEN** the delivery's review policy is `responses_and_solutions`

#### Scenario: First result kept as staff close the examination
- **WHEN** the first candidate of such an examination who may cancel their result keeps it as staff close the examination, so that the kernel closes the delivery after it has opened the reviews and before the assessment platform has recorded the release
- **THEN** the delivery's review policy is `responses_and_solutions`

#### Scenario: Release by staff with solutions
- **WHEN** an examination whose results are released by staff and whose candidates read `score_responses_and_solutions` makes its first release after its close
- **THEN** its delivery's review policy is `responses_and_solutions`

### Requirement: Solutions with a result released at completion
An examination whose `solutions_shown` is `at_completion` SHALL have its results released `at_completion`; a request that would break this SHALL be refused with 422, naming the member it sets. It MAY let each candidate take it several times, rank its entries, and show its score board, which `specs/platform/ranks` "Rank by the first attempt" then decides.

#### Scenario: Solutions at completion with a release by staff
- **WHEN** a request creates an examination whose results are released `by_staff` and whose `solutions_shown` is `at_completion`
- **THEN** the assessment platform refuses it with 422 and the code `invalid_request`, naming `solutions_shown`

#### Scenario: Release by staff stated after solutions at completion
- **WHEN** an administrator has staff release the results of an examination whose `solutions_shown` is `at_completion`
- **THEN** the assessment platform refuses with 422, naming `results_released`

#### Scenario: Practice test sold for months
- **WHEN** an administrator creates an examination open from 1 January to 31 March, admitted by code alone, with an attempt limit of 3, a rank by `SCORE` that candidates read, its score board on, and `solutions_shown` `at_completion`
- **THEN** the examination is created with those settings

### Requirement: Solutions at completion
Where an examination's `solutions_shown` is `at_completion`, the assessment platform SHALL give each attempt the review policy `responses_and_solutions` of `specs/kernel/review` "Review policy of an attempt" as its entry is released, and SHALL leave the delivery's own policy `responses` until the close, and `responses_and_solutions` from it.

#### Scenario: Window open for a month
- **WHEN** a candidate of such an examination, open from 1 to 31 March, ends their attempt on 2 March while others have not begun
- **THEN** on 2 March they read their responses, the solutions, and each question's explanation, and a candidate who has not finished reads none

### Requirement: Cancelling offered
An examination SHALL state as `candidates_may_cancel` whether its candidates may cancel a result, as "Cancelling a result" states. It SHALL be `false` unless the request states otherwise, SHALL be `false` in an examination whose candidates read `nothing`, and is set to `true` only with `results:release` (`specs/platform/access` "Write scopes of results and records").

#### Scenario: Cancelling offered
- **WHEN** an administrator creates an examination whose candidates read `score` and may cancel a result
- **THEN** the examination is returned with cancelling offered

#### Scenario: Cancelling where candidates read nothing
- **WHEN** an administrator creates an examination whose candidates read `nothing` and may cancel a result
- **THEN** the assessment platform refuses with 422, naming `candidates_may_cancel`

### Requirement: Cancelling a result
In an examination whose candidates may cancel a result, from the completion of an attempt until its candidate chooses or the examination closes, whichever is first, an entry token of the entry SHALL read the outcomes of "What a candidate reads" of that attempt, as its result holds them, and SHALL keep or cancel that result. A result not chosen by the close SHALL be kept.

#### Scenario: Result kept
- **WHEN** a candidate of an examination whose results are released `at_completion` keeps the result at the end of the attempt
- **THEN** the entry is released within 10 seconds, and the candidate reads the result

#### Scenario: No choice by the close
- **WHEN** a candidate closes the end page without choosing, and the examination closes at 12:00
- **THEN** the result is kept, and a choice made at 12:05 is refused with 409 and the code `choice_closed`

### Requirement: Choice made on the result as it was read
A first choice of "Cancelling a result" SHALL be conditional as a `PATCH` is (`specs/services/api-conventions` "Changes made on what was read"), on the `ETag` of the result that the candidate read to choose. Where that result holds other outcomes by then, as once a rescoring has ended or a mark has changed, the choice SHALL stay open.

#### Scenario: Score corrected since it was read
- **WHEN** a candidate reads 0 of 3 at the end of an attempt, a rescoring with a corrected answer key gives them a point, and they then cancel the result as they read it
- **THEN** the cancel is refused with 412 and the code `precondition_failed`, and the candidate reads 1 of 3, on which they still keep or cancel it

### Requirement: Access code while the choice is open
While a choice of "Cancelling a result" is open, an access code of the entry SHALL be accepted, SHALL leave the entry's state as it is, and SHALL return an entry token that makes the choice.

#### Scenario: Choice made in another browser
- **WHEN** a candidate whose only attempt, of an attempt limit of 1, ends at 10:20 closes the end page without choosing, and enters the access code in another browser at 10:30, before the close at 12:00
- **THEN** the candidate reads the outcomes with the choice to keep or cancel them, and the entry is still `completed`

### Requirement: Choice of a result is final
A choice to keep or cancel a result SHALL NOT change, but as "Cancelled result kept after all" says: the same choice repeated SHALL have the effect of one, the other choice SHALL be refused with 409 and the code `result_chosen`, also after the close, and a first choice after the close with 409 and the code `choice_closed`. While the examination is rescored, or its cohort scores are computed, a choice SHALL be refused with 409 and the code `rescoring_in_progress` or `cohort_scoring_in_progress`.

#### Scenario: Choice repeated and changed
- **WHEN** a candidate cancels a result, the request is repeated, and the candidate then keeps it
- **THEN** the result is cancelled once, and the keeping is refused with 409 and the code `result_chosen`

#### Scenario: Cancel after a kept result is released
- **WHEN** a candidate of an examination whose results are released `at_completion` keeps the result, the entry is released, and the candidate then cancels it
- **THEN** the cancel is refused with 409 and the code `result_chosen`, and the result stays released

#### Scenario: Choice while a rescoring goes on
- **WHEN** a candidate asks to cancel a result before a rescoring of the examination with a corrected answer key has ended
- **THEN** the choice is refused with 409 and the code `rescoring_in_progress`, and is still open once the rescoring has ended

#### Scenario: Choice while cohort scores are computed
- **WHEN** a candidate asks to keep a cancelled result that a corrected answer key changed, while the cohort scores of the closed examination are computed again
- **THEN** the choice is refused with 409 and the code `cohort_scoring_in_progress`

### Requirement: Cancelled result
A cancelled result SHALL NOT be released, SHALL keep its outcomes with the status `cancelled` for staff, and SHALL be left out of `specs/platform/ranks` "Rank", of the values of `specs/platform/score-board`, and of `specs/platform/cohort-scoring`. Its candidate SHALL be told, with the access code, that the result was cancelled, and SHALL read no outcome of it.

#### Scenario: Result cancelled at the end
- **WHEN** a candidate of the reference simulation of TOEFL iBT reads `READING` 4.5 and `LISTENING` 5.0 at the end of the attempt, and cancels the result
- **THEN** an administrator reads the result with the status `cancelled` and those outcomes, and the candidate who enters the access code after the close is told that the result was cancelled and reads no outcome

#### Scenario: Second result cancelled
- **WHEN** a candidate whose first result was kept and released cancels that of a second attempt, and asks for their results and to review each attempt
- **THEN** the results hold the first alone, which they review, and the review of the second is refused with 404

### Requirement: Cancelled result kept after all
While a cancelled result holds another value of a score (`specs/platform/rescoring` "What a rescoring changed") than it was cancelled on, its candidate SHALL be able to keep it, or cancel it again, also after the close or a release. Otherwise it SHALL stay cancelled. With no attempt left to start, an access code SHALL return an entry token that makes the choice. A kept one SHALL count as any other, and SHALL be released at once where results are released `at_completion`.

#### Scenario: Cancelled on a score that a wrong key gave
- **WHEN** a candidate cancels a result of 0 of 3 in an examination whose results are released `at_completion`, a rescoring after the close gives them a point, and they enter their access code and keep the result
- **THEN** they read 1 of 3 before they choose, and the entry is then released and has a rank

#### Scenario: Cancelled again
- **WHEN** they cancel it again instead, and then ask to keep it
- **THEN** the keeping is refused with 409 and the code `result_chosen`, until a further rescoring changes the score again

#### Scenario: Kept after the others are released
- **WHEN** the results of an examination with a cohort score are released, a rescoring then changes a cancelled one, and its candidate keeps it
- **THEN** it gains its cohort score by the scale that stands, no other result changes, and it is the one result to release

#### Scenario: Attempt left after a cancelled result
- **WHEN** a rescoring changes a score of a result that a candidate cancelled, who has made one of 2 attempts, and they enter their access code before the close
- **THEN** they wait to be admitted to the second attempt

#### Scenario: Cancelled on a score that is awaited again
- **WHEN** a rescoring has the `READING` of 5 on which a candidate cancelled a result awaited again, which counts as 0 until then
- **THEN** the result is cancelled, and is not offered to be kept

#### Scenario: Rescoring that leaves a cancelled result alone
- **WHEN** a rescoring gives another candidate a point, and the candidate of a cancelled result asks to keep it
- **THEN** the keeping is refused with 409 and the code `result_chosen`
