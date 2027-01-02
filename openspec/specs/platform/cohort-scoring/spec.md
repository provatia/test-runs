# platform/cohort-scoring Specification

## Purpose

Defines the scores the assessment platform computes over the attempts of an examination once it is closed, or, for an ability, as each attempt is completed where results are released then, from the settings the examination states: a standardised score and an ability from a two-parameter logistic model, each written to the kernel as an external score before the results are released.

## Requirements

### Requirement: Cohort scoring settings
An examination MAY state as `cohort_scores` cohort scores, as many as its test declares outcomes `externalMachine`, each of which SHALL have its `method`, `standardised` or `irt_2pl`, the `mean` and `standard_deviation` of its scale, each of at most 2 decimals and the second greater than 0, and its `target`: a test outcome that the test version declares `externalMachine`, of single cardinality and base type `float`, which no other of its cohort scores targets.

#### Scenario: Standardised score of a subtest
- **WHEN** an administrator states a cohort score `standardised` from `PU_RAW` with the mean 500 and the standard deviation 100, written to the test outcome `PU_STD`, which the test declares `externalMachine`
- **THEN** the examination is returned with that cohort score

#### Scenario: Scale of three decimals
- **WHEN** an administrator states a cohort score with the standard deviation 68.625
- **THEN** the assessment platform refuses with 422, naming its `standard_deviation`

#### Scenario: Two scores of one outcome
- **WHEN** an administrator states two cohort scores, from `PU_RAW` and from `PPU_RAW`, both written to `PU_STD`
- **THEN** the assessment platform refuses with 422, naming the `target` of the second

#### Scenario: Target that is not externally scored
- **WHEN** an administrator states a cohort score written to the test outcome `SCORE`, which outcome processing sets
- **THEN** the assessment platform refuses with 422, naming `/cohort_scores/0/target`

### Requirement: Cohort scores that a request leaves out
An examination created without `cohort_scores` SHALL hold those that the template of its test states (`specs/platform/test-templates` "Cohort scores of a template"), and none where its test was not made from a template.

#### Scenario: Examination of an imported test
- **WHEN** a coordinator creates an examination of an imported test without `cohort_scores`
- **THEN** the examination is returned with none

### Requirement: Target that entries hold a score of
A change that makes a test outcome the `target` of a cohort score SHALL remove the score from elsewhere that an entry of the examination holds of it (`specs/platform/entries` "Score from elsewhere"), with one `outcome.remove` in the audit trail for each such entry, so that nothing but the cohort score is written to the outcome.

#### Scenario: Cohort score of an outcome given before
- **WHEN** an entry holds 600 for `PK_STD`, its attempt is completed, and an administrator adds a cohort score written to `PK_STD`
- **THEN** the entry holds no score, the audit trail holds one `outcome.remove` that names it, and once the examination is closed its result is final with the `PK_STD` computed

### Requirement: Cohort score taken out
Once an attempt of an examination has started, a change of its `cohort_scores` that leaves out the `target` of one it states SHALL be refused with 409 and the code `attempt_started`: a result may hold that score already, and would be released with it.

#### Scenario: Score taken out after it was computed
- **WHEN** the cohort score of a closed examination is computed, and an administrator changes its `cohort_scores` to none
- **THEN** the assessment platform refuses with 409 and the code `attempt_started`, and each result keeps its score

### Requirement: Sources of a cohort score
A `standardised` cohort score SHALL name as `source` a test outcome of single cardinality and base type `integer` or `float`. An `irt_2pl` one SHALL name as `discrimination` and `difficulty` the identifiers of the two item outcome variables whose default values carry each item's parameters. Either MAY name as `items_of` a test part or section, which bounds the attempts it covers and the items an ability uses, the whole test otherwise.

#### Scenario: Ability over one subject
- **WHEN** an administrator states an `irt_2pl` cohort score with the `discrimination` `IRT_A`, the `difficulty` `IRT_B`, and `items_of` the test part `math`
- **THEN** the examination is returned with that cohort score

#### Scenario: Part the test does not hold
- **WHEN** an administrator states an `irt_2pl` cohort score with `items_of` `physics`, and the test holds no test part or section `physics`
- **THEN** the assessment platform refuses with 422, naming `/cohort_scores/0/items_of`

### Requirement: Test outcomes scored outside the kernel
The assessment platform SHALL refuse to publish an examination whose test declares a test outcome `human` that none of its cohort scores targets, and any change of `cohort_scores` that would leave one so, with 422 naming the outcome, since nothing else would score it. An outcome `externalMachine` SHALL be accepted where staff give it as a score from elsewhere (`specs/platform/access` "What a test needs of each candidate"), or the CAT engine of an adaptive section can set it.

