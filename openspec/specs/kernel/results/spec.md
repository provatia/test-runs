# kernel/results Specification

## Purpose

Defines the record of an attempt's outcomes: how it is produced, how external scores and rescoring add to it, how every change is kept as a revision, and how it is retrieved.

## Requirements

### Requirement: Result of a completed attempt
When an attempt is completed, the kernel SHALL produce a result containing the test outcome variables, including any returned by CAT engines, and, for each item presented, the item version delivered and the version whose processing gave its outcomes, its outcome variables, template variable values, the candidate's responses and comment, the number of attempts at the item (`numAttempts`), and the duration.

#### Scenario: Attempt completed
- **WHEN** an attempt is completed
- **THEN** a result exists for it containing the test outcomes and the outcomes and responses of every item presented

#### Scenario: Templated item
- **WHEN** an attempt containing a templated item is completed
- **THEN** the item's result includes the template variable values that candidate received

#### Scenario: File response
- **WHEN** an attempt containing a candidate file is completed
- **THEN** the item's result references the file, and a client can retrieve it

### Requirement: Moment an attempt completed
The result of an attempt and its `attempt.completed` event SHALL give the moment the attempt completed: that of the request that ended it, or, where the end of its time or of its delivery did, that end, however late the kernel comes to it.

#### Scenario: Time and end that the kernel came to late
- **WHEN** a delivery ends 15 minutes after an attempt of a test of 10 minutes started, a second attempt started 8 minutes after the first, and the kernel, which serves all along, comes to both only 30 minutes after the first started
- **THEN** the result and the event of the first say that it completed 10 minutes after it started, and those of the second at the delivery's end

### Requirement: Items never opened
Beside the items presented, the result SHALL hold, by its key, the outcome variables of each item the attempt was given ("Answers of an attempt") and its candidate never opened, as its processing leaves them without a response, so that a client counts every item given from one result. They SHALL be left out where a client lists results without their items.

#### Scenario: Time that runs out at the first question
- **WHEN** an attempt of three questions, whose third declares the outcome `DIFFICULTY` with the default value 1.5, and of a test part whose pre-condition does not hold ends while its candidate is at the first
- **THEN** the result lists the first question as presented, holds the outcomes of the second and the third as never opened, the third's with `SCORE` 0 and `DIFFICULTY` 1.5, and names nothing of that test part

#### Scenario: Question never opened that is rescored
- **WHEN** the delivery is rescored with a version of that third question whose `DIFFICULTY` has the default value 0.5
- **THEN** the result gains a revision in which its `DIFFICULTY` is 0.5

#### Scenario: Question never opened that is annulled
- **WHEN** an item worth 5 points, which the candidate of a completed attempt was given and never opened, is annulled
- **THEN** its `SCORE` is 5 among the items never opened

### Requirement: Result status
A result SHALL have the status `pending_external_scoring` while any externally scored outcome of any item, or of the test, awaits its external score, or processing of one has stopped ("Processing that stopped"), or an outcome of the test rests on an answer that could not be read (`specs/kernel/attempts` "Score of an item that could not be read"), and the status `final` otherwise. Its status and revisions change as shown, with the event each change records:

```mermaid
stateDiagram-v2
  [*] --> pending_external_scoring: attempt completed with an external score missing, processing stopped, or an answer unread, result.created
  [*] --> final: attempt completed with every outcome set, result.created and result.finalized
  pending_external_scoring --> pending_external_scoring: score accepted or last report answered with another score still missing, or rescored, result.revised
  pending_external_scoring --> final: last missing score accepted or answered by a CAT engine, or last processing that stopped or unread answer settled by a rescoring, result.finalized
  final --> final: score corrected, last report answered, or rescored, result.revised
  final --> pending_external_scoring: rescored with a version whose processing stops or whose range lets an external score go, or a score given in the place of one of several a CAT engine reported, result.revised
```

#### Scenario: Test with an essay item
- **WHEN** an attempt containing an externally scored extended text item is completed
- **THEN** the result has the status `pending_external_scoring`

#### Scenario: Fully machine-scored test
- **WHEN** an attempt containing only machine-scored items is completed
- **THEN** the result has the status `final`

#### Scenario: Test outcome scored outside the kernel
- **WHEN** an attempt of a test that declares the test outcome `PU_STD` `externalMachine`, and whose items are all machine scored, is completed
- **THEN** the result has the status `pending_external_scoring` until a score for `PU_STD` is accepted

### Requirement: Outcomes not yet settled
A result SHALL name the test outcomes whose value rests on a score still awaited (`specs/qti/test-processing` "Outcomes that rest on an awaited score" and "Outcomes that rest on processing that stopped"), so that a client tells a total that counts an unscored essay as 0 from one that stands.

#### Scenario: Total of two awaited scores
- **WHEN** an attempt is completed of a test whose `PU_STD` and `PK_STD` are scored outside the kernel and whose `TOTAL` is their sum
- **THEN** the result names the three as not settled, and none once both scores are accepted

### Requirement: Scores an item awaits
A result SHALL name, of each item, the outcomes declared externally scored that await their score, and those whose value rests on one (`specs/qti/item-processing` "Outcomes of an item that rest on an awaited score") or on processing that stopped, so that a client tells an essay nobody has marked from one that was given 0.

#### Scenario: Essay not yet marked
- **WHEN** an attempt of an essay and a choice question is completed
- **THEN** the result names `SCORE` as awaited by the essay, and nothing as awaited by the choice question

#### Scenario: Essay given 0
- **WHEN** a scorer gives that essay the score 0
- **THEN** the current revision names nothing as awaited by the essay, and the first still names `SCORE`

#### Scenario: Essay scored by two criteria
- **WHEN** the `SCORE` of an essay is the sum of `CONTENT` and `LANGUAGE`, which a person gives, and a scorer gives `CONTENT` and then `LANGUAGE`
- **THEN** the result names `SCORE` as resting on an awaited score before the first and between the two, and not after them

### Requirement: Processing that stopped
Where the template or response processing of an item presented, or the test's outcome processing, stopped at the bound on its work (`specs/qti/item-processing` "Stopped processing is said"), the result SHALL name which of the item's processing stopped, or say that the test's did, since its outcomes are then no score of the responses. Rescoring the delivery with a version of the item whose processing ends, or annulling the item, SHALL score it.

#### Scenario: Item whose processing stopped
- **WHEN** a candidate answers right an item whose response processing scores the answer and then repeats a text past the bound on its work, and completes the attempt
- **THEN** the result has the status `pending_external_scoring` and names the item's response processing as stopped, and the item's `SCORE` is the 0 it was initialised with

