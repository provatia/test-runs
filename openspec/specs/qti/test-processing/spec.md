# qti/test-processing Specification

## Purpose

Executes one test session: assembly, navigation, submission, branching, adaptive sections, time, outcome processing, and test feedback.

## Requirements

### Requirement: Test structure
The library SHALL execute tests of one or more test parts, each holding one or more sections; a section holds item references and further sections to any depth, and is defined inline or by reference to a section document.

#### Scenario: Two test parts
- **WHEN** a test with two test parts is started
- **THEN** the session begins in the first part and enters the second when the first ends

#### Scenario: Nested and referenced sections
- **WHEN** a test part contains a section that nests a second section and includes a third by reference
- **THEN** the items of all three sections belong to the session in document order

### Requirement: Section documents merged in place
The section of a document SHALL behave as one defined in the place of its reference: "the document that contains the reference, with the refered-to section merged in, should behave exactly the same as a document that has all the same sections aggregated in one document" (QTI 3.0.1 information model, section 7.5). Where the two have different identifiers, the reference's SHALL be another name of the section, for a branch rule, for outcome processing, and for time added or granted.

#### Scenario: Section document in the place of its reference
- **WHEN** a section that shuffles its members holds an invisible section with `keep-together="false"`, and another test includes that section from a section document by a reference of another identifier
- **THEN** sessions of both tests with the same seed present the same items in the same order

#### Scenario: Section document left by its own rule
- **WHEN** a linear test part holds a section `S1` of the section `S2` and an item, `S2` has a true branch rule that targets `EXIT_SECTION`, and another test includes `S2` from a section document by the reference `R`
- **THEN** sessions of both tests go on from the last item of `S2` to what follows `S1`

#### Scenario: Section named by its reference
- **WHEN** a session is created with 60 seconds added to `R`, the reference that includes the section `S2`, whose maximum time is 60 seconds, and outcome processing counts the items of `R`
- **THEN** the maximum time of `S2` is 120 seconds, and the count is that of the items of `S2`

### Requirement: Test that presents no item
The library SHALL reject the creation of a session of a test that presents no item, one whose sections hold no item reference, reporting that the test presents no item. Such a test is valid content (`specs/qti/content-model` "Read QTI 3.0.1 documents").

#### Scenario: Test whose only section references no item
- **WHEN** a session is created for a test whose only section references no item
- **THEN** the library rejects it, reporting that the test presents no item, and no session exists

### Requirement: Selection and ordering
The library SHALL apply the selection and ordering rules of each non-adaptive section when a test session is created, deriving every random choice from the supplied seed and honouring `required`, `fixed`, `with-replacement`, `visible`, and `keep-together`. In a linear test part it SHALL keep together a section that declares a time limit, a pre-condition, or a branch rule, or that a branch rule of a member exits, whatever its `keep-together`, since the candidate enters and leaves it as one.

#### Scenario: Four of ten selected
- **WHEN** a section with ten item references declares selection of four, with one reference marked `required`
- **THEN** the session contains exactly four of the items, including the required one

#### Scenario: Selection with replacement
- **WHEN** a section with one templated item declares selection of five with replacement
- **THEN** the session contains five instances of the item, each with its own item session

#### Scenario: Invisible section shuffled with its parent
- **WHEN** a shuffled section contains a section with `visible="false"` and `keep-together="false"`
- **THEN** the inner section's items are mixed with the outer section's items

#### Scenario: Invisible section with a time limit
- **WHEN** the shuffled section of a linear test part contains such a section, which has a maximum time, a pre-condition, a branch rule, or an item whose rule exits it
- **THEN** the items of the inner section follow one another

#### Scenario: Same seed, same assembly
- **WHEN** two sessions of the same test are created with the same seed
- **THEN** both contain the same items in the same order

### Requirement: Selection or ordering by a vendor's algorithm
The library SHALL reject a test one of whose sections selects or orders by a vendor's algorithm (`specs/qti/content-inspection` "Vendor-defined extensions are identified"), naming the section.

#### Scenario: Ordering by a vendor's algorithm
- **WHEN** the content of a test is built whose section `S2` declares a `qti-ordering` that holds an element of a vendor's namespace
- **THEN** the library rejects the test, naming `S2` and `qti-ordering`

### Requirement: Navigation modes
The library SHALL enforce the navigation mode of each test part: in `linear` mode the candidate proceeds through items in order and cannot return to an earlier item; in `nonlinear` mode a move to any item in the part is accepted.

#### Scenario: Returning in a linear part
- **WHEN** a candidate in a linear test part requests an item earlier than the current one
- **THEN** the library rejects the request and the position is unchanged

#### Scenario: Passing over an item in a linear part
- **WHEN** a candidate at the first of the items `i1`, `i2`, and `i3` of a linear test part requests `i3`
- **THEN** the library rejects the request and the position is unchanged

#### Scenario: Returning in a nonlinear part
- **WHEN** a candidate at the third item `i3` of a nonlinear test part requests the first item `i1`
- **THEN** the library accepts the move and the position is `i1`

### Requirement: Available moves
At every position the library SHALL report the moves available to the candidate: whether a next item and a previous item can be reached, which items can be moved to directly, and whether the candidate may end the test.

#### Scenario: Moves in a linear part
- **WHEN** a session is at the first of the items `i1`, `i2`, and `i3` of a linear test part, the test's only part
- **THEN** the library reports a next item, no previous item, no item to move to directly, and that the test may be ended

#### Scenario: Moves in a nonlinear part
- **WHEN** a session is at the second of the items `i1`, `i2`, and `i3` of a nonlinear test part, the test's only part
- **THEN** the library reports a next item, a previous item, `i1`, `i2`, and `i3` as items to move to directly, and that the test may be ended

### Requirement: Submission modes
The library SHALL enforce the submission mode of each test part: in `individual` mode an item's responses are processed when that item is submitted; in `simultaneous` mode no item is submitted on its own, all responses in the part are processed when the part ends, and each item allows exactly one attempt at it.

#### Scenario: Simultaneous submission
- **WHEN** a candidate answers items in a simultaneous test part
- **THEN** no item outcomes are computed until the part ends, and all are computed when it ends

#### Scenario: Submission of one item in a simultaneous part
- **WHEN** a candidate submits an item they have answered in a simultaneous test part
- **THEN** the library rejects it, and the item's attempt stays open

#### Scenario: Second attempt at an item in a simultaneous part
- **WHEN** a candidate tries to begin a second attempt at an item in a simultaneous test part
- **THEN** the library rejects it

### Requirement: Moving on submits in a linear part
In a test part navigated in `linear` mode with `individual` submission, a move to the next item SHALL submit the item left, as a submission of it would, and close its session, since the candidate cannot return to it. Response processing and outcome processing SHALL run before the move evaluates branch rules and pre-conditions, and the move SHALL be rejected when the submission would be.

#### Scenario: Moving on in a linear part with individual submission
- **WHEN** a candidate in a linear test part with individual submission responds correctly to an item whose branch rule targets a later item when the item's `SCORE` is at least 1, and moves to the next item without submitting it
- **THEN** the item's session is closed with its `SCORE` of 1, outcome processing has run, and the session is at the branch rule's target

#### Scenario: Moving on with a response that breaks a validated constraint
- **WHEN** a candidate in a linear test part with individual submission, under an effective `validate-responses` of true, moves on from a choice item whose interaction has `min-choices="2"` with one choice selected
- **THEN** the library rejects the move and the item remains open with its response unchanged

### Requirement: Item session control
The library SHALL enforce item session control (`max-attempts`, `show-feedback`, `allow-review`, `show-solution`, `allow-comment`, `allow-skipping`, `validate-responses`) as declared on a test part, section, or item reference, with the nearest declaration taking precedence.

#### Scenario: Skipping not allowed
- **WHEN** a candidate in a part with `allow-skipping="false"` requests the next item without having responded to the current one
- **THEN** the library rejects the request

#### Scenario: Item without response variables
- **WHEN** a candidate in a linear part with individual submission and `allow-skipping="false"` requests the next item at an item that declares no response variable
- **THEN** the library moves to the next item, since such an item cannot be skipped (QTI 3.0.1 information model, section 7.19.6)

#### Scenario: Skipping in a part that submits simultaneously
- **WHEN** a candidate in a linear part with simultaneous submission and `allow-skipping="false"` requests the next item without having responded to the current one
- **THEN** the library moves to the next item, since `allow-skipping` applies only in a part with individual submission (section 7.19.6)

#### Scenario: Feedback after the last attempt
- **WHEN** the last attempt at a non-adaptive item ends, and the effective `show-feedback` is true for one item reference of it and false for another
- **THEN** the first is presented with its feedback, and the second with its feedback withheld, as `specs/qti/item-processing` "Presented content with feedback withheld" defines it

#### Scenario: Review not allowed
- **WHEN** the last attempt at an item ends and its effective `allow-review` is false
- **THEN** the library presents nothing of the item

#### Scenario: Feedback of an adaptive item
- **WHEN** response processing completes an adaptive item whose effective `show-feedback` is false and `allow-review` is true
- **THEN** the item is presented with its feedback, since "the setting of show-feedback should be ignored for adaptive items when allow-review is 'true'" (QTI 3.0.1 information model, section 7.19.3)