#### Scenario: Test outcome no cohort score targets
- **WHEN** an administrator publishes an examination whose test declares the test outcomes `PU_STD` and `PK_STD` `externalMachine`, each a single number, and whose one cohort score targets `PU_STD`
- **THEN** the examination is published, and needs the score `PK_STD` of each candidate

#### Scenario: Test outcome of several numbers
- **WHEN** an administrator publishes an examination without cohort scores, whose test declares the test outcome `BANDS` `externalMachine`, a list of numbers
- **THEN** the assessment platform refuses with 422, naming `BANDS`, and the examination is still a draft

#### Scenario: Ability a CAT engine reports
- **WHEN** an administrator publishes an examination without cohort scores, whose test has an adaptive section and declares the test outcome `THETA` `externalMachine`
- **THEN** the examination is published

#### Scenario: Human outcome of an adaptive test
- **WHEN** an administrator publishes an examination whose test has an adaptive section and declares the test outcome `INTERVIEW` `human`
- **THEN** the assessment platform refuses with 422, naming `INTERVIEW`

### Requirement: Attempts a cohort score covers
A cohort score SHALL be computed over, and written to, every completed attempt of the examination that is not cancelled (`specs/platform/results-release` "Cancelling a result"), whose entry is not withdrawn, and, where the score names `items_of`, that was given a question of it, opened or not; it SHALL write NULL to each other such attempt, so that its result does not await the score. A terminated attempt SHALL be written its score too, and shape no scale ("Standardised score").

#### Scenario: Subject not taken
- **WHEN** a cohort score written to the test outcome `PHYS_STD` names `items_of` the test part `physics`, and 40 of 100 completed attempts were given that test part, whose pre-condition did not hold for the others
- **THEN** the score is computed over the 40 attempts and written to them, and the other 60 are written NULL and are final

#### Scenario: Subject nobody chose
- **WHEN** a cohort score names `items_of` the test part `physics`, which none of 100 completed attempts was given
- **THEN** the computation is not refused, and the score is written NULL to all 100, which are final

#### Scenario: Subject chosen and never opened
- **WHEN** an attempt was given the test part `physics` and ended in the part before it
- **THEN** a cohort score of `physics` covers the attempt, and an ability counts each question of `physics` as not correct

#### Scenario: Cancelled attempt left out
- **WHEN** an examination of 30 completed attempts has one whose candidate cancelled the result
- **THEN** each cohort score is computed over the 29 others and written to them alone

### Requirement: Cohort scores after a withdrawal
A withdrawal, a reinstatement, or the erasure of a candidate after the close SHALL leave the cohort scores written before as they are until they are computed again. It SHALL make a computation due only where none has written the scores yet, as when the entry that is gone was the last that awaited a mark, or where a result of the reinstated entry awaits one.

#### Scenario: Entry withdrawn after the computation
- **WHEN** an entry of an examination whose `standardised` cohort scores were computed over 3 entries is withdrawn, and a staff member asks for them to be computed again an hour later
- **THEN** no score changes in that hour, and the scores of the other two are then computed over those two, while the withdrawn one's stays as it was

#### Scenario: Last essay of a withdrawn entry
- **WHEN** an examination closes while the essay of one entry alone awaits a mark, and that entry is withdrawn
- **THEN** within 60 seconds the cohort scores of the others are written, and their results can be released

#### Scenario: Reinstated after a computation without it
- **WHEN** an entry withdrawn before the cohort scores were first computed is reinstated after
- **THEN** within 60 seconds the scores are computed over every entry, that one included, and only then can its result be released

### Requirement: Cohort scores after a termination is lifted
Lifting a termination (`specs/platform/invigilation` "Lifting a termination") SHALL have the cohort scores computed again over every entry while no result of the examination is released. Once one is, the scale SHALL stay as it stands, and so SHALL every score.

#### Scenario: Termination lifted before and after the release
- **WHEN** a `standardised` cohort score with the mean 500 and the standard deviation 100 is computed over three entries whose source is 2, 1, and 0, the last of them terminated, and its termination is lifted
- **THEN** the three are written 622.47, 500.00, and 377.53 where no result was released, and keep 600.00, 400.00, and 200.00 where the results were

### Requirement: Standardised score
A `standardised` cohort score SHALL write to each attempt the mean of the scale plus its standard deviation times the attempt's source outcome less the mean of the source outcome over the cohort, divided by the cohort's standard deviation, which divides by the number in the cohort, rounded to 2 decimals with halves away from zero. The cohort SHALL be the last completed attempt of each entry among those the score covers, unless staff terminated it.