#### Scenario: Item scored by a version whose processing ends
- **WHEN** that delivery, in which another candidate answered wrong, is rescored with a version of the item that repeats the text once
- **THEN** both results become `final` and name no processing, the first with `SCORE` 1 and the second with 0, and each records `result.finalized`

#### Scenario: Annulled item whose processing stopped
- **WHEN** a candidate answers wrong an item worth 5 points whose template processing stopped, completes the attempt, and the item is then annulled
- **THEN** the result goes from `pending_external_scoring`, with the item's template processing named as stopped, to `final`, with a `SCORE` of 5 and no processing named

#### Scenario: Test whose outcome processing stopped
- **WHEN** an attempt is completed whose test sums the scores of its items and then repeats a text past the bound on its work
- **THEN** the result has the status `pending_external_scoring`, says that outcome processing stopped, names every test outcome as not settled, and holds the score of each item

### Requirement: Result revisions
Every change to a result SHALL create a revision recording what changed, when, and its reason: `external_score` for scores a client supplies, `external_score_corrected` where one replaces a score already supplied, `last_report` for what a CAT engine answers to a last report, or `rescored` for rescoring. Earlier revisions SHALL remain retrievable and unchanged. The time of a revision SHALL be that at which the kernel recorded it, the same as its event's, by which a client knows the two for one.

#### Scenario: External score corrected
- **WHEN** a client replaces an external score of 3 already supplied with 4
- **THEN** the result gains a new revision with the score 4 and the reason `external_score_corrected`, and the earlier revision still shows the score 3

#### Scenario: Answer of a CAT engine after the completion
- **WHEN** a CAT engine answers the last report of the adaptive section `S1` of a completed attempt
- **THEN** the result gains a new revision with the engine's outcomes and the reason `last_report`, which names `S1`

#### Scenario: Revision of an attempt whose end the kernel came to late
- **WHEN** the kernel completes an attempt 20 minutes after its time ran out
- **THEN** the first revision of its result and the `result.created` event give the same time, 20 minutes after the moment at which the attempt completed ("Moment an attempt completed")

### Requirement: Rescorings that a revision took in
A revision that rescorings made SHALL name each by its place among those the delivery accepted, with each item whose version it was the last to put in place, and with the version of the test that it put in place. It SHALL name no version that scored the result before, none that a rescoring took back before the revision, and no rescoring that left the item out or that changed nothing the candidate was given. A result SHALL name each item annulled with the place of the rescoring that annulled it.

#### Scenario: Correction that another took back
- **WHEN** a delivery is rescored with version 2 of its test, which pins version 2 of a question, once that has ended with version 3 of the question, and then with its version 2 again
- **THEN** the result of a completed attempt gains three revisions: the first names the first rescoring, with version 2 of both, the next the second, with version 3 of the question, and the last the third, with version 2 of the question

#### Scenario: Rescorings that reach a result together
- **WHEN** a delivery is rescored with version 2 of a question, with version 1 again, and with version 2 of its test, which pins version 2 of the question, before the first reaches the result of an attempt
- **THEN** its next revision names the third rescoring alone, with version 2 of both

#### Scenario: Corrected test of which a candidate passed over a question
- **WHEN** a candidate's answer led them past a question of three, and the delivery is rescored with a version of its test that pins a later version of each
- **THEN** the revision names the rescoring with the version of the test and of the two questions they were given

#### Scenario: Annulment taken back and made again
- **WHEN** a delivery is rescored with a version of an item that is annulled in the result of an attempt, and the item is annulled again before that reaches the result
- **THEN** the result gains no revision, and names the rescoring that annulled the item first

### Requirement: Retrieving and listing results
The kernel SHALL return the current revision of an attempt's result, and SHALL list the results of a delivery, filterable by candidate identifier, by up to 100 attempts, and by status, leaving out the results of preview attempts, and each result's items where the client asks for none. A page of results SHALL end, with a cursor for the next, before its results take more than 8 MiB, or with one result that takes more.

#### Scenario: Results awaiting scoring
- **WHEN** a client lists the results of a delivery with the status `pending_external_scoring`, where one result awaits an external score and another is final
- **THEN** only the result awaiting a score is returned

#### Scenario: Results of one candidate
- **WHEN** a delivery holds results of candidates `cand-17` and `cand-42`, and a client lists its results filtered by the candidate identifier `cand-17`
- **THEN** only the results of `cand-17` are returned

#### Scenario: Results of named attempts
- **WHEN** a client lists the results of a delivery filtered by two of its three completed attempts and one that is open
- **THEN** the results of the two completed attempts are returned, and no other

#### Scenario: Page of long results
- **WHEN** a client lists the results of three named attempts, each of which holds 3,000,000 characters of responses
- **THEN** the first page holds the first two results and a cursor, and the next page the third and none

#### Scenario: Results without their items
- **WHEN** a client lists those three results without their items
- **THEN** one page holds all three, each as the result of its attempt is but for the items

#### Scenario: Previews left out
- **WHEN** a client lists the results of a delivery that has one preview attempt and two others
- **THEN** two results are returned

### Requirement: Content for scorers and other roles
The kernel SHALL return to a client any item of a result in a requested QTI view, as the attempt presented it, its choices in their order and the values drawn for it in their places, with the candidate's response. In the view `candidate` it SHALL be without its feedback.

#### Scenario: Scoring an essay
- **WHEN** a client requests the `scorer` view of an extended text item in a result
- **THEN** the kernel returns the item with its scorer rubric, the candidate's text, and the outcome awaiting a score

#### Scenario: Scoring a question drawn from a template
- **WHEN** a client requests the `scorer` view of an item that asks for the planet a drawn distance away among shuffled choices, and whose scorer rubric names that distance
- **THEN** the question and the rubric hold the distance the candidate read, and the choices stand in the order the candidate saw

#### Scenario: Question as the candidate saw it
- **WHEN** a client requests the `candidate` view of an item whose choices the attempt shuffled
- **THEN** the kernel returns the item with its choices in the order the candidate saw, and without its correct response

### Requirement: Answers of an attempt
The kernel SHALL return to a client each item a completed attempt was given, in the order of their numbers, whether the candidate opened it, the greatest score it declares, and, of one opened with a declared correct response, that response, whether the answer was right, and the labels of the choices chosen and of the right ones as the candidate saw them. An item a rule passed over SHALL be left out.

#### Scenario: Wrong choice and a question never opened
- **WHEN** a candidate chooses the choice shown as A of the first of three questions, whose right choice is shown as B and which is worth 1 point, and the attempt ends before they open the others
- **THEN** the first is opened and not right, with the label A chosen and B right, and the others are not opened, each with the greatest score it declares

#### Scenario: Labels of a rescored question
- **WHEN** a question whose choices the candidate saw as A, B, and C, and of which they chose B, is rescored with a version that calls them 1, 2, and 3 and makes the first the right one
- **THEN** the answers name B as chosen and A as right