#### Scenario: Attempts exhausted
- **WHEN** a candidate submits an item for the second time and the effective `max-attempts` is 1
- **THEN** the library rejects the submission

#### Scenario: Candidate comment
- **WHEN** a candidate attaches a comment to an item whose effective `allow-comment` is true
- **THEN** the comment is held with the item session and does not affect its outcomes

#### Scenario: Inherited setting
- **WHEN** a test part declares `show-solution="true"` and an item reference inside it declares nothing
- **THEN** the effective `show-solution` of that item is true, though the default is false

### Requirement: Whether a submission shows something
The library SHALL say of an item whether its next submission, or its last where the item is closed, can show the candidate something: the item is adaptive; the test or its test part declares test feedback with access `during`; or its candidate view holds feedback or a printed outcome, and the submission leaves a further attempt or the effective `show-feedback` and `allow-review` are true.

#### Scenario: Submission that shows feedback
- **WHEN** an item with a feedback block has an effective `max-attempts` of 1 and `show-feedback` of true
- **THEN** its submission shows something

#### Scenario: Submission that shows nothing
- **WHEN** an item with a feedback block has an effective `max-attempts` of 2 and `show-feedback` of false
- **THEN** its first submission shows something, and its second does not

#### Scenario: Submission of an adaptive item
- **WHEN** an item is adaptive and holds no feedback
- **THEN** its submission shows something

#### Scenario: Submission that shows test feedback
- **WHEN** an item without feedback stands in a test part that declares test feedback with access `during`
- **THEN** its submission shows something, which it does not where the access is `atEnd`

### Requirement: Template defaults
The library SHALL evaluate an item reference's template defaults, which may read the test's outcomes and its items' variables, on entering the item in a linear test part and on entering a nonlinear test part, as the QTI 3.0.1 information model, section 5.152, times them, and SHALL give the values to the item's session. A value that is NULL, or not of its variable's cardinality and base type, SHALL leave the declared default (interpretation INT-082).

#### Scenario: Template default reading an item in a linear part
- **WHEN** in a linear part the template default of `I2` reads `I1.EARNED`, and the candidate answers `I1` for a score of 5 and moves on
- **THEN** the template variable of `I2` starts at 5

#### Scenario: Template default reading an item in a nonlinear part
- **WHEN** in a nonlinear part the template default of `I2` reads `I1.EARNED`, and the candidate submits `I1` for a score of 5 before beginning `I2`
- **THEN** the template variable of `I2` starts at 0, the score `I1` held when the part started

### Requirement: Pre-conditions
In a linear test part, the library SHALL evaluate the pre-conditions of an item reference or section before entering it and SHALL skip it unless each is true, so also when one is NULL. It SHALL ignore those of the sections and item references of a nonlinear test part.

#### Scenario: Section skipped
- **WHEN** a section's pre-condition requires an earlier outcome to exceed 5 and that outcome is 3
- **THEN** the session skips the section and presents none of its items

#### Scenario: Pre-condition without a value
- **WHEN** of an item's two pre-conditions one is true and the other NULL
- **THEN** the session skips the item

#### Scenario: Section whose pre-condition draws a random number
- **WHEN** the pre-condition of a section of three items holds when a random integer from 0 to 1 is 0
- **THEN** the session, whatever its seed, presents the three items or none of them

#### Scenario: Pre-condition in a nonlinear part
- **WHEN** an item reference in a nonlinear part carries a false pre-condition
- **THEN** the item remains available to the candidate

### Requirement: Pre-conditions of a test part
The library SHALL evaluate the pre-conditions of a test part once, as the session comes to it, whatever its navigation mode, and SHALL skip it unless each is true, so that a session awaits the opening of no scheduled part (`specs/kernel/candidate-session` "Test part awaiting its opening") that it then skips. A score supplied later SHALL NOT bring back a part skipped.

#### Scenario: Pre-condition on a test part
- **WHEN** the second of two nonlinear test parts carries a pre-condition that is false when the first part ends
- **THEN** the session skips the second part and the test ends

#### Scenario: Pre-condition on a scheduled test part
- **WHEN** the second of three scheduled test parts carries a false pre-condition, and the candidate ends the first before either of the others opens
- **THEN** the session awaits the opening of the third, and presents none of its items before

### Requirement: Branch rules
In a linear test part, the library SHALL evaluate the branch rules of an item reference or section after it has been presented: those of a section when the session goes on past it, also where its last items are skipped, its maximum time ends it, or `EXIT_SECTION` leaves it. It SHALL evaluate those of a test part when the part ends, in either navigation mode. When a rule is true, it SHALL jump forward to its target, honouring the reserved targets `EXIT_SECTION`, `EXIT_TESTPART`, and `EXIT_TEST`.

#### Scenario: Branch to a later item
- **WHEN** an item's branch rule is true and targets an item three positions later
- **THEN** the session moves to the target and the items between are not presented

#### Scenario: Branch rule of a section whose last item is skipped
- **WHEN** the pre-condition of a section's last item is false, and the section carries a true branch rule that targets the section after the next
- **THEN** the session moves from the section's last presented item to the target, and the section between is not presented

#### Scenario: Branch rule of a section that its item exits
- **WHEN** a section carries a true branch rule that targets the section after the next, and the first of its two items one that targets `EXIT_SECTION`
- **THEN** the session moves from the first item to the target of the section's rule, and neither the second item nor the section between is presented

#### Scenario: Branch rule on a nonlinear test part
- **WHEN** the first of three test parts is navigated in nonlinear mode, carries a true branch rule targeting the third, and the candidate ends it
- **THEN** the session moves to the third part and the second is not presented

#### Scenario: Exit from the test
- **WHEN** a branch rule targeting `EXIT_TEST` is true
- **THEN** the test session ends

#### Scenario: Exit from the section
- **WHEN** a branch rule targeting `EXIT_SECTION` is true at the second of five items in a section
- **THEN** the session moves to whatever follows the section

#### Scenario: Exit from the test part
- **WHEN** a branch rule targeting `EXIT_TESTPART` is true
- **THEN** the current test part ends and the next begins

### Requirement: Rules of a section drawn more than once
In a linear test part, the library SHALL take each draw of a section by a selection with replacement for a section of its own: it SHALL evaluate the pre-conditions before each and the branch rules after each, also where one draw follows the other, and `EXIT_SECTION` SHALL lead from an item of one draw to the next (interpretation INT-158). The time of the section SHALL run on in all its draws (interpretation INT-036).

#### Scenario: Section repeated until an answer is right
- **WHEN** a section selects four times, with replacement, the one section it holds, whose pre-condition is true while no answer is right, and the candidate answers the item of the second draw correctly
- **THEN** the session moves to what follows the section around it, and the other two draws are not presented

#### Scenario: Branch rule of a section drawn again
- **WHEN** the section drawn four times carries a branch rule that targets `EXIT_SECTION` and is true once an answer is right, and the candidate answers the item of the second draw correctly
- **THEN** the session moves to what follows the section around it

#### Scenario: Exit from one draw of a section
- **WHEN** a section of two items is drawn twice in a row, and the branch rule of the first item targets `EXIT_SECTION` and is true
- **THEN** the session moves from the first item of the first draw to that of the second

### Requirement: Branch rules to what is not presented
The library SHALL pass over a branch rule whose target the session does not present ahead.

#### Scenario: Branch rule to an item the session does not present
- **WHEN** an item's branch rule is true and targets an item that the selection of its section left out
- **THEN** the session moves on as it would were the rule absent

### Requirement: Adaptive sections
In a section with adaptive selection the library SHALL present only the items a CAT engine selects. It SHALL ask its caller for the first stage when the section is entered and for the next when a stage is exhausted, supplying the item results to report; SHALL merge the outcome variables returned with a stage; and SHALL end the section when the engine returns no further items. While awaiting a stage it SHALL accept no candidate input. Pre-conditions and branch rules on its items SHALL be ignored.

#### Scenario: Stage of two items
- **WHEN** an adaptive section is entered and the caller supplies a stage of two item identifiers
- **THEN** the session presents those two items in the order given

#### Scenario: Move while a stage is awaited
- **WHEN** a candidate who has answered both items of a stage requests the next item again before the next stage arrives
- **THEN** the library rejects the request, and the session still awaits the stage

#### Scenario: Adaptive section document of another identifier
- **WHEN** a test part holds an ordinary section, an adaptive section, and a reference `R` to a section document whose section is the adaptive section `A2`, and the first item's branch rule targets `R` or `A2`
- **THEN** the library reads the test, and the session moves from that item to `A2`, presents the stage its caller supplies, and goes on to what follows the reference, as it does where the part holds `A2` itself

#### Scenario: No further items
- **WHEN** the caller reports that the engine returned no further items
- **THEN** the section ends and the session continues with whatever follows it

#### Scenario: Two adaptive sections one after the other in a nonlinear part
- **WHEN** a nonlinear test part holds two adaptive sections, one directly after the other, and the caller reports that the engine of the first returned no further items
- **THEN** the session awaits the first stage of the second

#### Scenario: Engine outcomes
- **WHEN** the caller supplies a stage carrying the outcome variable `THETA` with the value 0.4
- **THEN** the test session holds `THETA` with the value 0.4

