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

### Requirement: Result status
A result SHALL have the status `pending_external_scoring` while any externally scored outcome of any item, or of the test, awaits its external score, or processing of one has stopped ("Processing that stopped"), and the status `final` otherwise. Its status and revisions change as shown, with the event each change records:

```mermaid
stateDiagram-v2
  [*] --> pending_external_scoring: attempt completed with an external score missing or processing stopped, result.created
  [*] --> final: attempt completed with every outcome set, result.created and result.finalized
  pending_external_scoring --> pending_external_scoring: score accepted with another still missing, or rescored, result.revised
  pending_external_scoring --> final: last missing score accepted, or last processing that stopped rescored, result.finalized
  final --> final: score corrected or rescored, result.revised
  final --> pending_external_scoring: rescored with a version whose processing stops, result.revised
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

### Requirement: Processing that stopped
Where the template or response processing of an item presented, or the test's outcome processing, stopped at the bound on its work (`specs/qti/item-processing` "Stopped processing is said"), the result SHALL name which of the item's processing stopped, or say that the test's did, since its outcomes are then no score of the responses. Rescoring the delivery with a version of the item whose processing ends SHALL score it.

#### Scenario: Item whose processing stopped
- **WHEN** a candidate answers right an item whose response processing scores the answer and then repeats a text past the bound on its work, and completes the attempt
- **THEN** the result has the status `pending_external_scoring` and names the item's response processing as stopped, and the item's `SCORE` is the 0 it was initialised with

#### Scenario: Item scored by a version whose processing ends
- **WHEN** that delivery, in which another candidate answered wrong, is rescored with a version of the item that repeats the text once
- **THEN** both results become `final` and name no processing, the first with `SCORE` 1 and the second with 0, and each records `result.finalized`

#### Scenario: Test whose outcome processing stopped
- **WHEN** an attempt is completed whose test sums the scores of its items and then repeats a text past the bound on its work
- **THEN** the result has the status `pending_external_scoring`, says that outcome processing stopped, names every test outcome as not settled, and holds the score of each item

### Requirement: Result revisions
Every change to a result SHALL create a new revision recording what changed, when, and its reason: `external_score` for scores a client supplies, `external_score_corrected` where one of them replaces a score already supplied, or `rescored` for rescoring. Earlier revisions SHALL remain retrievable and unchanged.

#### Scenario: External score corrected
- **WHEN** a client replaces an external score of 3 already supplied with 4
- **THEN** the result gains a new revision with the score 4 and the reason `external_score_corrected`, and the earlier revision still shows the score 3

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
The kernel SHALL return to a client any item of a result in a requested QTI view, with the candidate's response and the values of that attempt's template variables. In the view `candidate` it SHALL be the item as the attempt presented it, its choices in their order and the values drawn for it in their places, without its feedback.

#### Scenario: Scoring an essay
- **WHEN** a client requests the `scorer` view of an extended text item in a result
- **THEN** the kernel returns the item with its scorer rubric, the candidate's text, and the outcome awaiting a score

#### Scenario: Question as the candidate saw it
- **WHEN** a client requests the `candidate` view of an item whose choices the attempt shuffled
- **THEN** the kernel returns the item with its choices in the order the candidate saw, and without its correct response

### Requirement: Answers of an attempt
The kernel SHALL return to a client each item a completed attempt was given, in the order of their numbers, whether the candidate opened it, the greatest score it declares, and, of one opened with a declared correct response, that response, whether the answer was right, and the labels of the choices chosen and of the right ones as the candidate saw them. An answer is right when its score is the greatest declared or, where none is, when it matches. An item a rule passed over SHALL be left out.

#### Scenario: Wrong choice and a question never opened
- **WHEN** a candidate chooses the choice shown as A of the first of three questions, whose right choice is shown as B and which is worth 1 point, and the attempt ends before they open the others
- **THEN** the first is opened and not right, with the label A chosen and B right, and the others are not opened, each with the greatest score it declares

#### Scenario: Another spelling that earns every point
- **WHEN** a candidate answers `mars` to a question whose correct response is `Mars` and whose scoring gives `mars` its greatest score
- **THEN** the answer is right

### Requirement: External scoring
The kernel SHALL accept from a client, in one request, the values one scorer, named by an opaque identifier, gives 1 to 100 outcomes of a result, each of an item or of the test, declared `human` or `externalMachine`, and named once. It SHALL refuse a value for any other outcome, one that does not match the outcome's base type, a float that is not finite (`NaN`, `INF`, `-INF`), and one outside its declared minimum and maximum.

#### Scenario: Score above the declared maximum
- **WHEN** a client supplies 7 for an outcome whose declared maximum is 5
- **THEN** the kernel refuses the score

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

### Requirement: Finalisation
The transition of "Result status" from `pending_external_scoring` to `final` SHALL take place in the revision that leaves no score missing and no processing stopped.

#### Scenario: Last missing external score
- **WHEN** a client supplies the only missing external score of a result
- **THEN** the test outcomes are recomputed, the result becomes `final`, and one `result.finalized` event and no `result.revised` event is recorded

#### Scenario: Correction on a final result
- **WHEN** a client replaces a score on a result that is already `final`
- **THEN** a new revision is created, the result stays `final`, and one `result.revised` event is recorded

### Requirement: Rescoring a delivery
The kernel SHALL rescore a delivery with a replacement item that `specs/qti/item-processing` "Re-evaluation against another version" accepts, keeps the identifier, cardinality, base type, and `external-scored` of its externally scored outcomes, and binds a portable custom interaction to each response the delivered version binds one to, and SHALL refuse any other. In the background, it SHALL re-evaluate the item and the test in every completed attempt, revising each result this changes.

#### Scenario: Wrong answer key corrected
- **WHEN** a delivery is rescored with an item version whose correct response differs
- **THEN** every completed attempt whose score for that item changes gains a new result revision, and attempts whose score is unchanged gain none

#### Scenario: Incompatible replacement
- **WHEN** a delivery is rescored with an item version that declares a different response variable
- **THEN** the kernel refuses and no result changes

#### Scenario: Replacement without the portable custom interaction
- **WHEN** a delivery is rescored with an item version that binds a text entry interaction to the response a portable custom interaction of the delivered version is bound to
- **THEN** the kernel refuses and no result changes

#### Scenario: Replacement that changes external scoring
- **WHEN** a delivery is rescored with an item version that declares as externally scored an outcome whose value the delivered version's response processing sets
- **THEN** the kernel refuses and no result changes

### Requirement: Items a rescoring leaves out
The kernel SHALL leave an item out of the rescoring of an attempt with a session of it that item processing cannot re-evaluate against the replacement (`specs/qti/item-processing` "Re-evaluation of several adaptive attempts" and "Re-evaluation keeps what the candidate was shown"). The item SHALL keep the outcomes it had, and the result SHALL name that version and the reason, in a revision of its own where nothing else changes. An attempt open during the rescoring SHALL complete so too.

#### Scenario: Adaptive item answered in several attempts
- **WHEN** a delivery is rescored with new adaptive versions of one item, which a candidate answered in two attempts, and with a corrected key of another
- **THEN** the first item keeps its score, the result names the new version and why it left the item out, and the second item is scored with the corrected key

#### Scenario: Replacement that shows other values
- **WHEN** a delivery is rescored with a version of a templated item that prints another number than the one a candidate was shown
- **THEN** the item keeps its score and template values, and the result names the new version and that its values are others

### Requirement: External scores outside a replacement's range
The kernel SHALL in the same way leave out of the rescoring of an attempt an item with a session that holds an external score outside the range the replacement declares for its outcome.

#### Scenario: Replacement with a lower maximum
- **WHEN** a delivery is rescored with a version of an essay that declares a maximum of 5, and the essays of two attempts hold the external scores 8 and 4
- **THEN** the first keeps its 8, its result names the new version and that the score is out of its range, and the second is scored with the new version and keeps its 4

### Requirement: Replacement stimuli
The kernel SHALL refuse to rescore a delivery with an item version that refers to a stimulus the delivery's test version does not pin, which no candidate could be shown.

#### Scenario: Replacement that presents another stimulus
- **WHEN** a delivery is rescored with an item version that refers to a stimulus the delivery's test version does not pin
- **THEN** the kernel refuses, naming the version, and no result changes

### Requirement: Rescoring progress and replacements
A delivery SHALL report the progress of its rescoring until it ends, and SHALL list the item versions its rescorings put in the place of those its test version pins, and the item version of each rescoring the kernel accepted, in the order they were accepted, so that a client whose request was not answered learns whether it took effect. An attempt whose stored state cannot be re-evaluated SHALL be skipped and counted in the progress, and the rescoring SHALL still end.

#### Scenario: Progress during rescoring
- **WHEN** a client retrieves a delivery while it is being rescored
- **THEN** the delivery reports how many attempts have been re-evaluated, how many were skipped, and how many remain

#### Scenario: Attempt that cannot be re-evaluated
- **WHEN** a delivery is rescored and the stored state of one of its completed attempts cannot be re-evaluated
- **THEN** that attempt is skipped and counted as skipped, every other completed attempt is re-evaluated, and the end of the rescoring is recorded

#### Scenario: Replacements listed
- **WHEN** a client retrieves a delivery rescored with version 2 of one of its items
- **THEN** the delivery lists version 2 of that item among its replacements

#### Scenario: Rescoring replaced by a later one
- **WHEN** a client retrieves a delivery rescored with version 2 and then with version 3 of one of its items
- **THEN** the delivery lists version 3 of that item among its replacements, and version 2 and then version 3 among the rescorings accepted

### Requirement: Rescoring does not alter what was presented
Rescoring SHALL change outcomes only, and SHALL NOT change which items an attempt presented, their order, or the path taken through pre-conditions, branch rules, and adaptive sections. An item of a rescored attempt SHALL be shown in a role's view ("Content for scorers and other roles") and in the candidate's review (`specs/kernel/review`) as the candidate saw it, with the asset locations of the version the attempt was delivered, and the outcomes of its re-evaluation.

#### Scenario: Branch already taken
- **WHEN** an attempt branched past a section because of an item's original score, and rescoring changes that score
- **THEN** the attempt's result reflects the new score and still contains only the items the candidate was presented

#### Scenario: Rescored item viewed
- **WHEN** a scorer retrieves, or the candidate reviews, an item of an attempt rescored with a reworded replacement stored at another path
- **THEN** the item has the wording and the asset URLs of the version delivered, and its outcomes are those the replacement gave

#### Scenario: Item viewed as a rescoring takes effect
- **WHEN** the candidate reviews an item of a completed attempt at the moment a rescoring of it takes effect
- **THEN** the review is given, with the outcomes of one scoring

#### Scenario: Templated item rescored
- **WHEN** a delivery is rescored with a version of a templated item that draws from a wider range, has another correct response, and offers one more choice
- **THEN** the result gives the values the candidate received and the score of the new correct response, and the review shows the item as the candidate saw it

### Requirement: Attempts open or started after rescoring
An attempt that is open when a delivery is rescored SHALL continue to be presented the item version it started with and SHALL be evaluated against the replacement when it completes. An attempt started after rescoring SHALL be presented and scored with the replacement.

#### Scenario: Attempt open during rescoring
- **WHEN** a delivery is rescored while an attempt that has already answered the item is open
- **THEN** the candidate's view of the item does not change, and on completion the item is scored against the replacement, which the result names as the version that scored it

#### Scenario: Attempt started afterwards
- **WHEN** an attempt is started after a delivery was rescored
- **THEN** the attempt is presented and scored with the replacement version

### Requirement: Test outcome settled with no value
The kernel SHALL accept from a client NULL for a test outcome declared `human` or `externalMachine`, which settles it with no value, and SHALL refuse NULL for an item's outcome.

#### Scenario: Test outcome settled with no value
- **WHEN** a client supplies NULL for the test outcome `PHYS_STD`, declared `externalMachine`, of an attempt that did not take that subject
- **THEN** `PHYS_STD` is NULL and no longer awaits a score

#### Scenario: NULL for an item outcome
- **WHEN** a client supplies NULL for an item's outcome declared `human`
- **THEN** the kernel refuses the score and the result is unchanged