### Requirement: Right answers
An answer to an item with a declared correct response SHALL be right when its score is the greatest the item declares or, where it declares none above 0, when it matches that response. While its score is awaited, or once the item is annulled, the kernel SHALL say neither that it is right nor that it is not.

#### Scenario: Another spelling that earns every point
- **WHEN** a candidate answers `mars` to a question whose correct response is `Mars` and whose scoring gives `mars` its greatest score
- **THEN** the answer is right

#### Scenario: Trial question that counts for nothing
- **WHEN** a candidate answers the first of three questions worth 0 points right and the second wrong, and the attempt ends before they open the third
- **THEN** the first answer is right, and the other two are not

#### Scenario: Question of two parts that counts for nothing
- **WHEN** a question worth no points has two responses with a correct one each, one candidate gives both, and another one of them
- **THEN** the answer of the first is right, and that of the second is not

#### Scenario: Answer that a person marks
- **WHEN** a candidate gives the correct response to a question that a person marks out of 5 points, and completes the attempt
- **THEN** nothing says whether the answer is right until it has its score, and then it is right with 5 points and not with 3

#### Scenario: Answer to an annulled question
- **WHEN** a question that a candidate answered wrong is annulled
- **THEN** its answer is given with the right one, and is said to be neither right nor wrong

### Requirement: External scoring
The kernel SHALL accept from a client, in one request, the values one scorer, named by an opaque identifier, gives 1 to 100 outcomes of a result, each of an item or of the test, declared `human` or `externalMachine`, and named once. It SHALL refuse a value for any other outcome, one that does not match the outcome's base type, a float that is not finite (`NaN`, `INF`, `-INF`), and one outside the outcome's range (`specs/qti/item-processing` "Range of an externally scored outcome").

#### Scenario: Score above the declared maximum
- **WHEN** a client supplies 7 for an outcome whose declared maximum is 5
- **THEN** the kernel refuses the score

#### Scenario: Score below 0
- **WHEN** a client supplies -1 for two outcomes that declare the maximum 5 and no minimum, one `human` and one `externalMachine`, which may be an ability
- **THEN** the kernel refuses the first and accepts the second

#### Scenario: Score that is not finite
- **WHEN** a client supplies the float `NaN` or `-INF` for an externally scored outcome
- **THEN** the kernel refuses the score

#### Scenario: Score of another type
- **WHEN** a client supplies the string `"good"` for an externally scored outcome of base type `float`
- **THEN** the kernel refuses the score

#### Scenario: Score for a machine-scored outcome
- **WHEN** a client supplies 3 for an item's `SCORE`, which response processing sets and which is not declared externally scored
- **THEN** the kernel refuses the score and the result is unchanged

#### Scenario: Score accepted
- **WHEN** a client supplies 4 for an outcome whose declared maximum is 5
- **THEN** the result gains a revision recording the score and the scorer identifier

#### Scenario: Score of a test outcome
- **WHEN** a client supplies 541.29 for the test outcome `PU_STD`, declared `externalMachine`, of a result whose outcome processing sets `TOTAL` to `PU_STD` plus `PK_STD`, and `PK_STD` holds 612.40
- **THEN** the result gains a revision in which `PU_STD` is 541.29 and `TOTAL` is 1153.69

#### Scenario: More scores than a request takes
- **WHEN** a client supplies 101 scores in one request
- **THEN** the kernel refuses the request

#### Scenario: Outcome named twice
- **WHEN** a client supplies 3 and 4 for the same outcome of the same item in one request
- **THEN** the kernel refuses the request, naming the second

### Requirement: Scores taken together
The kernel SHALL take the scores of a request all or none. Taken, they SHALL create one result revision, which names each of them, their scorer, and the explanation the request may give, with recomputed test outcomes, and record the one event "Result status" shows. Where it refuses one, it SHALL name each it refuses and leave the result unchanged. A request repeated with its idempotency key SHALL add no revision.

#### Scenario: Two scores in one request
- **WHEN** a client supplies 541.29 for `PU_STD` and 612.40 for `PK_STD`, the two outcomes a result awaits, in one request
- **THEN** the result gains one revision, which names both scores and is `final`, and one `result.finalized` event and no `result.revised` event is recorded

#### Scenario: One of two scores refused
- **WHEN** a client supplies 541.29 for `PU_STD` and 812.45 for `PK_STD`, whose declared maximum is 800, in one request
- **THEN** the kernel refuses the request, naming the second score, and the result still awaits both

#### Scenario: Correction beside a first score
- **WHEN** a client supplies 550 for `PU_STD`, which holds 541.29, and 612.40 for `PK_STD`, which awaits its score, in one request
- **THEN** the result gains one revision, with the reason `external_score_corrected`

#### Scenario: Score explained
- **WHEN** a client supplies 450 for the test outcome `PU_STD`, which holds 350, with the explanation `Typed wrong: the announcement says 450`
- **THEN** the revision names 450, the scorer, and that explanation

#### Scenario: Scores sent twice
- **WHEN** a client sends a request of two scores again with its idempotency key
- **THEN** the kernel answers with the result, which has gained one revision

### Requirement: Scores supplied on what was read
A request that supplies scores MAY carry `If-Match`, compared strongly with the `etag` that each result SHALL hold, its `ETag` when read alone, which changes with each revision. One that names another revision than the last SHALL be refused with 412 and `precondition_failed`, changing nothing, so that no score replaces one its client has not read. Without `If-Match` the scores SHALL be taken on any revision, since a service that supplies a first score has read nothing.

#### Scenario: Score on an earlier revision
- **WHEN** two clients read a result that awaits `PU_STD` in the list of its delivery, the first supplies 541.29, and the second then 612.40, each with the `etag` it read as `If-Match`
- **THEN** the second is refused with 412 and `precondition_failed`, and the result holds 541.29

#### Scenario: Score sent again after a lost answer
- **WHEN** a client supplies 541.29 for `PU_STD` with an idempotency key and the `ETag` it read, gets no answer, and sends the same request again
- **THEN** the second is answered with the result, which has gained one revision

### Requirement: Finalisation
The transition of "Result status" from `pending_external_scoring` to `final` SHALL take place in the revision that leaves no score missing, no processing stopped, and no outcome resting on an answer that could not be read.

#### Scenario: Last missing external score
- **WHEN** a client supplies the only missing external score of a result
- **THEN** the test outcomes are recomputed, the result becomes `final`, and one `result.finalized` event and no `result.revised` event is recorded

#### Scenario: Correction on a final result
- **WHEN** a client replaces a score on a result that is already `final`
- **THEN** a new revision is created, the result stays `final`, and one `result.revised` event is recorded