#### Scenario: Branch rule on an adaptive item
- **WHEN** an item of an adaptive section carries a branch rule that is true
- **THEN** the rule is ignored and the next item is the next of the stage

#### Scenario: Pre-condition on an adaptive item
- **WHEN** the caller supplies a stage of `q3` and `q5`, and `q5` carries a pre-condition that is false
- **THEN** the session presents `q3` and then `q5`

### Requirement: Outcomes a CAT engine may set
The library SHALL take from the outcome variables a CAT engine returns those the test declares `externalMachine` and those it does not declare, which it SHALL hold "as if there were an outcome declaration" (CAT 1.0 implementation guide, section 4.3.2). It SHALL ignore one that names a context variable, a variable of an item of the test, the duration of the test or of one of its test parts and sections, or an outcome the test declares otherwise.

#### Scenario: Outcome the test computes
- **WHEN** a test declares `TOTAL` without `external-scored`, and a stage reports `THETA`, declared `externalMachine`, and `TOTAL`
- **THEN** the session holds the stage's `THETA`, and `TOTAL` keeps its value

#### Scenario: Outcome that names a variable of an item
- **WHEN** a stage reports `q1.SCORE` and `S1.duration` to a test that holds the item `q1` and the section `S1`
- **THEN** the session holds neither as an outcome of the test

#### Scenario: Outcome the test does not declare
- **WHEN** a stage reports `THETA` with the value 0.4 to a test that declares no `THETA`
- **THEN** the session presents the stage and holds `THETA` with the value 0.4, as does the session saved and restored

### Requirement: Outcomes of items a CAT engine may set
The library SHALL merge the outcome variables a CAT engine returns for an item that this stage or an earlier one of its section names into the item's: those the item declares `externalMachine` and those it does not declare. It SHALL ignore any other, and any of another item. Response processing, the item's template defaults, a re-evaluation, and the session saved and restored SHALL keep the values.

#### Scenario: Outcome of an item
- **WHEN** a stage reports `DIFFICULTY`, declared `externalMachine`, `EXPOSURE`, which the item does not declare, and `SCORE`, which response processing sets, for an item answered in the stage before
- **THEN** the item holds the stage's `DIFFICULTY` and `EXPOSURE`, and `SCORE` keeps its value

#### Scenario: Outcome of an item with a template default
- **WHEN** a stage of two items reports `EXPOSURE` with the value 0.2 for the second, whose template default reads its `EXPOSURE`, and the candidate moves on to it
- **THEN** the item's template variable starts at 0.2, and its `EXPOSURE` is 0.2 still

#### Scenario: Outcome of an item not presented
- **WHEN** a stage reports an outcome variable of an item of the pool that no stage has named
- **THEN** the session presents the stage, and ignores the variable

### Requirement: Outcomes of another CAT engine
The library SHALL ignore an outcome variable a CAT engine returns when another CAT engine has set it in the same session (CAT 1.0 implementation guide, section 4.3.2). The engine of an adaptive section is the `href` of its `qti-adaptive-engine-ref`.

#### Scenario: Outcome of another engine
- **WHEN** the engine of an adaptive section has set `THETA`, and the engine of a later section, at another `href`, reports it too
- **THEN** `THETA` keeps the value of the first engine

### Requirement: Outcomes a CAT engine gives no score
Where a CAT engine reports an outcome that the test or an item declares without a value, with a float that is not finite, or with a value outside its range (`specs/qti/item-processing` "Range of an externally scored outcome"), the library SHALL take the stage. The outcome SHALL hold what the engine reported, which the rules read, and SHALL await a score until the engine reports one or a scorer gives it.

#### Scenario: Estimate beyond the scale
- **WHEN** a test declares `THETA` `externalMachine` from -4 to 4, its CAT engine reports 0.4 with the first stage, 99 with the second, and `INF` with the end of the section, and of the two sections that follow one is for a `THETA` below 1 and one for a scale score, 50 + 10 × `THETA`, of 60 or more
- **THEN** the session presents the second stage, with `THETA` at 99, and then the section for a scale score of 60 or more

#### Scenario: Estimate that is no finite number
- **WHEN** a CAT engine reports `THETA`, declared `externalMachine` without a range, as 0.4 and then as `INF` or without a value, and the test ends
- **THEN** `THETA` awaits a score

### Requirement: Processing of a CAT engine's outcomes
Once it has merged the outcome variables that a CAT engine returns with a stage, the library SHALL run outcome processing, before it goes on past the section or evaluates a template default: "Subsequent processing in the delivery engine, such as response processing, outcome processing, ... template default processing, ... precondition and branch rule evaluation, ... may refer to the outcome variables reported by the CAT engine" (CAT 1.0 implementation guide, section 4.3.2).

#### Scenario: Level of the last stage
- **WHEN** outcome processing sets `LEVEL` to `high` when `THETA` is at least 0 and to `low` otherwise, each of the two sections after an adaptive one has a pre-condition that asks for one of them, and the stage that ends the adaptive section reports a `THETA` of 1.5, after one of -1 with the stage before
- **THEN** `LEVEL` is `high`, and the session goes on to the section for it

#### Scenario: Template default of an item of a stage
- **WHEN** outcome processing sets `SCALED` to `THETA` and 10, and the first item of a stage that reports a `THETA` of 1.5 has a template default that reads `SCALED`
- **THEN** the item's template variable starts at 11.5

#### Scenario: Stage without outcome variables
- **WHEN** the first stage arrives without an outcome variable, for a test whose rules would set an outcome that has a default
- **THEN** the outcome holds its default until the candidate submits an item

### Requirement: Branch rules into an adaptive section
The library SHALL ignore a branch rule that targets an item of an adaptive section: "Branch rules which target items in an adaptive section are also not permitted, and such branch rules should also be ignored" (CAT 1.0 implementation guide, section 2.3).

#### Scenario: Branch rule into an adaptive section
- **WHEN** an item before an adaptive section carries a true branch rule that targets an item of the section
- **THEN** the rule is ignored, and the session moves on as it would were the rule absent

### Requirement: Items outside the pool
The library SHALL reject a stage that names an item reference the adaptive section does not hold, leaving the session unchanged and still awaiting a stage.

#### Scenario: Item outside the pool
- **WHEN** the caller supplies an item identifier the section does not reference
- **THEN** the library rejects the stage, the session is unchanged, and it still awaits a stage

### Requirement: Item results for a CAT engine
When a session requests a stage of an adaptive section, the library SHALL supply the results of the items presented since the previous request, or in a test part navigated in nonlinear mode of every item the section has presented, whose responses may have changed since (interpretation INT-059), in the JSON form of item results that CAT 1.0 prescribes. They SHALL hold no comment of the candidate, which may name a person, and which CAT 1.0 lets a result leave out.

#### Scenario: Results of a two-item stage
- **WHEN** a stage of two items is exhausted
- **THEN** the request for the next stage carries two item results, each with its identifier, datestamp, session status, and outcome variables

#### Scenario: Comment on an item of a stage
- **WHEN** a candidate comments on an item of a stage, and the stage is exhausted
- **THEN** the request for the next stage carries the item's result without the comment

#### Scenario: Views of an outcome in the results of an item
- **WHEN** an answered item declares its `SCORE` with `view="scorer testConstructor"`
- **THEN** its result lists `scorer` and `testConstructor` as the views of `SCORE` (CAT 1.0 information model, section 7.1.9.4)

#### Scenario: Undeclared outcome in the results of an item
- **WHEN** a stage has set `EXPOSURE` for an item that does not declare it, and the item is answered
- **THEN** the result of the item in the next request holds `EXPOSURE` with its value

### Requirement: Item results before a submission
The results a stage request carries SHALL hold, for an item answered and not submitted, as in a test part with `simultaneous` submission or one navigated in nonlinear mode, the outcomes response processing gives its responses so far, with the status `final` (CAT 1.0 implementation guide, section 2.4). The attempt at the item SHALL stay open until the candidate submits it or the part ends, and a later request SHALL report a response changed since.

#### Scenario: Results of a part that submits simultaneously
- **WHEN** a candidate in a linear part with simultaneous submission answers the only item of a stage correctly and moves on
- **THEN** the request for the next stage carries the item's result with the status `final` and a `SCORE` of 1, and the item's session is not closed until the part ends

#### Scenario: Results of an item left open in nonlinear mode
- **WHEN** a candidate in a nonlinear part with individual submission answers the only item of a stage, worth 1 point, correctly and moves on without submitting it, and once the next stage has arrived goes back, changes the answer to a wrong one, and moves on again
- **THEN** the first request reports the item with the status `final` and its point, and the second with none

### Requirement: Cutting an adaptive section short
The library SHALL end an adaptive section that is awaiting a stage when its caller reports that no stage will come, keeping the items already presented and continuing with whatever follows the section.

#### Scenario: Engine unable to supply a stage
- **WHEN** the caller reports that the engine cannot supply the next stage
- **THEN** the section ends with the items already presented and the session continues