#### Scenario: Four attempts on the scale of 500 and 100
- **WHEN** a `standardised` cohort score from `PU_RAW` with the mean 500 and the standard deviation 100 is computed over 4 attempts whose `PU_RAW` is 10, 20, 30, and 40
- **THEN** the attempts are written 365.84, 455.28, 544.72, and 634.16

#### Scenario: Entry of two attempts counted once
- **WHEN** that cohort score is computed over three entries, the first with two completed attempts whose `PU_RAW` is 10 and then 20, and the others with one each of 30 and 40
- **THEN** the cohort is 20, 30, and 40, and the four attempts are written 255.05, 377.53, 500.00, and 622.47

#### Scenario: Terminated attempt outside the scale
- **WHEN** a `standardised` cohort score with the mean 500 and the standard deviation 100 is computed over four entries whose source is 8, 6, 4, and 0, and an invigilator terminated the attempt of the last
- **THEN** the first three are written 622.47, 500.00, and 377.53, as without the last, and the last is written 132.58

### Requirement: Cohort without variance
Where the source of a `standardised` cohort score is equal throughout its cohort, a cohort of one included, each attempt SHALL be written the mean of the scale.

#### Scenario: Every candidate with the same raw score
- **WHEN** a `standardised` cohort score from `PU_RAW` with the mean 500 and the standard deviation 100 is computed over 30 attempts whose `PU_RAW` is 20 in each, or over the one attempt of an examination taken by one candidate
- **THEN** each attempt is written 500.00, and its result can be released

### Requirement: Ability from a two-parameter logistic model
An `irt_2pl` cohort score SHALL write to each attempt the mean of the scale plus its standard deviation times the ability θ, rounded to 2 decimals with halves away from zero. θ SHALL be the value from −4 to 4, rounded to 4 decimals before it is scaled, that makes greatest the standard normal density at θ times, for each item of "Items of an ability", 1 / (1 + e^(−a(θ − b))) where the item counts as correct, and 1 less that value where it does not.

#### Scenario: Two of three items correct
- **WHEN** an `irt_2pl` cohort score with the mean 500 and the standard deviation 100 uses three items whose discrimination and difficulty are 1.0 and −1, 1.5 and 0, and 0.8 and 1, and an attempt answers the first two correctly and the third wrongly
- **THEN** the attempt is written 541.29

#### Scenario: Every item correct
- **WHEN** an `irt_2pl` cohort score with the mean 500 and the standard deviation 100 uses three items whose discrimination is 1 and difficulty 0, and an attempt answers all three correctly
- **THEN** θ is 0.8797, a finite value, and the attempt is written 587.97

### Requirement: Scores as decimals
Cohort scoring SHALL take a source outcome, an item's `SCORE`, and the value it rounds to 2 decimals as the decimal they stand for, so that no error of floating-point arithmetic parts two equal raw scores or moves a half: it SHALL round the first two to 8 decimals, and the last times 100 to 8 decimals, before it uses them.

#### Scenario: Half of a hundredth
- **WHEN** an `irt_2pl` cohort score with the mean 500 and the standard deviation 50 writes the ability 0.2409, whose value on the scale is 512.045
- **THEN** the attempt is written 512.05

#### Scenario: One raw score computed in two ways
- **WHEN** a `standardised` cohort score with the mean 500 is computed over two attempts whose source holds the same score as 4.2 and as 4.199999999999999
- **THEN** both attempts are written 500.00

#### Scenario: Greatest score that a sum falls short of
- **WHEN** an item of an `irt_2pl` cohort score, whose normal maximum is 1, adds 0.1 for each of ten gaps and makes a sum below 0.95 nothing, and the sum of ten is held by floating-point arithmetic as 0.9999999999999999
- **THEN** the item counts as correct

### Requirement: Items of an ability
An ability SHALL be estimated from the items of the test, or of its `items_of`, that the attempt was given, each with the default values of the outcome variables that the settings name as its discrimination a and its difficulty b. An item that declares neither, such as one of instructions, SHALL be none of them, nor one that a rule passed over, a selection left out, an adaptive section never chose, or a rescoring annulled. An attempt left without an item SHALL be written NULL.

#### Scenario: Items of one test part
- **WHEN** an `irt_2pl` cohort score names the test part `math`, and an attempt was given 25 items of `math` and 30 of `reading`
- **THEN** its ability is estimated from the 25 items of `math` alone

#### Scenario: Question passed over
- **WHEN** an `irt_2pl` cohort score with the mean 500 and the standard deviation 100 uses three items whose discrimination and difficulty are 1.0 and −1, 1.5 and 0, and 0.8 and 1, and an attempt answers the first correctly, is led past the second by a branch rule, and answers the third wrongly
- **THEN** the attempt is written 501.57, from the first and the third