### Requirement: Rescoring a delivery
The kernel SHALL rescore a delivery with a replacement item in the background: it SHALL re-evaluate the item and the test in every completed attempt, revising each result that holds the item, whether or not another rescoring of the delivery is running or about to end.

#### Scenario: Wrong answer key corrected
- **WHEN** a delivery is rescored with an item version whose correct response differs
- **THEN** every completed attempt that was given the item gains a result revision that names the new version, with the same score where the correction does not change it

#### Scenario: Question a candidate never reached
- **WHEN** an attempt ended before the candidate reached an item, and its delivery is rescored with a version of that item
- **THEN** its result gains no revision

#### Scenario: Rescoring asked for as another ends
- **WHEN** a client asks for a rescoring with version 3 of an item once the one with version 2 has re-evaluated the last attempt, and before its end is recorded
- **THEN** the kernel accepts it, and version 3 scores every completed attempt

### Requirement: Replacement items
The kernel SHALL accept a replacement item that `specs/qti/item-processing` "Re-evaluation against another version" and `specs/qti/test-processing` "Outcomes of a re-evaluated item" accept, that keeps the identifier, cardinality, base type, and `external-scored` of its externally scored outcomes, and that binds a portable custom interaction to each response the delivered version binds one to. It SHALL refuse any other, naming the variable it declares otherwise or lacks.

#### Scenario: Incompatible replacement
- **WHEN** a delivery is rescored with an item version that declares a different response variable
- **THEN** the kernel refuses and no result changes

#### Scenario: Replacement without the portable custom interaction
- **WHEN** a delivery is rescored with an item version that binds a text entry interaction to the response a portable custom interaction of the delivered version is bound to
- **THEN** the kernel refuses and no result changes

#### Scenario: Replacement that changes external scoring
- **WHEN** a delivery is rescored with an item version that declares as externally scored an outcome whose value the delivered version's response processing sets
- **THEN** the kernel refuses and no result changes

#### Scenario: Replacement that lacks the score
- **WHEN** a delivery is rescored with an item version that declares the outcome `POINTS` in place of the `SCORE` that the test sums
- **THEN** the kernel refuses, naming the item reference and `SCORE`, and no result changes

### Requirement: Answers that nobody could give
The kernel SHALL refuse a version of an item, alone or with a version of the test that pins it, whose scoring names an option or a pair that a candidate could not choose, in the version that scored the delivery as their attempt began (`specs/qti/content-inspection` "Options that another version of an item lacks"). It SHALL name the option and that version. One that only a rule of response processing names is not found: the scoring is then listed as changed.

#### Scenario: Right answer that nobody was given
- **WHEN** a delivery is rescored with a version of a question that adds an option and makes it the right answer, or with the version of the test that pins it
- **THEN** the kernel refuses both, naming the option and the version without it, and no result changes

#### Scenario: Wrong answer added
- **WHEN** a version adds an option that costs a point, the delivery is rescored with it, and the next version makes that option the right answer
- **THEN** the kernel takes the first, and refuses the second

#### Scenario: Version that nobody was given
- **WHEN** a version without the right option scored the delivery, and no attempt began until a rescoring had put one with it in its place
- **THEN** the kernel takes the next version, whose right answer is that option

### Requirement: Points that a test counts
Where the test that scores a delivery declares a `normal-maximum` for an outcome, which may sum those of its items, the kernel SHALL refuse to rescore the delivery with an item version alone whose `normal-maximum` is another than that of the one that scores the item, and SHALL take it with a version of the test that pins it. It SHALL refuse a version of the test that pins an earlier version of an item, with another `normal-maximum`.

#### Scenario: Question worth other points
- **WHEN** a delivery of a test out of 100 with three questions, the first worth 3 points and the others 1, is rescored with a version of the first worth 1 point, and then with the version of the test that pins it
- **THEN** the kernel refuses the first, naming the points, and after the second an attempt with every answer right has 100 as before, and one with only the first wrong has two thirds of 100 and no longer 40

#### Scenario: Corrected test that counts other points
- **WHEN** that delivery is then rescored with the version of its test that it delivers, which pins the question worth 3 points
- **THEN** the kernel refuses, naming the question

### Requirement: Corrected scoring of a test
The kernel SHALL rescore a delivery with a version of its own test whose scoring alone differs from the delivered version's: its outcome declarations, its outcome processing, and the weights, variable mappings, and categories of its item references. In the background, it SHALL evaluate the test again in every completed attempt, whose result names the version that scored it.

#### Scenario: Wrong conversion table corrected
- **WHEN** a delivery whose test converts 2 raw points to 50 and passes at 60 is rescored with a version that converts them to 57 and passes at 55
- **THEN** the result of an attempt with 2 raw points gains a revision with 57 and passed, and names the version that scored it

#### Scenario: Result the correction does not change
- **WHEN** the corrected table gives the points of an attempt the same score
- **THEN** its result gains a revision with that score, which names the version that scored it

#### Scenario: Item and test corrected
- **WHEN** a delivery is rescored with a version of its test, and then with a version of one of its items
- **THEN** each completed attempt has the outcomes that the corrected item and the corrected scoring give together

#### Scenario: Weight taken out, and given again with another outcome
- **WHEN** the weight 2 of a question is taken out of the test, then given again in a version that also declares the outcome `LEVEL` of 3, then taken out of that one, then given again without `LEVEL`, and the delivery is rescored with each version
- **THEN** each was listed with the weight alone as its changed scoring, a right answer counts 1, 2, 1, and 2, and the result has `LEVEL` after the second and the third

#### Scenario: Category or mapping of a question taken out, given again, and changed
- **WHEN** a test counts in `LISTENING` the questions of the category `ears`, or the outcome `POINTS` that a question maps its score to, and the delivery is rescored with a version whose question lacks the category or the mapping, then with one that has another in its place, then with one that has it again, and then with one that has the other
- **THEN** each was listed as a changed scoring of no part that is named, and `LISTENING` of who answered the question right is 1, none, none, 1, and none

### Requirement: What counts as a correction
A later version of an item, a section, a stimulus, or a test SHALL count as a correction of an earlier one where its document is another or presents another file, as its root held it when the version was stored: one that it names, one that a stylesheet among them loads, or one that a module may load, for which any other root stands where a client stored the version alone. One of an item SHALL also count where a reference leads to another stimulus. No other version SHALL count.

#### Scenario: Picture that a package brings anew
- **WHEN** a package is imported again in which nothing is another but a picture that a question, its feedback, or its stylesheet shows, and the delivery is rescored with the version of the test that the import stored
- **THEN** the corrected content of the delivery was that question, whoever starts afterwards is shown the new picture, whoever began before the one they began with, and no score changes