### Requirement: Last report to a CAT engine
A session that leaves an adaptive section before its CAT engine ends it, as by a time limit, with the test, or since no stage comes, SHALL owe the engine a last report where the candidate has opened or answered an item since the last report it answered. The library SHALL supply the results of the items begun, the test ended or not, until given the engine's answer. Until then each `externalMachine` outcome of the test that this engine has set SHALL keep its value and await a score.

#### Scenario: Test ended in the middle of a stage
- **WHEN** a CAT engine reports `THETA` as 0.5 with a stage of two items, and the test is terminated once the candidate has answered the first and before they open the second
- **THEN** the session owes a report of the first alone, with `THETA` at 0.5 and awaiting a score, and once the engine has answered 0.7, `THETA` is 0.7 and awaits none

#### Scenario: Time of an adaptive section over
- **WHEN** the maximum time of an adaptive section elapses once the candidate has answered the first of the two items of a stage
- **THEN** the session is at the item after the section and owes a report of the first item, and the outcomes the engine answers leave the candidate where they are

#### Scenario: Last report after an engine failure
- **WHEN** the caller reports that no stage will come after one of two items, both answered
- **THEN** the session is at the item after the section and owes a report of both

#### Scenario: Section left with nothing to report
- **WHEN** the test is terminated before the candidate opens an item of a stage, while the session awaits the first stage, or once the engine has ended the section
- **THEN** the session owes no report

#### Scenario: Last report in nonlinear mode
- **WHEN** in a nonlinear part the candidate opens the first of the two items of a second stage, goes back, and changes the answer to the item of the first stage, and then the maximum time of the section elapses
- **THEN** the session owes a report of both items, with the answer as changed

#### Scenario: Answer changed since the last report
- **WHEN** in that part the candidate opens no item of the second stage, and changes the answer to the item of the first, there or from another window, before the time elapses
- **THEN** the session owes a report of that item, with the answer as changed

### Requirement: Outcomes answered to a last report
The library SHALL take the outcomes that a CAT engine answers to a last report as it takes those of a stage, but for one of the test that the engine of a later adaptive section has set since the section was left, and for all of the test once a scorer has given one of them a score.

#### Scenario: Score given before the answer to a last report
- **WHEN** a scorer gives `THETA` 1.5 while a last report is owed, and the engine then answers 0.7
- **THEN** `THETA` is 1.5

#### Scenario: Two adaptive sections that report one outcome
- **WHEN** the maximum time of an adaptive section elapses in the middle of a stage, the engine reports `THETA` as 0.9 with the first stage of a later section, and then answers 0.3 to the last report of the first
- **THEN** `THETA` is 0.9 and awaits no score

### Requirement: Score in the place of a CAT engine's estimate
Once a scorer has given a score to an outcome of the test that a CAT engine has set, the library SHALL hold no other outcome of the test that the engine reported for the same section, since it tells of the estimate replaced: one that the test declares SHALL await a score too. A score that a scorer gives an outcome of an item SHALL take the place of the value that an engine set, and no later report of the engine SHALL change it.

#### Scenario: Standard error of an estimate that a scorer replaces
- **WHEN** a CAT engine has reported `THETA` and `SE`, which the test declares `externalMachine`, and `VERSION`, which it does not declare, and a scorer gives `THETA` a score
- **THEN** `SE` awaits a score, and the session holds neither the value the engine gave it nor `VERSION`, also once the engine has answered a last report

#### Scenario: Score in the place of an item's outcome
- **WHEN** a CAT engine has reported 2.5 for `WEIGHT`, which an item declares `externalMachine`, a scorer gives it 1.5, and the engine then answers a last report with 0.7
- **THEN** the test's outcome processing reads 1.5 from it

### Requirement: Outcomes of a CAT engine that a re-evaluation outdates
Where a re-evaluation changes an outcome of an item of an adaptive section that the candidate has begun, the library SHALL keep the outcomes of the test that its CAT engine set, or a scorer gave in the place of one of them, and SHALL name each as outdated. It SHALL do so until the engine answers a report of the item, a scorer gives one of those outcomes a score, the same value included, or the item has again the outcomes that were counted. One that awaits a score is not outdated.

#### Scenario: Key corrected after the engine counted the answer
- **WHEN** a CAT engine has set `THETA` to 0.5 from an answer that scored 1, and the item is re-evaluated against a version by whose key the answer scores 0
- **THEN** `THETA` is 0.5 and outdated, until a scorer gives it 0.5 or 0.9, or the item is re-evaluated against the version delivered

#### Scenario: Version that scores an answer as before
- **WHEN** the item is re-evaluated against a version of another title, by which the answer scores 1 as before
- **THEN** `THETA` is not outdated

#### Scenario: Key corrected before the last report is answered
- **WHEN** an item is re-evaluated while the last report that holds it is owed, and its answer then scores 0 instead of 1
- **THEN** `THETA` awaits a score and is not outdated, before the engine answers the report and after

### Requirement: End of an adaptive section in nonlinear mode
In a test part navigated in nonlinear mode, the library SHALL close the item sessions of an adaptive section when its CAT engine ends it, or no stage comes, as the end of a timed unit closes them, and its maximum time SHALL NOT elapse from then on. The candidate may go back to the items, and change nothing: the engine takes no further answer to them (interpretation INT-059).

#### Scenario: Items of an ended adaptive section
- **WHEN** in a nonlinear part the candidate answers the first of the two items of a stage, passes the second, and moves on, the engine returns no further items, or the caller reports that no stage will come, and the candidate goes back to both
- **THEN** the session presents both, rejects an answer to either, and names no time left in the section

### Requirement: Outcomes as an adaptive section closes
As the item sessions of an adaptive section close in nonlinear mode, the library SHALL run outcome processing, also in a test part with `simultaneous` submission. Test feedback shown `during` such a part may thus rest on the scores of these items before the part is submitted: no answer to them can change any more.

#### Scenario: Score of an ended adaptive section
- **WHEN** in a nonlinear part with `simultaneous` submission the candidate answers the first of the two items of a stage rightly, passes the second, and the engine returns no further items
- **THEN** a test outcome that adds up the scores of the items holds 1 while the part goes on

### Requirement: Maximum time limits
The library SHALL enforce the maximum time limits declared on a timed unit: the test, a test part, a section, or an item reference that declares time limits, named by its identifier. Each is measured as QTI defines duration for that timed unit from the supplied timestamps. When a maximum elapses, the library SHALL end that timed unit and close its item sessions, except as "End of a timed unit that allows late submission" states.

#### Scenario: Elapsed section maximum
- **WHEN** the maximum time of the current section elapses in a linear part with a following section
- **THEN** the item sessions of the elapsed section are closed and the session moves to the first item of the next section

#### Scenario: Elapsed item maximum without a response
- **WHEN** the maximum time of the current item elapses before any response in a linear part with individual submission and `allow-skipping="false"`, and the candidate requests the next item
- **THEN** the item session is closed and the session moves to the next item, since the candidate did not skip the item, as entry INT-081 of the interpretation record reads it

### Requirement: Late submission
The library SHALL accept a response that arrives after the maximum time of its timed unit has elapsed only when that timed unit's time limits set `allow-late-submission` to true, and SHALL reject it otherwise, leaving the session unchanged.

#### Scenario: Late submission not allowed
- **WHEN** a response arrives 30 seconds after an item's maximum time of 5 minutes and `allow-late-submission` is false
- **THEN** the library rejects the response and the session is unchanged

### Requirement: End of a timed unit that allows late submission
A timed unit whose time limits set `allow-late-submission` to true SHALL stay open when its maximum elapses, and SHALL end with the first submission accepted after it, or, in a linear test part with individual submission, with the first move on from an item already submitted. Where that ends a unit and another that holds it, the session SHALL go on after the outer one, and pass by what the outer one still held.

#### Scenario: Late submission allowed
- **WHEN** a response and its submission arrive after an item's maximum time and `allow-late-submission` is true
- **THEN** both are accepted, and the item session is closed once the submission is accepted

#### Scenario: Move on after the maximum time from an item already submitted
- **WHEN** a candidate submits the first item of a linear section within the section's maximum time, and requests the next item after it has elapsed, `allow-late-submission` being true
- **THEN** the section ends, and the session moves to the first item after it

#### Scenario: Late submission after a section and its part have run out
- **WHEN** a candidate submits the only item of a section after 90 seconds, the section's maximum of 30 seconds and its test part's of 60 having elapsed, both with `allow-late-submission` true, and an adaptive section stands next in the part
- **THEN** the session asks for no stage and is at the first item of the next test part, whose section with a maximum of 35 seconds ends 35 seconds later

### Requirement: Minimum time limits
The library SHALL enforce the minimum time limits declared on the test and its test parts, and those declared on a section or an item reference only in a test part whose navigation mode is `linear`, rejecting a move until the minimum time of each timed unit it leaves has passed, and stating the wait. That of an item reference SHALL count from the beginning of the item's first attempt for as long as the candidate is at the item, also once its item session has closed (interpretation INT-036).

#### Scenario: Minimum time not reached
- **WHEN** a candidate in a linear part requests the next item before the current item's minimum time has passed
- **THEN** the library rejects the request

#### Scenario: Item submitted before its minimum time
- **WHEN** a candidate in a linear part submits an item whose minimum time is 60 seconds 20 seconds into it
- **THEN** the library rejects the move to the next item until 60 seconds into the item, and accepts it from then on