#### Scenario: Annulled question
- **WHEN** two candidates have the ability 0.4129 from three questions whose discrimination and difficulty are 1.0 and −1, 1.5 and 0, and 0.8 and 1, both having answered the first two correctly, and the third, which one answered wrongly and the other never opened, is annulled (`specs/kernel/results` "Annulling an item")
- **THEN** both have the ability 0.6010, from the first two, though the annulled question gives each its points

#### Scenario: Every question annulled
- **WHEN** the one question of an attempt that an ability rests on is annulled
- **THEN** the attempt is written NULL, and its result is final

#### Scenario: Question drawn twice
- **WHEN** an `irt_2pl` cohort score with the mean 500 and the standard deviation 100 names a section that drew the same question twice, whose discrimination is 1 and whose difficulty is 0, and an attempt answers it correctly the first time and wrongly the second
- **THEN** the attempt is written 500, from both answers

### Requirement: Right answers of an ability
An item of an ability SHALL count as correct when its `SCORE` is the normal maximum of the version that scored it, as `specs/platform/results-release` "Counting right answers" has it, and as not correct otherwise.

#### Scenario: Right answer worth 4 points
- **WHEN** an item of an ability gives 4 points for the right answer and 0 for another, and its `SCORE` declares the normal maximum 4
- **THEN** it counts as correct for a candidate with 4 points

### Requirement: Questions that fit an ability
An ability SHALL rest on right and wrong answers alone. The assessment platform SHALL refuse with 422 a publication, a change of the cohort scores of a published examination, and a rescoring by which an item of an ability would give either parameter no number, have a discrimination not above 0, declare no normal maximum of its `SCORE` above 0, or score in part (`specs/qti/content-inspection` "Scores in part"), naming the item, or by which the ability would have none.

#### Scenario: Question worth a part of its points
- **WHEN** an administrator publishes an examination with an `irt_2pl` cohort score, one of whose questions gives 1 of its 2 points for an answer
- **THEN** the assessment platform refuses with 422, naming `/cohort_scores/0` and the question, and the examination is still a draft

#### Scenario: Question without its difficulty
- **WHEN** the question `q12` of that examination declares the discrimination, and its difficulty has no default value
- **THEN** the publication is refused with 422, naming `q12`

#### Scenario: Test without a question of an ability
- **WHEN** no question of the test declares the outcome variables that the cohort score names
- **THEN** the publication is refused with 422, naming `/cohort_scores/0`

#### Scenario: Ability stated after the publication
- **WHEN** an administrator gives a published examination such a cohort score
- **THEN** the change is refused with 422, naming `/cohort_scores/0`, and the examination keeps those it had

#### Scenario: Corrected version that fits no ability
- **WHEN** an administrator rescores an examination with a version of a question whose discrimination is −1
- **THEN** the rescoring is refused with 422, naming `/version`, and no score changes

### Requirement: Questions left without an answer
A question given (`specs/kernel/results` "Items never opened") and not answered SHALL count as not correct in an ability, opened or not. QTI holds both alike, the response NULL "either because they have not attempted the item at all or because they have attempted it and chosen not to provide a response" (information model, section 2.2.2.2). The owner of TKA estimates an ability from "keseluruhan jawaban", all the answers, and says nothing of a question without one.

#### Scenario: Item presented and not answered
- **WHEN** an attempt presented the item `q4` of an `irt_2pl` score and left it unanswered
- **THEN** `q4` counts as not correct in the attempt's ability

#### Scenario: One right answer, and the others never opened
- **WHEN** an `irt_2pl` cohort score with the mean 500 and the standard deviation 100 uses three items whose discrimination and difficulty are 1.0 and −1, 1.5 and 0, and 0.8 and 1, and two attempts answer the first correctly, one of which opens the others and answers neither, and the other ends without opening them
- **THEN** both are written 461.40

### Requirement: When cohort scores are computed
The assessment platform SHALL compute every cohort score of an examination within 60 seconds after the latest of its close, the moment it knows the end of every attempt the close ended, and the moment none that the scores cover awaits a mark, and again as soon after a rescoring ends, the kernel holds a score staff correct or give, or another attempt ends ("Scale of the first release"). One due while no instance ran SHALL be made within 60 seconds of a start, those of one examination singly.

#### Scenario: Examination closed with every result machine scored
- **WHEN** an examination with one `standardised` cohort score and 200 completed attempts, all machine scored, closes at 12:00:00
- **THEN** by 12:01:00 each of the 200 results has its cohort score and the status `final`, and its entries can be released

#### Scenario: End known after the close
- **WHEN** an examination with a cohort score closes at 12:00:00 while one of its 3 attempts is in progress, and the assessment platform learns at 12:02:00 that the close ended it
- **THEN** until 12:02:00 no cohort score is written and no entry can be released, and by 12:03:00 each of the 3 results has its score, computed over all of them