#### Scenario: Package imported again as it was
- **WHEN** a package is imported again with every file as it was
- **THEN** the corrected content of a delivery of its test is empty

#### Scenario: Picture changed and changed back
- **WHEN** a package is imported with another picture, and then as the delivery has it
- **THEN** the corrected content is that question, and then empty

#### Scenario: Picture renamed with its question
- **WHEN** a package is imported again in which a picture has another name and other bytes, and the question names it so
- **THEN** the question is listed, and whoever starts after a rescoring is shown the new picture

#### Scenario: File that a module may load
- **WHEN** a package is imported again with another picture that another question names, and then with another file that no document names, which the module of a question may load
- **THEN** the question with the module is not listed after the first, and is after the second

#### Scenario: Question with a module that a client stores in another root
- **WHEN** a client stores the document of a question with a module again beside the same files in another root
- **THEN** the question is listed

#### Scenario: Version that a client stores in another root
- **WHEN** a client stores the document of a question again beside the same files, in the same root and in another, and then beside another picture
- **THEN** the question is listed only after the last

### Requirement: Items that a corrected test replaces
A rescoring with a version of the test SHALL replace each item of which it pins a correction of the version that scores the item, in the one revision each result gains.

#### Scenario: Corrected test that pins later items
- **WHEN** a delivery is rescored with a version of its test that pins version 2 of an item, of which the delivery delivers version 1
- **THEN** each completed attempt gains one revision, scored by version 2 of the item and by the version of the test, and the delivery lists version 2 of the item among its replacements and one rescoring accepted

### Requirement: Corrected test that differs in more than its scoring
The kernel SHALL refuse with 422 to rescore a delivery with a version of its test that differs from the version delivered in anything else a candidate is shown, given, or timed by, the bytes of a file apart, that lacks an outcome the version delivered declares, that declares one with another cardinality, base type, or `external-scored`, that gives an externally scored outcome another range, or that declares a further externally scored one. It SHALL name each difference and where it is.

#### Scenario: Corrected test with other questions
- **WHEN** a delivery is rescored with a version of its test whose section "Listening" names another item, and whose section "Reading" has another time limit
- **THEN** the kernel refuses, naming the questions of "Listening" and the time limit of "Reading", and no result changes

#### Scenario: Outcome gone
- **WHEN** a delivery is rescored with a version of its test that no longer declares the outcome `LISTENING`
- **THEN** the kernel refuses, naming `LISTENING`

### Requirement: Annulling an item
The kernel SHALL rescore a delivery by annulling an item of it, which names no version: each attempt that was given the item, opened or not, SHALL have the points of the latest version of it that scores the delivery (`specs/qti/test-processing` "Annulled item"), one open meanwhile or started later once it completes. No attempt SHALL be shown the item otherwise. The result of each SHALL name the item among those annulled, and call its answer neither right nor wrong.

#### Scenario: Question without a right answer
- **WHEN** an item worth 5 points is annulled in a delivery of four completed attempts, of which one answered it right, one wrong, one left it empty, and one ended before it
- **THEN** each has its 5 points, and each result names the item as annulled in a revision, that of the first with the score it had

#### Scenario: Question on another route
- **WHEN** a completed attempt branched past the item that is annulled
- **THEN** its result gains no revision

#### Scenario: Item annulled that a test holds in two versions
- **WHEN** a test holds version 1 of an item, worth 1 point, in one place and version 2, worth 5, in another, and the item is annulled
- **THEN** each attempt has 5 points in both places, as the kernel says to a client that asks before

#### Scenario: Attempts open and started as an item is annulled
- **WHEN** an item is annulled while an attempt that answered it wrong is open, and another starts afterwards and answers it wrong
- **THEN** both have its points once they complete, and their results name it as annulled

#### Scenario: Item that an earlier rescoring left out
- **WHEN** a version of a templated item prints another number than an attempt was shown, so that a rescoring leaves the item out of it, and the item is then annulled
- **THEN** the attempt has the points of the item, and its result no longer names the version it was left out of

### Requirement: Items that are not annulled
The kernel SHALL refuse to annul an item that the test version does not pin, one annulled already, and one that cannot be (`specs/qti/test-processing` "Annulled item"), naming the outcome that keeps it from being annulled. Before, it SHALL tell a client with `deliveries:read` how many candidates were given the item, in attempts that are no previews, how many of them in an open one, and the greatest score it declares, or why it cannot be annulled.

#### Scenario: Whom an annulment reaches
- **WHEN** a client asks what annulling an item worth 5 points reaches, which two completed attempts of one candidate and an open one of another were given, a third candidate branched past, and a preview was given
- **THEN** the kernel answers 2 candidates, one of them in an open attempt, and 5 points

#### Scenario: Essay annulled
- **WHEN** a client annuls an essay whose `SCORE` a person gives
- **THEN** the kernel refuses, naming `SCORE`, and answers a client that asks first that it is scored externally

#### Scenario: Item annulled twice
- **WHEN** two clients annul the same item at once
- **THEN** one is accepted, and the other refused

### Requirement: Annulled item that is corrected
A rescoring with a version of an annulled item, the one that scored it before included, SHALL take the place of the annulment in each attempt that it can score, and leave it in place in any other. A rescoring with a version of the test SHALL leave the item annulled, with the points of the version that the test pins, and the kernel SHALL refuse it where that version cannot be annulled.

#### Scenario: Version in the place of an annulment
- **WHEN** an item is annulled, and its delivery is then rescored with the version that scored it before
- **THEN** each attempt has the score it had before the annulment, and its result no longer names the item as annulled

#### Scenario: Annulled item that a corrected test pins
- **WHEN** an item worth 1 point is annulled, and its delivery is then rescored with a version of the test that pins a version of the item worth 2 points
- **THEN** each attempt that was given the item has 2 points for it, and its result names the item as annulled

### Requirement: Corrected content of a delivery
The kernel SHALL list, for a delivery, each item whose latest version corrects the one that scores it there, and its test where its latest version scores otherwise, pins an item with other points, or pins a corrected item about another stimulus, the latest stored first, each with that version, its title, when it was stored, and what a rescoring would be refused for. The test SHALL name each conversion table, pass mark, and weight that changed, the items it replaces, and the stimuli it brings.

#### Scenario: Package imported again
- **WHEN** a package of 40 questions is imported again with one corrected key and a corrected conversion table
- **THEN** the corrected content of a delivery of its test is that question and the test, which names its conversion table

#### Scenario: Item corrected again between two pages
- **WHEN** a client reads a page of the corrected content, and the last item of the page gains a further version before the client reads the next page
- **THEN** the next page goes on from the place that the item had, and repeats none