#### Scenario: Minimum time in a nonlinear part
- **WHEN** a candidate in a nonlinear part requests the next item 10 seconds into an item whose minimum time is 60 seconds
- **THEN** the library accepts the move

#### Scenario: Several minimum times hold a move
- **WHEN** a candidate in a linear part requests the next item 10 seconds into the last item of a section, where the minimum time of the item is 20 seconds and that of the section 60 seconds
- **THEN** the library rejects the move, and states that 50 seconds remain

### Requirement: Additional testing time
The library SHALL adjust every maximum time limit of a session by the additional testing time supplied when it is created: a multiplier, a fixed number of additional minutes, or unlimited time.

#### Scenario: Time multiplier
- **WHEN** a session is created with a time multiplier of 1.5 for a test with a 60-minute maximum
- **THEN** the test's maximum for that session is 90 minutes

#### Scenario: Additional minutes
- **WHEN** a session is created with 30 additional minutes for a test with a 60-minute maximum
- **THEN** the test's maximum for that session is 90 minutes

#### Scenario: Unlimited time
- **WHEN** a session is created with unlimited time
- **THEN** no maximum time limit ends any timed unit of that session

### Requirement: Time granted during a session
The library SHALL extend the maximum time of a timed unit of a session in progress by an amount supplied by its caller, and SHALL reject a grant to a test part, a section, or an item reference that has ended, that the candidate has left and cannot return to, or that the session does not present, and to a unit that no maximum time holds. Where the test bears the identifier of one of these, time granted to it, as time added to it at the start, SHALL extend both.

#### Scenario: Ten minutes added to a section
- **WHEN** 10 minutes are granted to the current section with 5 minutes remaining
- **THEN** 15 minutes remain in that section

#### Scenario: Time for a section that has ended
- **WHEN** 10 minutes are granted to a section whose maximum time ended it, and then to one of a linear part that the candidate has moved past
- **THEN** the library rejects both grants, and the session is unchanged

#### Scenario: Time for a test and a section of one identifier
- **WHEN** a session of a test with a maximum of 600 seconds, whose section with one of 60 bears its identifier, is created with 30 seconds added to that identifier and is then granted 10 seconds there
- **THEN** 640 seconds remain in the test and 100 in the section

### Requirement: Suspension
The library SHALL suspend and resume a test session on request, including one that awaits a stage of an adaptive section. A suspended session SHALL accept no second suspension, and no candidate input but as "Answer given before a suspension" states. A session suspended while it awaits a stage SHALL await it again when resumed; a stage supplied meanwhile SHALL be taken, and the session SHALL present the stage's first item, or move past the section that a stage of no items ends, when resumed.

#### Scenario: Input while suspended
- **WHEN** a candidate responds, submits the item, requests the next one, or ends the test in a suspended session
- **THEN** the library rejects each and the session is unchanged

#### Scenario: Suspended while awaiting a stage
- **WHEN** a session that awaits a stage of an adaptive section is suspended and resumed before the stage arrives
- **THEN** the session awaits the stage again

#### Scenario: Stage supplied while suspended
- **WHEN** a stage is supplied to a suspended session that awaits it, and the session is then resumed
- **THEN** the session accepts no input before it is resumed, and then presents the first item of the stage

### Requirement: Answer given before a suspension
At a host's request, the library SHALL apply to a suspended session a change to an item that the candidate made before the suspension, as an answer, a comment, or a play: to any item that would have taken it then, with no time passing, and with the session suspended as before. While the session awaits a stage or the opening of a test part, it SHALL reject one.

#### Scenario: Answer given before a suspension
- **WHEN** a session is suspended 10 seconds after the candidate began its second item, a host applies an answer to the first and one to the second 30 seconds later, and the session is resumed and the second submitted 5 seconds after that
- **THEN** both items hold their answers, and the duration of the second is 15 seconds

### Requirement: Intervals excluded from time
The library SHALL exclude from every duration and time limit the intervals during which a session is suspended or awaits a stage of an adaptive section, as entry INT-006 of the interpretation record reads the time limits of the QTI 3.0.1 XSD. The wait for a stage SHALL NOT put off the close of a scheduled test part (`specs/kernel/candidate-session` "Test part ended at its close").

#### Scenario: Suspended interval
- **WHEN** a session with a 60-minute maximum is suspended after 20 minutes for 15 minutes and then resumed
- **THEN** 40 minutes remain when it resumes

#### Scenario: Waiting for an adaptive stage
- **WHEN** a session waits 2 minutes for the next stage of an adaptive section
- **THEN** the section's duration does not include those 2 minutes

#### Scenario: Waiting for an adaptive stage in a scheduled test part
- **WHEN** a session waits 5 minutes for a stage in a test part whose maximum time is 40 minutes and which is scheduled to close 55 minutes after the session entered it
- **THEN** 40 minutes of the part's maximum time remain, and the part closes 50 minutes later at the latest

### Requirement: Outcome processing
The library SHALL declare test-level outcome variables and execute outcome processing, supporting every outcome rule and expression QTI 3.0.1 permits within outcome processing except the vendor-defined `qti-custom-operator`, including aggregation across item sessions, item weights, variable mappings, and the durations of the test, its parts, and its sections.

#### Scenario: Total score
- **WHEN** outcome processing sets the test `SCORE` to the sum of the `SCORE` of all items, and three items have scores 1, 0, and 2
- **THEN** the test `SCORE` is 3

#### Scenario: Weighted aggregation
- **WHEN** outcome processing sums item scores using a named weight, and an item with score 2 declares that weight as 0.5
- **THEN** that item contributes 1 to the sum

#### Scenario: Weight in tenths
- **WHEN** an item with score 3 declares the weight 0.1, and outcome processing compares the weighted score with 0.3
- **THEN** the two are equal, as entry INT-119 of the interpretation record computes with decimals

#### Scenario: Number correct of an item without response variables
- **WHEN** outcome processing counts the correct items of a section holding an item that declares no response variable and a question answered correctly
- **THEN** the count is 1, since an item without response variables is neither correct nor incorrect, as entry INT-080 of the interpretation record reads it

#### Scenario: Aggregation over a section
- **WHEN** outcome processing counts correct items within a named section
- **THEN** only item sessions belonging to that section are counted

#### Scenario: Correct and mapped response of an item
- **WHEN** outcome processing reads the correct response of `I1.RESPONSE`, or maps `I1.RESPONSE` by the mapping or the area mapping the item declares for it
- **THEN** each gives what the same expression gives in the item's own response processing

### Requirement: Responses outcome processing reads
While the candidate is at an attempt at an item that has not ended, or ended without counting, the library SHALL give the expressions of the test the item's responses as last submitted, as entry INT-095 of the interpretation record reads "When looking up the value of a response variable it always takes the value assigned to it by the candidate's last submission. Unsubmitted responses are not available during expression evaluation" (QTI 3.0.1 information model, section 2.11.1.2).

#### Scenario: Answer changed after it was submitted
- **WHEN** a candidate submits a correct answer to an item that allows further attempts, changes it to a wrong one without submitting it, and submits another item correctly
- **THEN** outcome processing counts 2 correct items, and 1 once the wrong answer is submitted

### Requirement: Responses before the first submission
While the candidate is at an attempt at an item that has not ended, or that ended without counting, the library SHALL give the expressions of the test NULL for the item's responses before the first submission, and SHALL count the item as presented and neither as responded nor as correct or incorrect, so that no test feedback tells of an answer the candidate has not submitted.

#### Scenario: Correct answer not submitted
- **WHEN** a candidate answers one item of a nonlinear test part correctly without submitting it and submits another, and outcome processing counts the items presented, responded, correct, and incorrect
- **THEN** only the first count includes the first item until it is submitted or the test ends

### Requirement: Variables of an item selected with replacement
An expression that names a variable of an item reference selected more than once, such as `I1.SCORE`, SHALL take it from the last instance presented where the test part submits its items together, and SHALL be NULL otherwise; `I1.2.SCORE` names that of the second instance.

#### Scenario: Last instance of two
- **WHEN** a section of a test part that submits simultaneously selects `I1` twice with replacement, the candidate answers the second alone correctly, and the test ends
- **THEN** `I1.SCORE` and `I1.2.SCORE` are 1 and `I1.1.SCORE` is 0

#### Scenario: Instance never presented
- **WHEN** the section selects `I1` three times, the candidate answers the second correctly, and the test ends before the third is presented
- **THEN** `I1.SCORE` is 1

### Requirement: Test feedback
The library SHALL determine which test feedback of the test and of each test part is visible from the test outcome values, and SHALL report feedback with access `during` after each outcome processing and feedback with access `atEnd` when the test part or test ends, each with its printed variables resolved against the test's outcome values at the moment it is reported, as an item's are against the item session's (`specs/qti/item-processing` "Presented content").

#### Scenario: Feedback during the test
- **WHEN** a test part declares `during` feedback shown when the outcome `SCORE` is at least 5, and outcome processing after the third item sets `SCORE` to 6
- **THEN** that feedback is reported as visible after that outcome processing

#### Scenario: Feedback at the end of the test
- **WHEN** a test declares `atEnd` feedback shown when the outcome `PASS` is true, and the test ends with `PASS` true
- **THEN** that feedback is reported as visible at the end of the test and was not reported earlier