#### Scenario: Essays marked after the close
- **WHEN** an examination with a cohort score closes at 12:00 while 3 essays await a mark, and the last is marked at 15:00
- **THEN** no cohort score is written before 15:00, and every one is written by 15:01

#### Scenario: Computed again by a rescoring
- **WHEN** an examination whose cohort scores were written is rescored with version 2 of the item `q7`, and the rescoring changes the `PU_RAW` of 12 attempts
- **THEN** within 60 seconds after the rescoring ends every attempt's `PU_STD` is computed again over the new values, and the candidate of a released entry reads the new one

### Requirement: Cohort scores that count no more
From the moment a computation is due until one has written the scores, also while it waits for a mark or was refused, no cohort score of the results it covers SHALL count. Until then each completed one SHALL have the status `awaiting_cohort_scores`, unless it is cancelled or awaits another score, SHALL hold every score but these and what the test makes of them, and SHALL be neither released, ranked, nor reported. An ability of "Abilities at completion" awaits its own attempt alone.

#### Scenario: Mark let go after the computation
- **WHEN** the cohort scores of the three attempts of a closed examination are computed, a rescoring with a version of its essay that is worth 4 points and no more 5 has their marks given again, and two of the three are
- **THEN** the third result has the status `awaiting_marking` and the two others `awaiting_cohort_scores`, none holds a cohort score, has a rank, or can be released, and the examination names no last computation, until the third essay is marked too and, within 60 seconds, all three are `final` with a score computed over the three

#### Scenario: Interview of one candidate put right
- **WHEN** two candidates of a closed examination have 600 and 400 as the cohort score of a total that counts an interview, the second is given 550 for the interview in place of 400, and a staff member reads the results and the count of the release before the kernel has taken it
- **THEN** neither result has a cohort score or a rank or can be released, the first with the status `awaiting_cohort_scores` and the second with `awaiting_outcome`, and within 60 seconds after the kernel has taken the 550, the first holds 400 and the second 600

#### Scenario: Total beside a cohort score that is due
- **WHEN** two candidates of a closed examination have 600 and 400 as the cohort score of a total that counts an interview, that of the second is taken back, and that of the first is put right from 400 to 350
- **THEN** the first, with the status `awaiting_cohort_scores`, holds the interview of 350 and the total with it, in the result and in the export, and neither a cohort score nor the outcome that the test makes of it

#### Scenario: Released results that await a score again
- **WHEN** an administrator has released the results of the first of these examinations, whose candidates read the cohort score and receive score reports, before the rescoring
- **THEN** within 60 seconds after it the three reports are withdrawn, and each candidate reads no score but that it is still to come, and once the essay is marked again, the new score and a new report

### Requirement: Score computed from what the result holds
The kernel SHALL be sent a cohort score for the revision of the result that it was computed from alone. One that reaches it after the result has changed, however late, SHALL change nothing, and the score SHALL be computed again.

#### Scenario: Score that reaches the kernel late
- **WHEN** the request that writes the cohort scores of a result is held on its way, their scale is corrected meanwhile, the next computation writes others, and the first request then reaches the kernel
- **THEN** it is refused, and the result holds the scores of the next computation

### Requirement: Scale of the first release
Once a result of an examination is released, the scale of its last computation SHALL stand. A change of an entry's scores, and its reinstatement, SHALL then have its own cohort scores alone computed again, by that scale, while those of the others stay as they are and count on. A rescoring and "Computing again on request" alone SHALL compute every score on a new scale.

#### Scenario: Interview put right after the release
- **WHEN** two released candidates of a closed examination have 600 and 400 as the cohort score of a total that counts an interview, and the second is given 430 for the interview in place of 400
- **THEN** within 60 seconds the second holds 545.45, as a total on the scale of the first computation gives, and a new score report, and the first holds 600 throughout, with the report that they had

#### Scenario: Score beyond the maximum of a scale that stands
- **WHEN** the interview given is 550, by which the cohort score would be 1127.27, above the maximum of 800 that its outcome declares
- **THEN** the second holds 800 and the first 600, the examination is returned with 1 candidate whose score lay beyond its bounds, and with none once the interview is put back to 400, by which the second holds 400 again

#### Scenario: Reinstated after a new scale
- **WHEN** of three released candidates with 0, 3, and 1 points the third is withdrawn, the cohort scores are computed again on request over the other two, and the third is reinstated
- **THEN** within 60 seconds the third holds 466.67, as the scale over the two gives, and these hold 400 and 600 throughout

#### Scenario: Reinstated without an interview
- **WHEN** a third candidate, withdrawn before the close, is reinstated after the release and was given no score for the interview
- **THEN** the examination is returned with `source_missing`, naming that attempt alone, the two others keep what they hold, and the third has a cohort score within 60 seconds after the interview is given