#### Scenario: Correction that a rescoring took
- **WHEN** the delivery is rescored with that version of the test, which pins that of the question
- **THEN** its corrected content is empty

#### Scenario: Test with other questions and the same scoring
- **WHEN** the latest version of the test has another question in the place of one, and the same scoring
- **THEN** the test is not listed

#### Scenario: Question with another response
- **WHEN** the latest version of a question the delivery delivers declares another response variable
- **THEN** the question is listed with that difference

#### Scenario: Passage of another identifier
- **WHEN** a package is imported again whose stimulus has another identifier and another text at the same path, and the delivery is rescored with the version of the test that the import stored
- **THEN** each question about the stimulus was listed as going with that version, which was listed with these questions and the title of the stimulus, and whoever starts afterwards reads the new text

#### Scenario: Question without its score
- **WHEN** the latest version of a question declares the outcome `POINTS` in place of `SCORE`
- **THEN** the question is listed as lacking the outcome `SCORE`

### Requirement: What a corrected item changes
Of each item listed, and of each that a listed version of the test replaces, the kernel SHALL tell which parts of it differ from the version that scores it in the delivery: the key, the rest of the scoring, what a candidate reads and chooses from with the stimuli beside it, the files that this presents, the explanation, and the guide for scorers (`specs/qti/content-inspection` "What a version of an item changes"). It SHALL tell none where the title alone differs.

#### Scenario: Part that a correction changes
- **WHEN** a package is imported again, of whose questions each has one other part: the key, what a wrong answer costs, an option, the bytes of its picture, its stimulus, its explanation, its guide, or its title
- **THEN** each question is listed with that part alone, the one of another title with none, and so is each question that the test replaces

#### Scenario: Part added and taken out again
- **WHEN** six questions each lack one part, a passage, a picture, a sound, an option, an explanation, or a guide for scorers, and the delivery is rescored with a version of the test whose questions have them, and then with the next, whose questions lack them again
- **THEN** each question is listed both times with its part, and whoever starts after the first rescoring is asked with the passage, the picture, the sound, and the option, and whoever began before it or starts after the second without them
- **AND** after the first the review of an attempt that was asked without them gives the explanation, and a scorer's view of it also the guide, and after the second no review and no view gives either

#### Scenario: Right answer given to a question with rules of its own
- **WHEN** a question whose own rules give 2 points for its right answer has none, and is rescored with a version that has one, and then with one that has none again
- **THEN** it was listed both times with its right answer changed, and who chose that answer has 0, 2, and 0 points, and their review gives no right answer, the right answer, and none

#### Scenario: Right answer taken out and given again
- **WHEN** a question is rescored with a version that has no right answer, and gives its point for another option, and then with one that has the right answer again
- **THEN** it was listed both times with its right answer and its scoring changed, and who chose the right answer has 1, 0, and 1 point, and their review gives the right answer, none, and the right answer

### Requirement: Annulled item that was corrected
Of each item listed, the kernel SHALL tell whether it is annulled in the delivery.

#### Scenario: Question mended after its annulment
- **WHEN** a question is annulled in a delivery, and its next version has another key
- **THEN** the question is listed as annulled there, and no more once the delivery is rescored with that version

### Requirement: Earlier version that comes back
Of each item, test, and stimulus listed, and of each item and stimulus that a listed version of the test brings, the kernel SHALL tell the latest version before the one that the delivery has of which it has the document and the files again, if there is one; and of an item and a test, where a version with these scored the delivery before, the last rescoring that put another in its place.

#### Scenario: Older package imported again
- **WHEN** a delivery is rescored with a corrected key, and the package with the wrong key is imported again
- **THEN** the question is listed as version 1 again, which the first rescoring replaced here, and in a delivery of the corrected test as version 1 again, which was not

#### Scenario: Passage put back
- **WHEN** a delivery is rescored with the version of the test that pins a corrected passage, and the package with the passage of before is imported again
- **THEN** the passage is listed as version 1 again, by itself and, once the test pins it, with the test

#### Scenario: Passage brought by a test whose scoring was put back
- **WHEN** a delivery is rescored with another weight of its test, then with the weight of before, and the next version of the test pins a corrected passage alone
- **THEN** the test is listed with the passage, and neither as an earlier version again nor as one that was replaced

#### Scenario: Correction taken back
- **WHEN** a delivery is rescored with version 2 of a question, and then with version 1
- **THEN** version 2 is listed as one that the second rescoring replaced here

### Requirement: Changed stimuli and sections of a delivery
While a delivery is open, its corrected content SHALL also have each stimulus of which its items find a correction later than the latest version of the test pins, with what keeps the next version of the test from bringing it, or that one has to pin it; the test, where its latest version pins a correction of a stimulus, or where it or a section it pins presents another file; and each section whose latest version refers to other items, which no rescoring brings.

#### Scenario: Passage corrected, pinned, and taken
- **WHEN** a client stores version 2 of the stimulus of a delivery, then a version of the test, which pins it, and rescores the delivery with that one
- **THEN** the corrected content is first the stimulus, which goes with a version of the test, then the test, which names version 2 of the stimulus and no scoring, and then empty

#### Scenario: Passage beside a test with other questions
- **WHEN** the latest version of the test asks other questions than the delivery and pins version 3 of the stimulus, and a client then stores version 4
- **THEN** the test and the stimulus are both listed, each as refused for the questions

#### Scenario: Passage that the test pins later than a question finds it
- **WHEN** the latest version of the test pins version 3 of the stimulus, and a question that an import revised finds version 2
- **THEN** only the test is listed

#### Scenario: Passage of a closed delivery
- **WHEN** that delivery is closed
- **THEN** its corrected content has neither

#### Scenario: Question taken out of a section
- **WHEN** a client stores a version of a section of the delivery with another title, and then one that refers to one of its two items
- **THEN** the corrected content is empty after the first, and has the section after the second, refused for the questions

### Requirement: Items a rescoring leaves out
The kernel SHALL leave an item out of the rescoring of an attempt with a session of it that could not be read (`specs/kernel/attempts`), or not re-evaluated against the replacement (`specs/qti/item-processing` "Re-evaluation of several adaptive attempts" and "Re-evaluation keeps what the candidate was shown"). The item SHALL keep its outcomes, and the result SHALL name that version and the reason, in a revision of its own if nothing else changes. An attempt open meanwhile SHALL complete so too.

#### Scenario: Adaptive item answered in several attempts
- **WHEN** a delivery is rescored with new adaptive versions of one item, which a candidate answered in two attempts, and with a corrected key of another
- **THEN** the first item keeps its score, the result names the new version and why it left the item out, and the second item is scored with the corrected key