#### Scenario: Score printed at the end of the test
- **WHEN** a test declares `atEnd` feedback, shown when `PASS` is true, that reads "Your score: " followed by `<qti-printed-variable identifier="SCORE"/>`, and the test ends with `SCORE` 87 and `PASS` true
- **THEN** the feedback as reported reads "Your score: 87"

#### Scenario: Score printed during the test
- **WHEN** a test part declares `during` feedback, shown when `SCORE` is at least 5, that prints `SCORE`, and outcome processing after the third item sets `SCORE` to 6
- **THEN** the feedback reported after that outcome processing reads 6 where `SCORE` is printed

### Requirement: Test feedback that rests on an awaited score
The library SHALL NOT report test feedback that an outcome shows or hides, or that prints one outside the feedback inside it, while that outcome rests on an external score still awaited ("Outcomes that rest on an awaited score"). The same SHALL hold of each feedback inside test feedback or a rubric block, by itself.

#### Scenario: Feedback that rests on an awaited score
- **WHEN** a test ends with an essay still to be scored, whose score decides `PASS`, and declares `atEnd` feedback shown when `PASS` is true and other `atEnd` feedback hidden when it is
- **THEN** neither is reported, and once the essay is scored the one that `PASS` then shows is

#### Scenario: Verdict that rests on an awaited score
- **WHEN** a test ends with an essay still to be scored, whose score decides `GRADE`, and its `atEnd` feedback, which another outcome shows, holds two verdicts, one shown and one hidden when `GRADE` is `passed`
- **THEN** the feedback as reported holds neither, and once the essay is scored the one that `GRADE` then shows

### Requirement: Feedback inside test feedback and rubric blocks
Of the `qti-feedback-inline` and `qti-feedback-block` elements inside test feedback, or inside a rubric block of a test, a test part, or a section, the library SHALL give those that the test's outcome values show when the content is shown, and nothing of the others, nor a catalog that only they refer to.

#### Scenario: Two verdicts in one feedback
- **WHEN** the `atEnd` feedback of a test holds "You have passed." in a `qti-feedback-inline` shown when the outcome `GRADE` is `passed`, and "You have failed." in one hidden when it is, and the test ends with `GRADE` `passed`
- **THEN** the feedback as reported holds "You have passed." and nothing of the other

#### Scenario: Verdict in a rubric block
- **WHEN** the rubric block of section `S2` holds those two elements, and a candidate comes to `S2` before `GRADE` is `passed`
- **THEN** the rubric block holds "You have failed." and nothing of the other

#### Scenario: Card of a verdict that is not shown
- **WHEN** each of the two refers to a catalog of the feedback whose card holds it to be spoken
- **THEN** the feedback as reported holds the catalog of the one shown alone

### Requirement: Outcome printed in a rubric block of a test
The library SHALL print the test outcome that each `qti-printed-variable` of a rubric block of a test, a test part, or a section names, in the block's content or after it, as the outcome is when the block is shown, and SHALL print nothing in the place of one that rests on an external score still awaited ("Outcomes that rest on an awaited score").

#### Scenario: Points so far
- **WHEN** the rubric block of section `S2` holds "Points so far:" and `<qti-printed-variable identifier="SCORE"/>`, and a candidate comes to `S2` with a `SCORE` of 1
- **THEN** the rubric block reads "Points so far: 1"

#### Scenario: Points inside a sentence
- **WHEN** the rubric block holds the two in a paragraph, followed by "of 10."
- **THEN** the paragraph reads "Points so far: 1 of 10."

#### Scenario: Points of an essay still to be scored
- **WHEN** a rubric block prints an outcome to which an essay already submitted counts
- **THEN** the rubric block shows its content alone, and once the essay is scored the outcome after it

### Requirement: Test completion
The library SHALL end a test session when its last test part ends, when the candidate ends it, when a branch rule exits the test, when its caller terminates it, or when the test's maximum time elapses, except as "End of a timed unit that allows late submission" states. On ending, the library SHALL close every item session, process the responses that have not been processed, and run outcome processing. An ended session SHALL accept no candidate input.

#### Scenario: Test ended early by the candidate
- **WHEN** a candidate ends a test with unanswered items
- **THEN** every item session is closed, unanswered items are processed with no response, and the test outcomes are computed

#### Scenario: Move after the end of the test
- **WHEN** a candidate who has ended a test requests its first item
- **THEN** the library rejects the request, and the session has no position

#### Scenario: Test terminated by the caller
- **WHEN** the caller terminates a session at the second of three items, with a response held for the second
- **THEN** the session ends, the response to the second item is processed, every item session is closed, and the test outcomes are computed

#### Scenario: Test's maximum time elapsed
- **WHEN** the 30-minute maximum time of a test elapses while the candidate is at its fourth item
- **THEN** the session ends, every item session is closed, and the test outcomes are computed

### Requirement: Outcomes after the session has ended
The library SHALL accept, into an ended test session, values for externally scored outcomes, all or none of those supplied together, and the re-evaluated outcomes of an item, and SHALL rerun outcome processing once so that the test outcomes reflect them. It SHALL NOT change which items the session presented.

#### Scenario: External score after the test
- **WHEN** an external score is supplied for an item of an ended session whose test `SCORE` sums the item scores
- **THEN** the test `SCORE` includes the supplied score

#### Scenario: Scores supplied together
- **WHEN** external scores of two outcomes are supplied together into an ended session, the second an integer for an outcome declared a float
- **THEN** the library rejects both, and the session is unchanged

#### Scenario: Re-evaluated item
- **WHEN** an item's outcomes are replaced by those of a re-evaluation
- **THEN** the test outcomes are recomputed and the list of presented items is unchanged

### Requirement: Annulled item
Each instance of an annulled item that the candidate was given, opened or not, SHALL have the `normal-maximum` of its `SCORE`, whatever was answered, and the default of any other outcome, and SHALL count as right. One that a pre-condition or a branch rule passed over SHALL be scored as if the item were not annulled. An item with an externally scored outcome, whose response processing sets no `SCORE` with a `normal-maximum`, or sets another number too, such as a penalty, SHALL NOT be annulled.

#### Scenario: Item annulled for each candidate it was given to
- **WHEN** an item worth 5 points is annulled in a test that sums its items' scores and counts those right, and one candidate answered it right, one wrong, one left it empty, and one ended the test before it
- **THEN** each has its 5 points, and it counts as right for each

#### Scenario: Annulled item that declares its difficulty
- **WHEN** that item also declares a `DIFFICULTY` of 0.5 with a `normal-maximum` of 3, which no rule sets
- **THEN** its `DIFFICULTY` is 0.5 for each candidate still

#### Scenario: Annulled item on another route
- **WHEN** a pre-condition passed over the item that is annulled
- **THEN** the candidate has no point of it, and it does not count as right for them

#### Scenario: Annulled item behind a gate
- **WHEN** a branch rule of the last item of a test part ends the test for whoever has no point, the item of the next part is annulled, and of two candidates without a point one goes on from that last item and the other ends the test there
- **THEN** neither has a point of the annulled item

#### Scenario: Annulled item whose processing stopped
- **WHEN** an item worth 5 points is annulled for a candidate who answered it after its template processing stopped (`specs/qti/item-processing` "Stopped processing is said"), and a version whose template processing stops too then takes the place of the annulment
- **THEN** the annulment gives the candidate 5 points and names no processing that stopped, and the version names template processing again

#### Scenario: Item that names no greatest score
- **WHEN** an item whose response processing sets a `SCORE` without a `normal-maximum`, one whose `SCORE` a person gives, one that sets no number, and one that sets a `PENALTY` beside its `SCORE`, both with a `normal-maximum`, are to be annulled
- **THEN** each is refused, the first two naming `SCORE`, and the last `PENALTY`

### Requirement: Outcomes of a re-evaluated item
Outcome processing SHALL read of a re-evaluated item what the version it was re-evaluated against declares: its correct responses, default values, and normal bounds. The library SHALL reject a version with which the test cannot run, as where a rule reads what it lacks, and one that lacks, or declares with another cardinality or base type, an outcome variable of the item delivered or a template variable to which the test gives a default (INT-082). An outcome of an identifier may be lacking.

#### Scenario: Correct answers counted after the key is corrected
- **WHEN** a candidate answers `A` to an item whose correct response is `B`, in a test that sets `CORRECT` by `qti-number-correct`, and the item is re-evaluated against a version whose correct response is `A`
- **THEN** `CORRECT` is 1

#### Scenario: Points of a response the test maps
- **WHEN** a test's outcome processing maps the response `I1.RESPONSE`, and the item is re-evaluated against a version whose `qti-mapping` gives the candidate's answer 2 points instead of 1
- **THEN** the test counts 2 points

#### Scenario: Version that renames the score
- **WHEN** a test sums the `SCORE` of its items through `qti-test-variables`, and re-evaluation is requested against a version of one that declares `POINTS` in place of `SCORE`
- **THEN** the library rejects the version, naming the item reference and `SCORE`, and the session is unchanged