#### Scenario: New scale while one waits for an interview
- **WHEN** an administrator then asks for the cohort scores to be computed again while that third candidate has no interview, and rescores the examination with a corrected question that nobody answered
- **THEN** after each the two others hold what they held, with the reports that they had, and the examination is returned with `source_missing`, naming the attempt of the third alone

#### Scenario: Interview put right while the entry is withdrawn
- **WHEN** two released candidates of a closed examination have 600 and 400 as the cohort score of a total that counts an interview, the entry of the second is withdrawn, is then given 430 for the interview in place of 400, and is reinstated
- **THEN** within 60 seconds the second holds 545.45, and the first holds 600 throughout

#### Scenario: New scale on request
- **WHEN** an administrator then asks for the cohort scores of the first of these examinations to be computed again
- **THEN** both are computed over the two of them, and hold 600 and 400

### Requirement: New scale while a counted result lacks a score
While an entry, not withdrawn, that is released or holds a cohort score lacks the source of a `standardised` one, as once its interview is taken back, and the scale of the others stands, the assessment platform SHALL refuse a computation asked for, and a rescoring, with 409 and the code `source_missing`, naming its attempt: a scale without it would move their scores. A computation that finds such an entry all the same SHALL be refused, and made once the entry has its score or is withdrawn.

#### Scenario: Interview taken back after the release
- **WHEN** two released candidates of a closed examination have 600 and 400 as the cohort score of a total that counts an interview, that of the second is set to none, and an administrator asks for the cohort scores to be computed again, and rescores the examination with a corrected question that nobody answered
- **THEN** both are refused with 409 and the code `source_missing`, naming the attempt of the second, the first holds 600 throughout, with the report that they had, and once the interview is given again both are accepted, and the two hold 600 and 400

#### Scenario: Interview of a result held back is taken back
- **WHEN** an administrator releases the first of these candidates alone, the interview of the second is set to none, and the administrator asks for both again
- **THEN** both are refused as before, and the first holds 600 throughout

#### Scenario: Interview taken back while the scale is computed
- **WHEN** the interview of the second is set to none while a computation asked for is at work, and given again a day later
- **THEN** the computation is refused with `source_missing`, naming the attempt of the second, and neither holds another score than 600 and 400, which both hold within 60 seconds after the interview is given

### Requirement: Cohort scores of many attempts
A computation of cohort scores that takes longer than the 60 seconds of "When cohort scores are computed", as over the 50,000 attempts of a national examination, SHALL go on until every score is written, for 30 minutes at most, unless the database refuses what it writes: it then SHALL begin again. An instance that stops half-way SHALL leave it to another within 2 minutes. One such computation SHALL hold up no other work but the cohort scores of the other examinations of its organisation.

#### Scenario: Computation that takes minutes
- **WHEN** the cohort scores of an examination take 10 minutes to compute
- **THEN** one computation writes them all, and none begins again meanwhile

#### Scenario: Database that does not answer during a computation
- **WHEN** the cohort scores of an examination take 10 minutes to compute, and the database refuses connections for 10 seconds at a time while the results are read
- **THEN** the computation goes on, and writes them all
- **AND** where the database refuses them while the scores are written, a computation begins again with the first result, and every score is written once

#### Scenario: Mark during a computation that takes minutes
- **WHEN** an examiner of the same organisation marks a response of another examination 2 minutes after such a computation began, and the instance stops before it has given the kernel the score
- **THEN** another instance has given it within 60 seconds

### Requirement: Abilities at completion
In an examination whose results are released `at_completion`, whose cohort scores are thus `irt_2pl` (`specs/platform/results-release` "When results are released"), the assessment platform SHALL compute them for each attempt, in place of "When cohort scores are computed": within 10 seconds after the kernel records its completion and before its entry is released or its candidate chooses, or, where its result awaits a mark, within 10 seconds after the last mark.

#### Scenario: Ability at the end
- **WHEN** an examination whose results are released `at_completion` states one `irt_2pl` cohort score with the mean 500 and the standard deviation 100 over three items whose discrimination and difficulty are 1.0 and −1, 1.5 and 0, and 0.8 and 1, and a candidate who answered the first two correctly and the third wrongly ends the attempt at 10:15:00, while 30 others are in progress
- **THEN** by 10:15:10 the entry is released and its candidate reads 541.29, never the result without it, and the 30 others have no score

#### Scenario: Ability before the choice
- **WHEN** a candidate of such an examination, whose candidates may cancel a result, ends the attempt
- **THEN** the result that the candidate is asked to keep or cancel holds the ability, and is `final`