#### Scenario: Replacement that shows other values
- **WHEN** a delivery is rescored with a version of a templated item that prints another number than the one a candidate was shown
- **THEN** the item keeps its score and template values, and the result names the new version and that its values are others

#### Scenario: Item whose answer could not be read
- **WHEN** a delivery is rescored with a version of an item whose session the kernel could not read as the attempt ended, and the item is then annulled
- **THEN** the item awaits its score after the rescoring, and the result names the version and that the answer could not be read; the annulment then gives the attempt its points

#### Scenario: Answer read beside states that could not be
- **WHEN** the kernel could read the answer to an item as the attempt ended, and not the states of its portable custom interactions, and the delivery is rescored with a corrected key
- **THEN** the item has the score of the corrected key

#### Scenario: Unreadable answer to a version already in place
- **WHEN** an attempt that began after a rescoring put a version of an item worth 4 points in the place of one worth 5 ends with an answer to it that could not be read, and the item is then annulled
- **THEN** the item has 4 points, the result names no version that left it out, and the correct response is that of the version the candidate was shown

### Requirement: External scores given in another range
A rescoring SHALL let go an external score of an item where the replacement gives its outcome another range than the version that scored the item until then (`specs/qti/item-processing` "External scores of a re-evaluated session"), since 5 of 10 is not 5 of 5: the replacement scores the item, the outcome awaits another score, and the result is not final until it has one. The revisions that held the score SHALL stay as they were.

#### Scenario: Replacement with another maximum
- **WHEN** a delivery is rescored with a version of an essay that declares a maximum of 5 in the place of 10, and the essays of two attempts hold the external scores 8 and 4
- **THEN** the replacement scores both, each awaits a score, its result has the status `pending_external_scoring`, and it takes a 5 and refuses an 8

#### Scenario: Maximum put back
- **WHEN** a delivery is rescored with a version of an essay that declares a maximum of 5 in the place of 10, where an attempt holds the external score 8, and then with one that declares 10 again
- **THEN** the result has gained a revision for each version, the last of which names the second, and a `result.revised` event for each, and it still awaits a score

#### Scenario: Total of a test whose essay is worth less
- **WHEN** a test counts a question of 2 points, one of 5 twice, and an essay of 10 points, one candidate has everything right and the mark 10, another misses the first question and has the mark 8, and the delivery is rescored with a version of the test whose essay is worth 8
- **THEN** the totals of 22 and 18 each rest on an awaited score, and are 20 and 16 of 20 once the essays are given 8 and 6

### Requirement: Stimuli that a corrected test brings
An attempt started after a rescoring with a version of the test SHALL be presented each stimulus in the version that this version of the test pins of it, whichever root the item is in. One started before SHALL keep the stimuli it started with, in the candidate's view and review and in a role's view. No score, order, or route SHALL change by a stimulus.

#### Scenario: Passage corrected after a candidate began
- **WHEN** one candidate has ended an attempt and another is in the middle of one as version 2 of the stimulus of both questions is stored, a third starts, the delivery is rescored with a version of the test that pins version 2, and a fourth starts
- **THEN** the fourth reads version 2 with both questions, and the others version 1, also in the review and the scorer's view, and the result of the first gains a revision with the outcomes it had, which names the version of the test

#### Scenario: Passage corrected by an import
- **WHEN** the package of the test is imported again with nothing but the stimulus corrected, and the delivery is rescored with the version of the test that the import stored
- **THEN** whoever starts afterwards reads the corrected stimulus with each question, whose versions stay those delivered

### Requirement: Files that a corrected test shows
An attempt started after a rescoring with a version of the test SHALL be shown the instructions and the feedback of the test, and the instructions of its section documents, with the files that this version and the sections it pins name. One started before SHALL keep those it started with.

#### Scenario: Picture of the instructions
- **WHEN** a package is imported again in which nothing is another but a picture that the instructions of the test or of a section document show, and the delivery is rescored with the version of the test that the import stored
- **THEN** the corrected content of the delivery was the test, which said that it shows another file, whoever starts afterwards is shown the new picture, and whoever began before the one they began with

#### Scenario: Section document of another name
- **WHEN** a package is imported again in which a section document has another path and the test another weight, and the delivery is rescored with the version of the test that the import stored
- **THEN** whoever began before and whoever starts afterwards are both shown the instructions of that section

### Requirement: Replacement stimuli
The kernel SHALL refuse to rescore a delivery with an item version that refers to a stimulus which neither the delivery's test version nor one that rescored it pins there, which no candidate could be shown, and SHALL take it with a version of the test that pins both.

#### Scenario: Replacement that presents another stimulus
- **WHEN** a delivery is rescored with an item version that refers to a stimulus the delivery's test version does not pin
- **THEN** the kernel refuses, naming the version, and no result changes

#### Scenario: Question corrected with a passage of its own
- **WHEN** the delivery is then rescored with a version of the test that pins that version of the item, and after that with a further version of the item about the same stimulus
- **THEN** the kernel accepts both, and whoever starts after either reads the item with its stimulus

#### Scenario: Question that a later test holds as it was
- **WHEN** the delivery is then rescored with a version of the test that pins the first version of the item, about the first stimulus
- **THEN** whoever starts afterwards still reads the later version of the item with its own stimulus

### Requirement: Rescoring progress and replacements
A delivery SHALL report the progress of its rescoring until it ends, and SHALL list the item versions its rescorings put in the place of those its test version pins, the version of its test whose scoring one put in place, and each rescoring accepted, in their order, with the `Idempotency-Key` of its request, so that a client whose request was not answered learns whether it took effect.

#### Scenario: Progress during rescoring
- **WHEN** a client retrieves a delivery while it is being rescored
- **THEN** the delivery reports how many attempts have been re-evaluated, how many were skipped, and how many remain

#### Scenario: Replacements listed
- **WHEN** a client retrieves a delivery rescored with version 2 of one of its items
- **THEN** the delivery lists version 2 of that item among its replacements

#### Scenario: Rescoring replaced by a later one
- **WHEN** a client retrieves a delivery rescored with version 2 and then with version 3 of one of its items
- **THEN** the delivery lists version 3 of that item among its replacements, and version 2 and then version 3 among the rescorings accepted

#### Scenario: Annulment listed
- **WHEN** a client retrieves a delivery rescored with version 2 of one of its items, which was then annulled
- **THEN** the delivery lists version 2 among its replacements, and both among the rescorings accepted

#### Scenario: Corrected scoring listed
- **WHEN** a client retrieves a delivery of version 1 of a test, rescored with version 3 of the test
- **THEN** the delivery names version 1 as the test it delivers and version 3 as the one that scores it, and lists that rescoring among those accepted