#### Scenario: Version without the explanation
- **WHEN** an item shows its explanation by the outcome `FEEDBACK`, and is re-evaluated against a version that has another correct response, no explanation, and no `FEEDBACK`
- **THEN** it has the score of that response, unless a rule of the test reads `I1.FEEDBACK`, when the library rejects the version

#### Scenario: Version that retypes a variable with a template default
- **WHEN** a test gives the integer template variable `POINTS` of `I1` the default 5, and re-evaluation is requested against a version of `I1` that declares `POINTS` as a float
- **THEN** the library rejects the version, naming the item reference and `POINTS`, and the session is unchanged

### Requirement: Re-evaluation of each instance of an item
The library SHALL re-evaluate the instances of an item that a session presents more than once one after another, each from the item delivered, against any version that it takes for the first.

#### Scenario: Item drawn twice corrected by a version with another outcome
- **WHEN** a candidate answers `A` to both instances of an item whose correct response is `B`, and each is re-evaluated in turn against a version whose correct response is `A` and that declares the outcome `BONUS` besides
- **THEN** both are scored by the version, and the test counts both

### Requirement: Re-evaluation with another scoring
The runtime SHALL evaluate a test session again with the scoring of another version of its test, which is its outcome declarations, its outcome processing, and the weights, variable mappings, and categories of its item references, over the outcomes its items have, which SHALL stay as they are.

#### Scenario: Corrected table over an item that draws
- **WHEN** an ended test session with an item whose response processing drew the outcome `DRAWN` at random is evaluated again with a corrected conversion table
- **THEN** the test has the score the corrected table gives, and the item keeps its `DRAWN`

### Requirement: Numbers that outcome processing draws
Each run of a session's outcome processing SHALL draw the same random numbers, so that a run that a score or a re-evaluation brings changes no outcome that rests on neither.

#### Scenario: Number drawn before a score
- **WHEN** outcome processing sets `N` to a random integer from 1 to 1,000,000, and an external score is supplied for another outcome after the test has ended
- **THEN** `N` keeps its value, as it does when an item is re-evaluated against the version that scored it

#### Scenario: Number drawn before a pre-condition that draws
- **WHEN** outcome processing sets `N` so after each of two submissions, between which a pre-condition draws a random number
- **THEN** `N` has the same value after both

### Requirement: Outcomes that rest on an awaited score
The library SHALL name the test outcomes whose value, as the last outcome processing left it, rests on an external score still awaited, as its rules show, whatever that score may be: each that awaits its own, each whose value was read from one, by itself, through another outcome of the item or of the test, or through `qti-test-variables`, and each that a rule sets where one decides whether the rule runs or whether processing has stopped. An item never attempted SHALL count as awaiting none.

#### Scenario: Essay beside a choice
- **WHEN** a session ends with a choice answered rightly and an essay answered and not scored, in a test whose `READING` is the choice's score, `WRITING` the essay's, `SCORE` their sum, and `PASS` whether that is at least 1
- **THEN** `WRITING`, `SCORE`, and `PASS` rest on an awaited score, `READING` does not, and none does once the essay is scored

#### Scenario: Marks that an item adds to its score
- **WHEN** a session ends with an item whose response processing adds the awaited score of its essay to that of its choice, in a test whose `SCORE` is the item's sum and whose `CHOICES` is the score of the choice
- **THEN** `SCORE` rests on an awaited score and `CHOICES` does not

#### Scenario: Marks of an item that may be tried again
- **WHEN** that item allows two attempts, and the candidate submits it once
- **THEN** `SCORE` rests on an awaited score and `CHOICES` does not

#### Scenario: Essay never attempted
- **WHEN** a candidate ends that test without opening the essay
- **THEN** no test outcome rests on an awaited score

#### Scenario: Values that the least and the greatest score share
- **WHEN** one outcome is the difference of two awaited scores of at most 5, and another is whether one of them is at least 2 and below 4
- **THEN** both rest on an awaited score

#### Scenario: Score below the one it starts with
- **WHEN** one outcome is whether an awaited score from -5 to 5 is at least 0, and another is whether one of at most 5 is exactly 3
- **THEN** both rest on an awaited score

#### Scenario: Scores read across the items of a category
- **WHEN** one outcome sums the essay's score over the items of the essay's category, and another over every other item, among them a second essay never opened
- **THEN** only the first rests on an awaited score

#### Scenario: Awaited score that decides which rules run
- **WHEN** a condition that reads an awaited score sets one outcome where it is true and another where it is not, or stops processing before a third is set
- **THEN** each of the three rests on an awaited score, and an outcome set before the condition does not

#### Scenario: Outcome set again from settled values
- **WHEN** a rule sets an outcome to an awaited score, and a later one sets it to a constant
- **THEN** the outcome does not rest on an awaited score

### Requirement: Outcomes that rest on processing that stopped
An item attempted whose template or response processing stopped (`specs/qti/item-processing` "Stopped processing is said") SHALL count as awaiting each score its processing gives, and where the outcome processing of the test stopped, the library SHALL name every test outcome as one that rests on an awaited score, since none is a score of the responses.

#### Scenario: Choice whose processing stopped
- **WHEN** the response processing of the choice of "Essay beside a choice" stops, and the candidate ends that test without opening the essay
- **THEN** `READING`, `SCORE`, and `PASS` rest on an awaited score, and `WRITING` does not

#### Scenario: Outcome processing that stopped
- **WHEN** the candidate ends that test without opening the essay, and its outcome processing stops
- **THEN** all four outcomes rest on an awaited score

### Requirement: Outcomes drawn while a score is awaited
While a session awaits a score, the library SHALL name an outcome read from a number drawn at random as one that rests on it, since the score may decide what a rule before it draws.

#### Scenario: Number drawn while a score is awaited
- **WHEN** an outcome is set to a number drawn at random, in a test with an essay not scored
- **THEN** the outcome rests on an awaited score

### Requirement: Saved and restored sessions
The library SHALL save a test session at any point in a versioned form, made of a test-level part and, for each item, an instance part and an item session part, and SHALL restore it to a session that behaves as the original for every subsequent input. Every later release SHALL restore a session saved by an earlier one, preserving every decision already made: selection, ordering, shuffling, and template values.

#### Scenario: Restore mid-test
- **WHEN** a session is saved after five responses, restored, and both the original and the restored session receive the same further inputs
- **THEN** both sessions end with identical variables and outcomes

### Requirement: Test-level part of constant size
An item's instance part, which holds the item's seed and which no input changes, SHALL be a part of its own, and SHALL NOT repeat the item's reference, which the caller stores beside the item's parts. The test-level part SHALL name no item but one that time was granted to, and its size SHALL NOT grow with the number of items: of the plan, it records the number of items and positions, as the start and end of each run given to the candidate.

#### Scenario: Test-level part of a shorter test
- **WHEN** a session of a test without adaptive sections and a session of the same test without one of its item references are created with the same seed and saved
- **THEN** their test-level parts differ only in the number of items of the plan and in the end of the run given, one fewer for the shorter test, whose session has one item fewer

### Requirement: Restoring some of the items
The library SHALL restore a saved test session with the parts of only the items an input needs, and SHALL reject one that needs another, leaving the session as it was. A submission, or a move submitting the item left, needs every item of a test with `during` feedback, a rubric block that reads an outcome, a pre-condition, a branch rule, a template default, an adaptive section, a time limit allowing late submission, or an outcome rule that draws a random number or may pass the work of a run.

#### Scenario: Input needing an item not restored
- **WHEN** a session of a three-item test is restored with only its second item, and the candidate begins the first item
- **THEN** the library rejects the input, naming the first item, and the session is unchanged

### Requirement: Item at the candidate's position restored
While the candidate interacts, the items of a session restored with some of its items SHALL include the item at the candidate's position, whose sections' time limits the session checks; the library SHALL reject a saved session restored without it.

#### Scenario: Restore without the current item
- **WHEN** a session of a three-item test whose candidate interacts with the first item is restored with only its second item
- **THEN** the library rejects the saved session, naming the first item's position

### Requirement: Submission with some of the items
In a test that neither reads its outcomes before it ends nor has an earlier run of outcome processing that can change what a later one gives ("Restoring some of the items"), a session restored with only the items submitted, left, and reached SHALL take a submission, or a move that submits the item left, and outcome processing SHALL run when the test part ends, with the outcomes of a session that holds every item.

#### Scenario: Submission of a session restored with some items
- **WHEN** each input to a session of a linear three-item test, whose outcome processing sums the items' `SCORE`, is made to the session restored with only the items the input needs, a move submitting the item left, and the test is then ended
- **THEN** the session equals one that held every item throughout, its outcomes and the state of its random source included

### Requirement: Restoring against the test's content
The library SHALL restore a saved test session only with the content of its test, and SHALL reject a saved session that names an item reference, section, or test part the content lacks or names as another kind, or whose test outcomes, but for those a CAT engine set undeclared, differ from the test's declarations in the ways `specs/qti/item-processing` "Restoring against the item" rejects for an item's variables. It SHALL restore each item session as that requirement states.

#### Scenario: Saved session naming an item the test lacks
- **WHEN** a session saved at the item reference `q4` is restored with the content of a test that has no item reference `q4`
- **THEN** the library rejects the restore, naming `q4`, and no session exists