#### Scenario: Ability after a mark
- **WHEN** an attempt of that examination whose essay awaits a mark is completed at 10:15:00, and the essay is marked at 11:00:00
- **THEN** the entry is released at 10:15:00 without the ability, which its candidate reads from 11:00:10

### Requirement: Abilities after a changed score
In an examination that "Abilities at completion" covers, the assessment platform SHALL compute the abilities of an attempt again within 10 seconds after a correction or a rescoring changes its scores.

#### Scenario: Ability after a correction
- **WHEN** the mark of an essay, given at 11:00:00, by which a rule of the essay counts it as right from 3 of 5 points on, is corrected from 4 to 0 at 14:00:00, while the examination is open
- **THEN** from 14:00:10 the candidate reads the ability the corrected score gives

#### Scenario: Ability after a rescoring
- **WHEN** a rescoring makes wrong one of the two correct answers of a released attempt, while the examination is open
- **THEN** within 10 seconds of the change of its score the candidate reads the lower ability that the one correct answer gives

### Requirement: Written as external scores
The assessment platform SHALL write each cohort score to the kernel as the external score of its outcome, with the scorer identifier `cohort-scoring`, up to 100 of an attempt in one request, and SHALL write none that the attempt's result already holds, so that a computation repeated after one that ended half-way writes only what the first did not. The kernel SHALL then process the test's outcomes again (`specs/kernel/results` "External scoring").

#### Scenario: Kernel gone half-way
- **WHEN** the kernel stops answering after the cohort scores of 120 of 200 attempts are written, and the computation is made again once it answers
- **THEN** those of the 80 others are written, and the 120 results gain no further revision

#### Scenario: Several scores of an attempt
- **WHEN** an examination that states the cohort scores `PU_STD` and `PK_STD` is computed
- **THEN** each result gains one revision, which holds both

#### Scenario: Test outcome from a cohort score
- **WHEN** the test's outcome processing sets `TOTAL` to the sum of the cohort scores `PU_STD` and `PK_STD`, and an attempt is written 541.29 and 612.40
- **THEN** its result holds `TOTAL` 1153.69

### Requirement: Score beyond the bounds of its outcome
A value below the normal minimum that its outcome declares, or above the normal maximum, SHALL be written as that bound, since the outcome holds no other. With the last computation the assessment platform SHALL return how many candidates, none withdrawn, have a score written so, one computed since by its scale included ("Scale of the first release").

#### Scenario: Score beyond its declared maximum
- **WHEN** a `standardised` cohort score is written to an outcome declared with a maximum of 800, and one attempt's value is 812.45
- **THEN** that attempt is written 800 and each other its own value, every result can be released, and the examination is returned with 1 candidate whose score lay beyond its bounds

### Requirement: How many candidates a standardised score compares
A standardised score compares the candidates of its cohort alone, and says little among a few: of 25 candidates who all have 5 points but one with 6, that one has 989.90 on a scale of 500 and 100. The results of the candidate, the score report, and its lookup page SHALL say beside the score how many candidates its cohort has, and the assessment platform SHALL return it of each such score with the last computation, and with the outcomes that a candidate reads.

#### Scenario: Score among two
- **WHEN** two candidates of an examination have 6 and 7 points, and it releases a `standardised` cohort score on the scale of 500 and 100
- **THEN** the first reads "400 among 2 candidates", as does whoever reads the score report, and the examination is returned with 2 candidates for the score

#### Scenario: Score among two while that of the other is computed
- **WHEN** the interview of the second of two released candidates is put right, and the first reads their result, and every score report is checked, before the cohort score of the second is computed again
- **THEN** the first reads their score among 2 candidates as before, their report keeps its number, and the examination is returned with the scale of these 2, by whose mean and standard deviation the score is computed

### Requirement: Mean and deviation of the cohort
With the last computation, the assessment platform SHALL return of each `standardised` score, beside how many candidates it compares, the mean and the standard deviation of its source over them by which it was computed ("Standardised score"), so that anybody can compute the score of a candidate again from their source. Where the source is equal throughout the cohort ("Cohort without variance"), it SHALL return neither.

#### Scenario: Scores computed again by hand
- **WHEN** two candidates of an examination have 0 points and 1 point, and a `standardised` cohort score is computed over them
- **THEN** the examination is returned with 2 candidates for the score, the mean 0.5, and the standard deviation 0.5

### Requirement: Scales since the first release
With an examination that states cohort scores, the assessment platform SHALL return the scale by which its results were first released, or, before that, the last, and after it each other scale computed since, in order: when, who asked for it and why, where a request did ("Computing again on request"), and of each `standardised` score the candidates, the mean, and the standard deviation ("Mean and deviation of the cohort"). A computation that gives the scale that stood SHALL add none.