#### Scenario: Answers lost of both kinds
- **WHEN** the kernel accepts a rescoring with version 2 of the test and then one with version 2 of an item, and neither client receives the answer
- **THEN** the delivery lists the rescoring with version 2 of the test and then that with version 2 of the item, so that each client finds its own

### Requirement: Attempts that cannot be re-evaluated
An attempt whose stored state cannot be re-evaluated SHALL be skipped by a rescoring and counted in its progress. The rescoring SHALL still end, and the event of its end SHALL name the attempts skipped, the first 1,000 of them. An attempt that a failure of the database or a lack of room keeps from being re-evaluated SHALL be tried again, and not skipped.

#### Scenario: Attempt that cannot be re-evaluated
- **WHEN** a delivery is rescored and the stored state of one of its completed attempts cannot be re-evaluated
- **THEN** that attempt is skipped and counted as skipped, every other completed attempt is re-evaluated, and the end of the rescoring is recorded with that attempt named

#### Scenario: Rescoring that finds no room
- **WHEN** a rescoring re-evaluates an attempt whose test finds no room to be read for 10 seconds
- **THEN** the kernel tries the attempt again later, and does not count it as skipped

### Requirement: Rescoring does not alter what was presented
Rescoring SHALL change outcomes only, and SHALL NOT change which items an attempt presented, their order, or the path taken through pre-conditions, branch rules, and adaptive sections. An item of a rescored attempt SHALL be shown in a role's view ("Content for scorers and other roles") and in the candidate's review (`specs/kernel/review`) as the candidate saw it, with the asset locations of the version the attempt was delivered, and the outcomes of its re-evaluation.

#### Scenario: Branch already taken
- **WHEN** an attempt branched past a section because of an item's original score, and rescoring changes that score
- **THEN** the attempt's result reflects the new score and still contains only the items the candidate was presented

#### Scenario: Route of a corrected test
- **WHEN** an attempt took the easier second stage by a weight that a version of the test corrects, and the delivery is rescored with that version
- **THEN** its result has the corrected score and the items of the easier stage

#### Scenario: Rescored item viewed
- **WHEN** a scorer retrieves, or the candidate reviews, an item of an attempt rescored with a reworded replacement stored at another path
- **THEN** the item has the wording and the asset URLs of the version delivered, and its outcomes are those the replacement gave

#### Scenario: Item viewed as a rescoring takes effect
- **WHEN** the candidate reviews an item of a completed attempt at the moment a rescoring of it takes effect
- **THEN** the review is given, with the outcomes of one scoring

#### Scenario: Templated item rescored
- **WHEN** a delivery is rescored with a version of a templated item that draws from a wider range, has another correct response, and offers one more choice
- **THEN** the result gives the values the candidate received and the score of the new correct response, and the review shows the item as the candidate saw it

### Requirement: Explanations of a rescored item
Of an item that a rescoring scored by another version, the review SHALL give the feedback of that version, and a role's view its feedback, declarations, processing, and rubric blocks that no candidate sees, beside the question as delivered (`specs/qti/content-inspection` "Item explained by the version that scores it"): the candidate read none of them as they answered, and those delivered may contradict the score.

#### Scenario: Explanation corrected with the key
- **WHEN** a question whose explanation says "Mars has two moons." is rescored with a version that has another prompt and says "Mars is red since iron rusts.", and later annulled
- **THEN** the review gives the question with the prompt delivered and the explanation of the replacement, and once annulled neither explanation

#### Scenario: Guide for scorers corrected
- **WHEN** a scorer retrieves an item of an attempt rescored with a version that has another prompt, a rubric block for scorers with a picture, and another key
- **THEN** the item has the prompt delivered, that rubric block with its picture, and that key, and the view `candidate` has the prompt alone

#### Scenario: Explanation read in the middle of an attempt
- **WHEN** a delivery is rescored with a corrected explanation while an attempt is open, and its candidate then submits the item, which shows feedback after its last attempt
- **THEN** the submission is answered with the explanation delivered, and the review has the corrected one

#### Scenario: Rescored back to the version delivered
- **WHEN** an item is rescored with another version, and then with the version delivered
- **THEN** the review and the view `scorer` give its markup as they did before the first rescoring

### Requirement: Rescoring of an adaptive section
A rescoring SHALL keep what a CAT engine set of the test, such as an ability, and SHALL ask the engine for nothing. The result SHALL name as `outdated_outcomes` each outcome that this outdates (`specs/qti/test-processing` "Outcomes of a CAT engine that a re-evaluation outdates").

#### Scenario: Question of a CAT engine rescored
- **WHEN** a CAT engine gave a candidate three questions in two stages, with an exposure rate of the first and an ability, and the delivery is rescored with another key of the first
- **THEN** the result has the corrected score of that question beside the same three questions, the exposure rate, and the ability, the engine is sent nothing, and it is told the corrected score of whoever starts afterwards

#### Scenario: Ability that a corrected key outdates
- **WHEN** a rescoring changes the score of one of the answers by which a CAT engine set `THETA` to 0.4, and a client then supplies 0.4 for `THETA`
- **THEN** `outdated_outcomes` of the result names `THETA` once rescored, and nothing once it is supplied

### Requirement: Attempts open or started after rescoring
An attempt that is open when a delivery is rescored SHALL continue to be presented the item version it started with, and to run with the scoring it started with, and SHALL be evaluated against the replacement, or with the corrected scoring, when it completes. An attempt started after rescoring SHALL be presented and scored with the replacement, and scored with the corrected scoring.

#### Scenario: Attempt open during rescoring
- **WHEN** a delivery is rescored while an attempt that has already answered the item is open
- **THEN** the candidate's view of the item does not change, and on completion the item is scored against the replacement, which the result names as the version that scored it

#### Scenario: Attempt started afterwards
- **WHEN** an attempt is started after a delivery was rescored
- **THEN** the attempt is presented and scored with the replacement version

#### Scenario: Attempt open while the test is corrected
- **WHEN** a delivery is rescored with a version of its test while an attempt is open, and another starts afterwards
- **THEN** the first keeps the scoring it started with until it completes, and is then evaluated with the corrected one; the second runs with the corrected scoring, and is shown what the first was

### Requirement: Test outcome settled with no value
The kernel SHALL accept from a client NULL for a test outcome declared `human` or `externalMachine`, which settles it with no value, and SHALL refuse NULL for an item's outcome.

#### Scenario: Test outcome settled with no value
- **WHEN** a client supplies NULL for the test outcome `PHYS_STD`, declared `externalMachine`, of an attempt that did not take that subject
- **THEN** `PHYS_STD` is NULL and no longer awaits a score

#### Scenario: NULL for an item outcome
- **WHEN** a client supplies NULL for an item's outcome declared `human`
- **THEN** the kernel refuses the score and the result is unchanged