#### Scenario: Saved session naming a section as an item reference
- **WHEN** a session saved at the item reference `s1` is restored with the content of a test in which `s1` identifies a section
- **THEN** the library rejects the restore, naming `s1`, and no session exists

#### Scenario: Saved test outcome the test does not declare
- **WHEN** a session saved with the test outcome `BONUS` is restored with the content of a test that declares no `BONUS`
- **THEN** the library rejects the restore, naming `BONUS`, and no session exists

#### Scenario: Saved test outcome of another base type
- **WHEN** a session saved with the test outcome `SCORE` holding an integer is restored with the content of a test that declares `SCORE` with the base type `float`
- **THEN** the library rejects the restore, naming `SCORE`, and no session exists

#### Scenario: Saved session lacking a test outcome
- **WHEN** a session saved without a value of the test outcome `SCORE` is restored with the content of a test that declares `SCORE`
- **THEN** the library rejects the restore, naming `SCORE`, and no session exists

### Requirement: Restoring supplied context values
The library SHALL restore the context values supplied for a session as its test and the items delivered declare them, whatever a version that corrects an item declares.

#### Scenario: Context value that a corrected item declares otherwise
- **WHEN** a session whose caller supplied a string for a context variable that one item alone declares is saved after that item was re-evaluated against a version that declares it as an integer, or not at all
- **THEN** the session is restored with the content that carries the version

### Requirement: Items restored in the test's order
Where the content fixes the order of the items, because no section of it selects, shuffles, or is adaptive, the library SHALL reject a saved session that places an item reference at another position than the content, and, when every item is restored, one that lacks an item of the content.

#### Scenario: Saved session presenting an item at another position
- **WHEN** a session of a test whose items are `i1`, `i2`, and `i3`, in a section that neither selects nor shuffles, is restored with `i1` saved at the second position
- **THEN** the library rejects the restore, naming `i1`, and no session exists

#### Scenario: Shuffled session restored
- **WHEN** a session of a test whose section shuffles its items `I1` to `I4` presents them out of document order, and is saved and restored with every item
- **THEN** the restored session presents the items in the saved order

#### Scenario: Saved session lacking an item
- **WHEN** a session of a test whose items are `i1`, `i2`, and `i3`, in a section that neither selects nor shuffles, is restored with every item, and the saved session holds no item at the third position
- **THEN** the library rejects the restore, naming `i3`, and no session exists

### Requirement: Items restored against the saved plan
Whatever the content, the library SHALL reject a saved session that lacks an item of its own plan, every item restored, or that is restored with a plan of another number of items.

#### Scenario: Saved session lacking its last item
- **WHEN** a session of a test whose section shuffles its items is saved, its last item's parts are removed, and it is restored with every item
- **THEN** the library rejects the restore, naming the position of the missing item, and no session exists

### Requirement: Session whose walk cannot be restored
The library SHALL reject an open saved session whose test parts, adaptive sections, or position stand in an order the candidate's walk through the test cannot give. It SHALL restore the session on request as terminated at its last input: each item session closed with the responses it holds, the test's outcomes computed from them, and no time counted since. It SHALL restore a session that has ended whatever that order, which no input to it reads.

#### Scenario: Open session with its test parts out of order
- **WHEN** a candidate has answered an item of each of the two parts of a test, and the saved session places the second part's item before the first's
- **THEN** the library rejects the restore, and restores the session as ended with the outcomes that a termination of the original gives; saved, the ended session restores

### Requirement: Session restored as ended without a part
Asked to restore a session as ended, the library SHALL put another in the place of each part that does not restore, and name the part and why: for an item session, one closed after an attempt without responses, whose response processing stopped if it scores any; for the test-level part, one that gave the candidate every item, and whose outcome processing stopped (`specs/qti/item-processing` "Stopped processing is said"). It SHALL reject a session whose plan its content does not give.

#### Scenario: Session of an item that does not restore
- **WHEN** a candidate has answered both items of a test right, and the saved session of the first is of a version no library writes
- **THEN** the session restored as ended scores the second item alone, names the first item's response processing as stopped, and refuses to re-evaluate that item against a version

#### Scenario: Test-level part that does not restore
- **WHEN** a candidate has answered both items of a test right, and the test-level part of the saved session names a section the test lacks
- **THEN** the session restored as ended scores both items, and says that outcome processing stopped until the outcomes are processed again

### Requirement: Item whose responses are lost
The library SHALL run no response processing that scores a response of an item whose session does not restore, and SHALL reject a version of it that is not annulled: either would score it as unanswered. Where the item takes a response, each test outcome read from its responses, built-in variables, outcomes only a CAT engine may set, or a count that may hold it SHALL rest on an awaited score until the item is annulled or, where it scores no response and declares external scores, has each of them.

#### Scenario: Counts of an item whose responses are lost
- **WHEN** a candidate has answered right both items of a test that sums their scores and has an outcome for each `qti-number-*` count, the session restored as ended lacks that of the first, and that item is then annulled
- **THEN** the sum and each count but `qti-number-selected` rest on an awaited score before the annulment and none does after it, and both items count as right

#### Scenario: Mark beside a lost answer
- **WHEN** the `SCORE` of that first item adds the mapped points of its choice to the `ESSAY` that a person gives, and `ESSAY` is given 3
- **THEN** the item's response processing stays named as stopped, its `SCORE` and the test's sum rest on an awaited score, and the item cannot be annulled ("Annulled item")

#### Scenario: Lost essay that a person marks
- **WHEN** the `SCORE` of that first item is `ESSAY` alone, and `ESSAY` is given 3
- **THEN** the count of items answered rests on an awaited score before the mark, and after it the item's `SCORE` is 3 and no outcome of the test does

#### Scenario: Lost answer that the test scores itself
- **WHEN** a test of two choices without response processing gives a point for each `RESPONSE` that is right, both are answered right, the session restored as ended lacks the first, and that item is then annulled by a version worth 5 points
- **THEN** no processing of the item is named as stopped, the test's sum rests on an awaited score before the annulment, and it does not after it

#### Scenario: Lost outcome of a CAT engine
- **WHEN** a CAT engine gives each of the two items of its section 3 `POINTS`, which they do not declare, the test sums the `POINTS` of its items, and the session restored as ended lacks that of the first
- **THEN** the sum is 3 and rests on an awaited score, with response processing in the items or without, and does not where the session lacks that of an item of another section

#### Scenario: Lost answer that nothing scores
- **WHEN** no outcome of that test reads a `RESPONSE`
- **THEN** none of them rests on an awaited score

#### Scenario: Lost page of instructions
- **WHEN** the first item of a test that sums the scores and counts the items answered is a page of instructions, without a response or an outcome, the second is answered right, and the session restored as ended lacks that of the page
- **THEN** no processing of the page is named as stopped, the test's sum is that of the second item, and neither the sum nor the count rests on an awaited score

### Requirement: Deterministic execution
Test processing SHALL be a pure function of the test and its items, the sequence of inputs, and the supplied timestamps, context, additional testing time, and random seed: the same inputs SHALL produce the same session state and outcomes.

#### Scenario: Replaying a test session
- **WHEN** a test that selects 4 of its 10 item references and shuffles them is processed twice with identical inputs, timestamps, context, and seed
- **THEN** both sessions present the same items in the same order and end with identical variables

### Requirement: Session of an item never reached
A saved test session SHALL hold no item session part for an item the candidate was never at, unless its template defaults were evaluated when its test part began or it was re-evaluated after it closed. Restored, its session SHALL be the initial one its instance gives, and closed, processed with no response, once the test, its test part, or a section that holds it has ended.

#### Scenario: Test ended before its last item
- **WHEN** a candidate ends a test of three items at its first, and the session is saved and restored
- **THEN** the saved form holds the item session part of the first item alone, and the restored session reports the sessions of all three closed, the two never reached with the outcomes response processing gives without a response

### Requirement: Externally scored test outcomes
A test outcome declared `human` or `externalMachine` SHALL hold, through each outcome processing, the value its external score gave it, NULL included, and its default until one is given: the library SHALL reset it to that value where QTI 3.0.1 resets the test's outcomes to their defaults (information model, section 2.9), and SHALL leave it at that value whatever an outcome rule sets, since its value "is produced by human or by machine scoring" (section 4.5.10).

#### Scenario: Rules read the external score
- **WHEN** a test declares `PU_STD` and `PK_STD` `externalMachine` and sets `TOTAL` to their sum, and external scores of 541.29 and 612.40 are supplied into the ended session
- **THEN** outcome processing runs again and `TOTAL` is 1153.69, and `PU_STD` is still 541.29

#### Scenario: Outcome a CAT engine has set
- **WHEN** a CAT engine has set `THETA`, which the test declares `externalMachine`, and the test ends
- **THEN** `THETA` awaits no external score

#### Scenario: Before the external score
- **WHEN** a test declares `ESSAY` `human` with the default 2, and an outcome rule sets it to 10 before any score is supplied
- **THEN** `ESSAY` is still 2, and the rules after that one read 2

#### Scenario: Rule that sets an externally scored outcome
- **WHEN** an outcome rule sets `PU_STD` to 10 after an external score of 541.29 was supplied
- **THEN** `PU_STD` is 541.29 after outcome processing