#### Scenario: Who moved the scale after the release
- **WHEN** the interview of one of two released candidates is given anew, which changes their own cohort score alone, and an administrator then asks for the cohort scores to be computed again, with the reason "The interview was typed wrong"
- **THEN** the examination is returned with two scales, that of the first release without a person, and the new one with the administrator, the reason, its other mean, and its other standard deviation

#### Scenario: First release while a scale is computed
- **WHEN** an administrator releases the results of a closed examination, none of which is released, while its cohort scores are computed on a new scale, and again once that has ended
- **THEN** the first releases nobody, the second everybody, and the examination is returned with the new scale alone

#### Scenario: Refused before the scale
- **WHEN** an administrator asks for the cohort scores to be computed, which is refused with `source_missing`, and another then rescores the examination with a version of its test that counts the missing score no more
- **THEN** the examination is returned with the scale of the computation after the rescoring, without a person

### Requirement: Reason of a new scale
A request to compute cohort scores again MAY state its `reason`, of 1 to 500 characters, and SHALL be refused with 422 without one once a result of the examination is released.

#### Scenario: New scale without a reason
- **WHEN** an administrator asks without a reason for the cohort scores of a closed examination to be computed again, both of whose results are released
- **THEN** the assessment platform refuses with 422, naming `/reason`, and no score is computed

### Requirement: Computing again on request
A request with `results:write` SHALL compute the cohort scores of a closed examination again. It SHALL be refused with 409 and the code `examination_not_closed` before the close, `no_cohort_scores` where the examination states none, `cohort_scoring_in_progress` while a computation of the examination runs, and `result_not_final`, naming the attempts, while an attempt the scores cover awaits a mark; and as "New scale while a counted result lacks a score" says.

#### Scenario: Computed again after a correction of the settings
- **WHEN** an administrator changes the mean of a closed examination's cohort score from 500 to 50, before its first release, and asks for the cohort scores to be computed again
- **THEN** every attempt's score is written on the new scale

#### Scenario: Nothing to compute
- **WHEN** an administrator asks for the cohort scores of an open examination to be computed, and for those of a closed one that states none
- **THEN** the assessment platform refuses both with 409, the first with `examination_not_closed` and the second with `no_cohort_scores`

#### Scenario: Results awaiting marks
- **WHEN** an administrator asks for the cohort scores of a closed examination to be computed while 2 essays await a mark
- **THEN** the assessment platform refuses with 409 and the code `result_not_final`, naming the 2 attempts, and writes no score

### Requirement: Refused computation
A refused computation SHALL write no score, and SHALL be refused with `no_completed_attempts` where a score of the whole test covers no attempt and with `source_missing`, naming the attempt, where a `standardised` score's source is NULL or rests on a score still awaited. Once a result is released, a computation SHALL leave out each entry with such an attempt that is not released and holds no cohort score, which waits alone ("Scale of the first release"), unless it would leave out every one.

#### Scenario: Examination no one took
- **WHEN** an examination with a cohort score closes with no completed attempt
- **THEN** the computation is refused with `no_completed_attempts`, and no result changes

#### Scenario: Interview of one candidate not given yet
- **WHEN** an examination of two candidates closes whose `standardised` cohort score has the source `TOTAL`, which adds an interview, given for the first of them alone, and the second interview is given a week later
- **THEN** the computation is refused with `source_missing`, naming the attempt of the second, and neither result can be released, until both hold a cohort score within 60 seconds of the second interview

### Requirement: Refused cohort scores in the list
With each examination it lists, and with one read alone, the assessment platform SHALL return to a request with `results:read` the code of its last cohort score computation, or of one entry's, where that was refused ("Last computation reported").

#### Scenario: Cohort scores refused
- **WHEN** an administrator lists the examinations, one of which is closed with a last cohort score computation refused with `source_missing`
- **THEN** that examination is returned with `source_missing`, and the others with no code

### Requirement: Last computation reported
The assessment platform SHALL return, with an examination that states cohort scores, to a request with `results:read`, whether a computation is due or at work, and otherwise, unless they wait for one ("Cohort scores that count no more"), when the last ended, and, if it was refused, the code and what the refusal names. Of an entry that it left out, or whose own was refused since ("Scale of the first release"), it SHALL return these apart from that, until the entry waits no more.

#### Scenario: Refusal read by staff
- **WHEN** an administrator reads an examination whose last computation, ended at 12:00:40, was refused with `source_missing`, naming one attempt
- **THEN** the examination is returned with that time, `source_missing`, and the attempt

#### Scenario: Refusal overtaken
- **WHEN** a released candidate's interview is set to none, and before the computation that this makes due has ended, the interview is given again or the entry withdrawn
- **THEN** once no computation is due, the examination is returned with no refusal
