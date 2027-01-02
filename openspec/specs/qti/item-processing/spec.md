# qti/item-processing Specification

## Purpose

Executes one item session: template processing, response validation, response processing across attempts at the item, outcome variables, and feedback.

## Requirements

### Requirement: Item session lifecycle
The library SHALL maintain an item session through the QTI states `initial`, `interacting`, `suspended`, and `closed`, and SHALL maintain the built-in variables `numAttempts`, `duration`, and `completionStatus` as QTI 3.0.1 defines them. Where an item allows a further attempt, the next SHALL begin when its caller begins it, or by itself with the first response, play, or submission after the last ended.

#### Scenario: First attempt begins
- **WHEN** an attempt at the item begins on an item session in the `initial` state
- **THEN** the session is `interacting`, `numAttempts` is 1, and `completionStatus` changes from `not_attempted` to `unknown`

#### Scenario: Next attempt without a beginning
- **WHEN** an attempt at an item that allows a further one has ended, and the candidate answers, plays a medium, or submits again
- **THEN** `numAttempts` is 2

#### Scenario: Closed session
- **WHEN** responses are submitted to a `closed` item session
- **THEN** the library rejects them and the session is unchanged

#### Scenario: Suspended interval in an item session
- **WHEN** a session is interacting for 40 seconds, suspended for 60 seconds, and interacting for a further 20 seconds
- **THEN** `duration` is 60 seconds, since a suspended interval is excluded as entry INT-006 of the interpretation record reads it

### Requirement: Template processing
When an item session is created, the library SHALL execute the item's template processing to assign template variables, default values, and correct responses, supporting every template rule and expression QTI 3.0.1 permits except the vendor-defined `qti-custom-operator`, deriving every random value from the supplied seed, and honouring template defaults supplied by the test.

#### Scenario: Randomised operands
- **WHEN** an item declares template variables `A` and `B` set by random integers and a correct response computed as their sum
- **THEN** the session holds values of `A` and `B` determined by the seed and a correct response equal to their sum

#### Scenario: Template default from the test
- **WHEN** `A` is declared with the default 3 and the item reference in the test supplies a template default of 5 for `A`
- **THEN** `A` starts at 5

### Requirement: Template constraints
When a template constraint is false, the library SHALL set the template variables to their defaults and restart template processing, running the rules preceding the constraint at most 100 times in all, the number the QTI 3.0.1 XSD's documentation of `qti-template-constraint` gives. When the constraint is still false after the 100th run, the library SHALL keep the declared defaults and continue with the rule after the constraint.

#### Scenario: Failing template constraint
- **WHEN** template processing draws `A` and `B` and then requires that they differ, and the values first drawn are equal
- **THEN** template processing restarts and draws again until `A` and `B` differ

#### Scenario: Constraint that never holds
- **WHEN** template processing sets `A` to a random integer from 1 to 5, `A` is declared with the default 3, and a constraint requires `A` to exceed 10
- **THEN** the rule setting `A` runs 100 times, after which `A` is 3 and template processing continues with the rule after the constraint

### Requirement: Context variables
The library SHALL make available to expressions the built-in `QTI_CONTEXT` record, with its `testIdentifier`, `candidateIdentifier`, and `environmentIdentifier` fields, and any declared context variables, with the values the caller supplies, or else the defaults that the version of the item declares.

#### Scenario: Expression reading the candidate identifier
- **WHEN** response processing reads `QTI_CONTEXT.candidateIdentifier`
- **THEN** it obtains the value the caller supplied for the session

### Requirement: Seeded shuffling
For an interaction with `shuffle="true"`, the library SHALL derive the presentation order from the supplied seed when the session is created, SHALL keep choices marked `fixed` in their authored positions, and SHALL score responses independently of presentation order.

#### Scenario: Fixed choice stays in place
- **WHEN** a choice interaction with four choices, the last marked `fixed`, is shuffled
- **THEN** the last choice remains last and the order of the others is determined by the seed

#### Scenario: Score independent of order
- **WHEN** the same correct response is scored in two sessions of one item whose seeds give different choice orders
- **THEN** both sessions give the same score

### Requirement: Response validation
The library SHALL reject a response whose value does not match the cardinality and base type of its response variable, or that the bound interaction cannot produce, for every interaction QTI 3.0.1 defines except the vendor-defined `qti-custom-interaction`. A rejected response SHALL leave the session unchanged. The library SHALL record a response of a text interaction without its empty strings, which are no response.

#### Scenario: Unknown choice identifier
- **WHEN** a response to a choice interaction names an identifier that is not one of its choices
- **THEN** the library rejects the response and the session is unchanged

#### Scenario: Too many associations
- **WHEN** three pairs are submitted to an associate interaction with `max-associations="2"`
- **THEN** the library rejects the response

#### Scenario: Field left blank
- **WHEN** an extended text interaction with `max-strings="2"`, bound to a container, receives the strings `Pluto`, an empty one, and `Ceres`
- **THEN** the response recorded holds `Pluto` and `Ceres`, and a response of empty strings alone is NULL

#### Scenario: Slider value off the step
- **WHEN** 7 is submitted to a slider interaction with bounds 0 to 10 and a step of 2
- **THEN** the library rejects the response

#### Scenario: Portable custom interaction
- **WHEN** a response to a portable custom interaction does not match the base type of its response declaration
- **THEN** the library rejects the response

### Requirement: Inputs that name what the item lacks
The library SHALL reject, leaving the session unchanged, an input given with another item than the session's, and one that names a variable the item does not declare for it: a play, the end of an attempt, an external score, a template default, or a context value. It SHALL reject a play or an end of an attempt through an interaction that is hidden, and an external score that is NULL or of another type than its outcome.

#### Scenario: Input with another item
- **WHEN** a session is given a response, a play, or a submission with an item that has the same variables and another identifier
- **THEN** the library rejects each and the session is unchanged

#### Scenario: Attempt ended through a hidden interaction
- **WHEN** an attempt is ended through an end-attempt interaction inside a feedback block that the outcomes hide
- **THEN** the library rejects it, and the attempt stays open

### Requirement: Constraint validation on request
When the effective item session control has `validate-responses` enabled, the library SHALL reject a request to end an attempt at the item whose responses violate an interaction's declared constraints, such as minimum choices, minimum associations, minimum strings, minimum plays, or a pattern mask.

#### Scenario: Minimum choices not met
- **WHEN** an attempt at the item is ended with one choice selected, `min-choices="2"`, and `validate-responses` enabled
- **THEN** the library rejects the request to end the attempt and identifies the interaction

#### Scenario: Validation not requested
- **WHEN** an attempt at the item is ended with one choice selected, `min-choices="2"`, and `validate-responses` disabled
- **THEN** the attempt at the item ends and response processing runs

### Requirement: Minimums while choices are hidden
When `validate-responses` is enabled, a minimum of choices above the number of choices the session shows SHALL require every choice shown, and neither a minimum of associations, nor the `match-min` of a choice, nor a required gap SHALL apply while the session hides a choice of the interaction, whose other choices may not allow the pairs, as entry INT-085 of the interpretation record reads them.

#### Scenario: Minimum choices above the choices shown
- **WHEN** an attempt at an item with `min-choices="3"`, whose template variables hide one of its three choices, is ended with both choices shown selected and `validate-responses` enabled
- **THEN** the attempt at the item ends and response processing runs

#### Scenario: Minimum associations with a gap hidden
- **WHEN** an attempt at a gap match item with `min-associations="2"`, whose template variables hide one of its two gaps, is ended with the gap shown filled and `validate-responses` enabled
- **THEN** the attempt at the item ends and response processing runs

#### Scenario: Required gap whose text is hidden
- **WHEN** an attempt at a gap match item with a required gap, whose template variables hide the one text that fits it, is ended with the gap empty and `validate-responses` enabled
- **THEN** the attempt at the item ends and response processing runs

### Requirement: File responses
For an interaction bound to a response variable of base type `file`, the library SHALL hold the response as a reference to a stored file with its name and media type, and SHALL reject a file whose media type the interaction does not accept, `image/*` among those it names standing for each image and `*/*` for any file (INT-136).

#### Scenario: Upload restricted to PDF
- **WHEN** a file of media type `image/png` is submitted to an upload interaction that accepts only `application/pdf`
- **THEN** the library rejects the response

#### Scenario: Upload of any type
- **WHEN** a file of media type `image/png` is submitted to an upload interaction whose `type` is `*/*`
- **THEN** the library accepts the response

### Requirement: Media play counts
For a media interaction, the library SHALL record the number of plays as the response value and SHALL enforce `max-plays`, of which "a value of 0 (the default) indicates that there is no limit" (QTI 3.0.1 information model, section 5.92.3).

#### Scenario: Play limit reached
- **WHEN** a third play is reported for a media interaction with `max-plays="2"`
- **THEN** the library rejects it and the response value remains 2

#### Scenario: Media without a play limit
- **WHEN** a third play is reported for a media interaction that declares no `max-plays`
- **THEN** the library accepts it and the response value is 3

### Requirement: Response processing templates
The library SHALL process the six standard response processing templates, `match_correct`, `map_response`, `map_response_point`, `CC2_match`, `CC2_match_basic`, and `CC2_map_response`, with the results QTI 3.0.1 defines, recognising each by the locations that entry INT-001 of the interpretation record lists. It SHALL process any other template as the response rules of the document its package supplies (`specs/qti/content-packages` "Response processing templates in the package").

#### Scenario: match_correct
- **WHEN** an item using `match_correct` receives the response equal to its correct response
- **THEN** `SCORE` is 1

#### Scenario: map_response with partial credit
- **WHEN** an item using `map_response` maps `A` to 1 and `B` to 0.5 with an upper bound of 1, and receives the response `{B}`
- **THEN** `SCORE` is 0.5

#### Scenario: Answer given twice in other letters
- **WHEN** an item using `map_response` maps the string `Phobos` to 1, ignoring case, and receives the strings `phobos` and `Phobos`
- **THEN** `SCORE` is 1

#### Scenario: map_response_point
- **WHEN** an item using `map_response_point` maps a circular area to 1 and receives a point inside that area
- **THEN** `SCORE` is 1

#### Scenario: Templates of Common Cartridge
- **WHEN** an item whose `MAXSCORE` is 100 names `CC2_match_basic`, whose package does not hold it, and receives the response equal to its correct response
- **THEN** `SCORE` is 100 and `FEEDBACKBASIC` is `correct`

#### Scenario: Template supplied by its package
- **WHEN** an item uses a template its package supplies, whose rules set `SCORE` to 0.5 when the response matches the correct response, and receives the correct response
- **THEN** `SCORE` is 0.5

### Requirement: Whether an item takes its rules from a template
An item that holds response rules of its own SHALL be scored by them alone, whatever `template` it names: "If both embedded rules and a template reference are supplied then the internal rules take precedence" (QTI 3.0.1 information model, section 4.1.20). An empty `template` SHALL name none (INT-129).

#### Scenario: Own rules beside a template
- **WHEN** an item without a mapping names `map_response`, and holds a rule that sets `SCORE` to 2 when the response matches the correct response, and receives the correct response
- **THEN** `SCORE` is 2

#### Scenario: Empty template
- **WHEN** an item whose `qti-response-processing` declares `template=""` and holds no rule is submitted
- **THEN** its session closes, and `SCORE` is 0 as it started

### Requirement: Full response processing
The library SHALL execute response processing written as explicit rules, supporting every response rule and every expression QTI 3.0.1 permits within response processing except the vendor-defined `qti-custom-operator`. Those QTI 3.0.1 permits exclude `qti-outcome-minimum`, `qti-outcome-maximum`, and `qti-test-variables`, which the XSD's Schematron rule `RULE GENERAL 1a` forbids in an item's response processing.

#### Scenario: Conditional scoring
- **WHEN** response processing sets `SCORE` to 2 if the response matches the correct response, to 1 if it is a member of a declared set of acceptable answers, and to 0 otherwise, and the candidate gives an acceptable answer
- **THEN** `SCORE` is 1

#### Scenario: Composite item
- **WHEN** an item with two interactions sums the mapped scores of both responses
- **THEN** `SCORE` equals the sum of the two mapped values

#### Scenario: Credits that add up to one
- **WHEN** the choices of a multiple response map to 0.1, 0.2, and 0.7, and the candidate selects all three, in any order
- **THEN** `SCORE` is 1, as entry INT-119 of the interpretation record computes with decimals

#### Scenario: Result at its threshold
- **WHEN** response processing compares 1 less 0.9 with 0.1, 3 times 0.1 with 0.3, 0.3 divided by 0.1 with 3, or 3 times the third of 1 with 1
- **THEN** each result equals the number it is compared with

#### Scenario: NULL operand
- **WHEN** a sum receives the operands 3 and NULL
- **THEN** the sum evaluates to NULL and processing continues

### Requirement: Work of one run of processing
The library SHALL stop a run of template, response, or outcome processing that would take more than 5,000,000 units of work, as entry INT-054 of the interpretation record counts them, and SHALL leave every variable the run sets as it was when the run began, so that no content holds up the service that runs it.

#### Scenario: Response processing without an end in sight
- **WHEN** a response is processed by rules that set an outcome and then match a costly pattern against it 65,536 times
- **THEN** processing stops, and the outcomes and `completionStatus` hold the values they had before the run

#### Scenario: Outcome processing without an end in sight
- **WHEN** a test ends whose outcome processing sets an outcome and then matches a costly pattern 65,536 times
- **THEN** processing stops, and the test's outcomes hold the values they had before the run

### Requirement: Stopped processing is said
The library SHALL say of an item session which of its processing, template or response, stopped at the bound of "Work of one run of processing" or of one pattern match, as entry INT-053 of the interpretation record gives it, and of a test session whether its last run of outcome processing did, so that no caller takes outcomes that no run set for a score. A submission before the last SHALL count only for an adaptive item, whose outcomes build on it. Of an annulled item it SHALL say neither.

#### Scenario: Match past its bound
- **WHEN** response processing matches 2,001 letters against a pattern of 1,000 positions that matches strings of any length, which takes more than the 2,000,000 one match may
- **THEN** processing stops, no outcome is set, and the session says that response processing stopped, until a version of the item with a pattern of one position scores it

#### Scenario: Stopped submission before another
- **WHEN** response processing stops at the first submission of an item and ends at the second
- **THEN** the session says that it stopped where the item is adaptive, and says nothing where it is not

### Requirement: Size of what processing builds
The library SHALL give NULL for a `qti-repeat` of more than 65,536 rounds, or that would hold more than 65,536 values, and SHALL print nothing for a variable whose text would take what the variables of one presentation print past 1 MiB, so that a few characters of content build no text or container without a bound.

#### Scenario: Repeat past its bound
- **WHEN** template processing sets one variable to the size of a `qti-repeat` of 65,536 rounds and another to that of one of 65,537
- **THEN** the first holds 65,536 and the second 0, the size of NULL

#### Scenario: Printed text past its bound
- **WHEN** an item prints twice a variable whose text takes 600,000 characters
- **THEN** the first is printed and the second prints nothing

### Requirement: String values read as their XSD types
The library SHALL read a string or URI value as its type in the XSD states: the content of a `qti-value` and a `map-key`, both `xs:normalizedString`, with each tab, line feed, and carriage return a space; the content of a `qti-base-value` and the values of a lookup table, all `xs:string`, as written.

#### Scenario: String base value kept as written
- **WHEN** response processing matches `<qti-base-value base-type="string">Mars&#9;Phobos</qti-base-value>` against the pattern `Mars\tPhobos`
- **THEN** the match is true, since the content of `qti-base-value` is an `xs:string`

#### Scenario: String value with its whitespace replaced
- **WHEN** response processing matches the correct response `<qti-value>Mars&#9;Phobos</qti-value>` against the patterns `Mars\tPhobos` and `Mars Phobos`
- **THEN** the second match alone is true, since the content of `qti-value`, like a `map-key`, is an `xs:normalizedString` whose tab is read as a space

### Requirement: Strings compared as a reader sees them
The library SHALL compare strings as a reader sees them (interpretations INT-121 and INT-122): in Unicode Normalization Form C, without the white space around them, with one space for that between two words, and without the characters that show nothing. It SHALL match a string against a pattern in the same form, but with its white space as it is. It SHALL record a response as it was given.

#### Scenario: Key on a line of its own
- **WHEN** the correct response of a text entry stands on a line of its own in its `qti-value`, as an XML formatter writes it, and the candidate's response is the same words
- **THEN** `match_correct` sets `SCORE` to 1

#### Scenario: Soft hyphen in a key
- **WHEN** a mapping gives points for `fotosintesis` with a soft hyphen in it, and the candidate types the word without one
- **THEN** `map_response` gives the points

#### Scenario: Word looked for in an answer
- **WHEN** `qti-string-match`, whose `substring` is true, looks for ` art `, with white space around it, in `Modern art` and in `A party`
- **THEN** it finds the word in the first alone

#### Scenario: Letter and accent typed as two characters
- **WHEN** the correct response is `Huế`, and the candidate's keyboard gives the last letter as `ê` and a combining acute accent
- **THEN** `match_correct` sets `SCORE` to 1, as `qti-string-match`, `qti-map-response`, and `qti-pattern-match` take the response for the one composed

### Requirement: Strings compared without regard to case
Where case does not count, the library SHALL take two strings for one that are a canonical caseless match of The Unicode Standard, as entry INT-134 of the interpretation record gives it.

#### Scenario: Answer in capital letters
- **WHEN** `qti-string-match`, told that case does not count, compares the response `STRASSE` with `Straße`
- **THEN** it is true, as they are one string to `qti-substring` and `qti-map-response`

### Requirement: Adaptive items
For an item declared adaptive, the library SHALL run response processing at the end of every attempt at the item, SHALL carry outcome values from one attempt at the item to the next, and SHALL close the session when response processing sets `completionStatus` to `completed`. An attempt at any other item SHALL start from the defaults of its outcomes and from `completionStatus` `unknown`, as QTI 3.0.1 resets them (information model, section 2.2.2.3).

#### Scenario: Hint after a wrong answer
- **WHEN** a candidate answers an adaptive item incorrectly and response processing sets an outcome that reveals a hint
- **THEN** the session remains open for a further attempt at the item and the hint feedback is visible

#### Scenario: Completion set by response processing
- **WHEN** response processing sets `completionStatus` to `completed`
- **THEN** the session is closed

### Requirement: End-attempt interaction
When an attempt at the item is ended through an end-attempt interaction, the library SHALL set that interaction's response variable to true and every other end-attempt response variable to false, SHALL run response processing, and SHALL count the attempt unless the interaction declares `count-attempt="false"`.

#### Scenario: Hint without using an attempt
- **WHEN** a candidate activates an end-attempt interaction declared with `count-attempt="false"`
- **THEN** response processing runs with that interaction's variable true and `numAttempts` is unchanged

### Requirement: Attempt ended in another way
When an attempt at the item ends in any way but through an end-attempt interaction, by the end of its test or of a time limit included, the library SHALL set every end-attempt response variable to false before response processing runs.

#### Scenario: Attempt closed by its test after a hint
- **WHEN** a candidate asks for a hint through an end-attempt interaction declared with `count-attempt="false"`, then responds, and the test ends before they submit
- **THEN** response processing runs with that interaction's variable false

### Requirement: Responses kept after an attempt that does not count
An attempt that does not count submits nothing, as entry INT-028 of the interpretation record reads: when the item is left for good after one, or closed by the end of its test or of a time limit, the library SHALL process its responses as those of an attempt in progress.

#### Scenario: Answer kept after a hint
- **WHEN** a candidate answers right, then asks for a hint through an end-attempt interaction declared with `count-attempt="false"`, and the test ends before they submit
- **THEN** response processing runs with that interaction's variable false and scores the answer

### Requirement: Presented content
The library SHALL produce the item as presented in a session's current state: choices in their shuffled order; printed variables, template blocks, and template inlines resolved against the session's variables; only the feedback blocks, inline feedback, and modal feedback the outcome values make visible; and nothing that the `candidate` view omits. It SHALL print U+FFFD for each character of a value that XML does not admit, as the results report does, so that the item stays well-formed XML.

#### Scenario: Printed template variable
- **WHEN** the item body prints the template variable `A` whose value in the session is 7
- **THEN** the presented content contains 7 at that position

#### Scenario: Printed answer that holds a character XML does not admit
- **WHEN** response processing sets an outcome to the text a candidate pasted, `Io<U+000B>Europa`, and the item prints that outcome
- **THEN** the presented content is well-formed XML that holds `Io<U+FFFD>Europa` at that position

#### Scenario: Feedback keyed on an outcome
- **WHEN** an item declares modal feedback shown when the outcome `FEEDBACK` contains `incorrect`, and response processing has set `FEEDBACK` to `incorrect`
- **THEN** the presented content includes that feedback and no feedback keyed on other values

### Requirement: Text of a hidden hottext
A hottext its template variable hides SHALL be no choice of the item as presented, which SHALL keep its content in the passage "as if it were simply part of the surrounding material" (QTI 3.0.1 information model, section 5.65).

#### Scenario: Hidden hottext in a sentence
- **WHEN** a template variable hides the hottext "comet" of the sentence "The Sun outshone the comet."
- **THEN** the item as presented holds the whole sentence, and a response naming that hottext is rejected

### Requirement: Required lists in presented content
In the item as presented, a list the XSD requires to hold one part or more, such as an interaction's choices or a row's cells, SHALL keep its parts when every one of them would be hidden.

#### Scenario: Pruning every part of a required list
- **WHEN** every choice of a choice interaction is hidden by its template variable
- **THEN** the item as presented keeps the choices, since the XSD requires a choice interaction to hold one or more

### Requirement: Hidden blocks of an interaction
Feedback and template content that is hidden SHALL be in no item as presented, wherever it stands. So a gap match or hottext interaction is presented without a block when all of its blocks are hidden, though the XSD requires one.

#### Scenario: Hidden feedback that is the only block of an interaction
- **WHEN** the only block of a gap match or hottext interaction is a feedback block its outcome hides
- **THEN** the item as presented holds the interaction without that block

#### Scenario: Withheld content in every place of every interaction
- **WHEN** hidden feedback, a rubric block of scorers, or a correct response stands in any place of an item with any interaction that its declaration admits
- **THEN** the item as presented, with feedback or without, holds nothing of it

### Requirement: Responses that name a presented choice
The library SHALL accept a response that names a choice the item as presented holds, and reject one that names a choice it does not hold (interpretation INT-087).

#### Scenario: A choice presented since its list requires one is accepted
- **WHEN** every choice of a choice interaction is hidden by its template variable, and the candidate responds with one of them
- **THEN** the runtime records the response, since the item as presented holds the choice

### Requirement: Template variables in MathML and object parameters
In the item as presented, the library SHALL put the value of each template variable declared with `math-variable` in place of each MathML `mi` and `ci` that names it, which becomes an `mn` and a `cn` (QTI 3.0.1 information model, section 2.3.3), and the value of each declared with `param-variable` in place of each object parameter value that names it (section 7.29.2).

#### Scenario: Template variable in MathML
- **WHEN** the item body holds the MathML identifier `<mi>A</mi>`, and the template variable `A`, declared with `math-variable`, is 7 in the session
- **THEN** the presented content holds `<mn>7</mn>` in its place

#### Scenario: Template variable in an object parameter
- **WHEN** an object of the item body has a parameter whose value is `R`, and the template variable `R`, declared with `param-variable`, is 3 in the session
- **THEN** the presented parameter's value is 3

#### Scenario: Template variable in a catalog card
- **WHEN** a catalog card of an item prints the template variable `A`, declared with `math-variable` and 7 in the session, and holds a MathML `mi` that names it
- **THEN** the card as presented holds 7 in place of the printed variable and an `mn` of 7 in place of the `mi`, as the item body does

### Requirement: Presented content with feedback withheld
Asked to withhold feedback, the library SHALL present the item as at the start of an attempt, as the QTI 3.0.1 information model, section 7.19.3, defines the absence of feedback for a non-adaptive item, and applies here to any item: with no modal feedback, and with the feedback blocks, inline feedback, and printed outcome variables decided by the values the outcomes start with.

#### Scenario: Feedback withheld
- **WHEN** response processing has set `FEEDBACK` to `incorrect`, which shows a feedback block and is printed in the item body, and the item is presented with feedback withheld
- **THEN** the presented content holds neither the feedback block nor `incorrect`, and prints the value `FEEDBACK` starts with

### Requirement: Item feedback that rests on an awaited score
While an outcome rests on an awaited score ("Outcomes of an item that rest on an awaited score"), the library SHALL present what rests on it as at the start of an attempt: the outcome prints the value it starts with, feedback in the item body that it shows or hides, or that prints it, is presented where that start presents it, and modal feedback is not. A response SHALL name no choice not presented. Of an adaptive item, whose outcomes decide what it asks, this SHALL hold only once it is closed.

#### Scenario: Feedback beside a verdict that waits for a mark
- **WHEN** the rules of an item that allows two attempts set `SCORE` to 1 more than `ESSAY`, which a person scores, `VERDICT` by that sum, and `RECEIVED` to `yes`, and the item prints `SCORE` in its body and holds, inside feedback that `RECEIVED` shows, feedback that `VERDICT` shows and feedback that prints `SCORE`
- **THEN** from the end of the first attempt until the essay is scored, the item as presented holds the feedback that `RECEIVED` shows without the two inside it and prints 0 in its body, and once `ESSAY` is 1 it holds all three and prints 2

#### Scenario: Choice inside feedback that waits for a mark
- **WHEN** a hottext interaction of an item that allows two attempts holds a hottext inside feedback that a verdict resting on an awaited score shows, and the candidate chooses it in the second attempt
- **THEN** the library rejects the response, which names no choice

#### Scenario: Questions inside feedback that waits for a mark
- **WHEN** an adaptive item asks for an essay inside feedback that the level `low`, which a person gives, hides, and at its second step also asks a question inside feedback that prints the level
- **THEN** its second step asks both, and once it is closed, the item as presented holds the essay and not the question until the level is given, and the question and not the essay once the level is `low`

### Requirement: Externally scored outcomes
Response processing SHALL NOT set an outcome variable declared with `external-scored`, and the library SHALL report the item session as awaiting an external score of the declared kind, `human` or `externalMachine`, until a value is supplied. With each value supplied, the library SHALL run the response processing of an item that is not adaptive again on the last attempt, where a rule that reads the outcome reads the value, as entry INT-044 of the interpretation record reads.

#### Scenario: Essay awaiting a human score
- **WHEN** an extended text item whose `SCORE` outcome is declared `external-scored="human"` is submitted
- **THEN** `SCORE` keeps the value it was initialised with, 0 for a numeric outcome without a default value, and the session is reported as awaiting a human score

#### Scenario: External score supplied
- **WHEN** an external value is supplied for an outcome declared `external-scored="human"`
- **THEN** the outcome holds the value and the session is no longer awaiting an external score

#### Scenario: Marks added to the score of a choice
- **WHEN** external values of 3 and 1 are supplied for two outcomes that response processing adds to the 1 point of a choice answered right, and the session is then re-evaluated against a version that corrects the item's text
- **THEN** the item's `SCORE` is 1 before them, 5 after them, and 5 after the re-evaluation

### Requirement: Range of an externally scored outcome
The range of an externally scored outcome SHALL run from its `normal-minimum` to its `normal-maximum`, without a bound where it declares none, and from 0 where one declared `human` has a `normal-maximum` alone, as entry INT-044 of the interpretation record reads.

#### Scenario: Maximum alone
- **WHEN** an outcome declared `external-scored="human"` and one declared `external-scored="externalMachine"`, which may be an ability, each have the `normal-maximum` 5 and no `normal-minimum`
- **THEN** -1 lies outside the range of the first, as 6 does, and within that of the second

### Requirement: Outcomes of an item that rest on an awaited score
Once an attempt is processed, whether or not the item allows a further one, the library SHALL name the outcomes of the item session whose value rests on an external score not yet given: each scored externally, each that a rule reads from such an outcome, named in an operand or an attribute, by itself or through another, and each that a rule sets where one decides whether the rule runs. Of an adaptive item, whose rules do not run again with a score, it SHALL name the first alone.

#### Scenario: Outcome that adds to a mark
- **WHEN** response processing sets `A` to the value of `ESSAY`, declared `external-scored="human"` and not yet scored, and `B` to 1 more than `A`
- **THEN** `A` and `B` rest on an awaited score, and neither does where the item sets `A` to 1 or is adaptive

#### Scenario: Mark that an attribute names
- **WHEN** a rule compares two numbers by `qti-equal`, whose `tolerance` names `ESSAY`, declared `external-scored="human"` and not yet scored, and sets `A` by what that gives
- **THEN** `A` rests on an awaited score, and does not where the `tolerance` is a number

### Requirement: Re-evaluation against another version
The library SHALL re-evaluate the recorded responses of a closed item session against another version of the item whose response variables have the same identifiers, cardinalities, and base types, producing the outcomes that version's response processing yields, and SHALL reject a version whose response variables differ.

#### Scenario: Corrected answer key
- **WHEN** a session whose response was `B` is re-evaluated against a version whose correct response is `B` instead of `A`
- **THEN** the outcomes are those of a correct response

#### Scenario: Corrected default of a context variable
- **WHEN** a session whose caller supplied 3 for `PENS` and nothing for `PRICE` is re-evaluated against a version that corrects the default of `PRICE` from 5 to 4 and that of `PENS` from 1 to 2
- **THEN** the version's rules read 3 pens and the price 4

#### Scenario: Different response variable
- **WHEN** re-evaluation is requested against a version that declares a response variable of a different base type
- **THEN** the library rejects the request

### Requirement: External scores of a re-evaluated session
Re-evaluation SHALL keep the value of an externally scored outcome to which the other version gives the range that it has in the version which scored the session until then ("Range of an externally scored outcome"), and the rules of a version that is not adaptive SHALL read it. Where the least or the greatest value is another, it SHALL NOT keep the value, though that lies in both ranges: the outcome awaits another.

#### Scenario: Externally scored outcome
- **WHEN** a session holding an external score of 4 is re-evaluated against another version that gives the outcome the same range
- **THEN** the externally scored outcome is still 4

#### Scenario: External score given in another range
- **WHEN** a session holding an external score of 4 for an outcome of the `normal-maximum` 4 is re-evaluated against a version where that is 5, and another holding 4 of 5 against a version where it is 4
- **THEN** the outcome of each awaits a score, and the rules read its initial value

### Requirement: What the rules of another version read of the attempt
The rules of a version SHALL read the `duration` and draw the random numbers that the last attempt was scored with, so that the version that scored a session changes none of its outcomes.

#### Scenario: Version that scored the session
- **WHEN** a session whose rules read `completionStatus` and `duration` and draw a number, closed some seconds after its second attempt ended, is re-evaluated against the version that scored it
- **THEN** every variable holds the value it had

### Requirement: Re-evaluation with the values the candidate received
The library SHALL score a re-evaluated answer by the template values the candidate received. A template variable that the version sets from random draws alone SHALL hold the value drawn for the session, however the version draws, and the version's rules SHALL compute the others from it. A value drawn, and one the caller supplied for a context variable, SHALL hold too after a re-evaluation against a version that does not declare its variable, or declares it otherwise.

#### Scenario: Version that draws otherwise
- **WHEN** the right sum of two printed numbers, drawn from 1 to 9, is re-evaluated against a version that draws them from 1 to 12, or draws another number before them
- **THEN** the session holds the two numbers the candidate was shown, and the outcomes are those of a correct response

#### Scenario: Version after one that renames a draw
- **WHEN** a session whose item prints the double of a number it draws is re-evaluated against a version that gives the number another name, and then against one that has the first name again and draws from a wider range
- **THEN** the session holds the number drawn for it, and the version scores it

#### Scenario: Context value supplied and declared otherwise
- **WHEN** a session whose caller supplied `airport` for `SHOP` is re-evaluated against a version that declares `SHOP` as an integer, and then against one that declares it as a string
- **THEN** `SHOP` is `airport`

#### Scenario: Version that corrects what was not shown
- **WHEN** a session is re-evaluated against a version that computes otherwise a number that only its feedback prints
- **THEN** the session holds the number the version computes

### Requirement: Re-evaluation keeps what the candidate was shown
The library SHALL reject a version whose template or context values would have shown the candidate the item otherwise, in a text, a formula, an object parameter, a value given to a portable custom interaction, a template block or inline, a choice, or a default response. Feedback, and content hidden from the candidate, SHALL NOT count as shown. A re-evaluated session SHALL keep the order its choices were presented in.

#### Scenario: Version that shows other values
- **WHEN** re-evaluation is requested against a version that computes a printed number otherwise
- **THEN** the library rejects the request and the session is unchanged

#### Scenario: Version that sets no default response
- **WHEN** a session, for whose text field a template rule set no value as the default, is re-evaluated against a version without the rule
- **THEN** the version scores it

#### Scenario: Version with another choice
- **WHEN** a session whose choices were shuffled is re-evaluated against a version with one more choice
- **THEN** the session presents the item delivered with its choices in the order the candidate saw

### Requirement: Re-evaluation of several adaptive attempts
The library SHALL reject the re-evaluation of an item session of more than one attempt, one that `numAttempts` does not count included, against an adaptive version of the item, since the outcomes of an adaptive item build on each attempt and the session keeps the responses of the last alone.

#### Scenario: Adaptive item of several attempts
- **WHEN** a session of an adaptive item that scores half a point less for each wrong attempt, answered wrong and then right, is re-evaluated
- **THEN** the library rejects the request and the session is unchanged

#### Scenario: Adaptive item with a hint taken
- **WHEN** a session of an adaptive item, whose candidate asked for a hint through an end-attempt interaction declared with `count-attempt="false"` and then answered, is re-evaluated
- **THEN** the library rejects the request, though `numAttempts` is 1

### Requirement: Solution state
The library SHALL produce, for a closed item session, the item in the solution state: the candidate's responses replaced by the correct responses of that session, or NULL where none is declared.

#### Scenario: Solution of a templated item
- **WHEN** the solution is requested for a session whose correct response was computed by template processing
- **THEN** the solution shows the correct response computed for that session

### Requirement: JSON binding of variable values
The library SHALL convert QTI variable values to and from the JSON representation of the QTI 3 Best Practices and Implementation Guide, Appendix C, for every base type and cardinality. What the guide leaves unbound SHALL be bound by the readings of the interpretation record: a float or a duration that is not finite by entry INT-002, and a duration in years or months by INT-005.

#### Scenario: Multiple identifiers
- **WHEN** a response of multiple cardinality and base type `identifier` holding `A` and `C` is converted to JSON and back
- **THEN** the JSON is `{"list": {"identifier": ["A", "C"]}}` and the value read back equals the original

#### Scenario: Float that is not finite
- **WHEN** a response of single cardinality and base type `float` holding positive infinity is converted to JSON and back
- **THEN** the JSON is `{"base": {"float": "INF"}}` and the value read back is positive infinity

#### Scenario: Duration that is not finite
- **WHEN** a value of single cardinality and base type `duration` holding positive infinity is converted to JSON and back
- **THEN** the JSON is `{"base": {"duration": "INF"}}` and the value read back is positive infinity

#### Scenario: Duration in years
- **WHEN** the JSON duration `"P1Y"` is read
- **THEN** it is rejected, as INT-005 records

### Requirement: Restoring against the item
The library SHALL restore an item session, saved as `specs/qti/test-processing` "Saved and restored sessions" states, only with its item, and SHALL reject a saved item session that names a variable the item does not declare, lacks a value of a response, outcome, or template variable the item declares, or holds a value of another cardinality or base type than the variable's declaration.

#### Scenario: Saved variable the item does not declare
- **WHEN** an item session saved with the outcome `HINT` is restored with an item that declares no `HINT`
- **THEN** the library rejects the restore, naming `HINT`

#### Scenario: Saved session lacking a declared variable
- **WHEN** an item session saved without a value of `SCORE` is restored with an item that declares `SCORE`
- **THEN** the library rejects the restore, naming `SCORE`

#### Scenario: Saved value of another base type
- **WHEN** an item session saved with `RESPONSE` holding an identifier is restored with an item that declares `RESPONSE` with the base type `string`
- **THEN** the library rejects the restore, naming `RESPONSE`

### Requirement: Restored choice order
The library SHALL reject a saved item session holding a choice order that is not an order of the interaction's choices, or that moves from its authored place a fixed choice or any choice of an interaction that does not shuffle.

#### Scenario: Saved order naming a missing choice
- **WHEN** an item session whose saved choice order includes `D` is restored with an item whose interaction has the choices `A`, `B`, and `C`
- **THEN** the library rejects the restore, naming `D`

#### Scenario: Saved order moving a fixed choice
- **WHEN** an item session whose saved choice order puts `D` first is restored with an item whose shuffled interaction has the choices `A`, `B`, `C`, and `D`, the last marked `fixed`
- **THEN** the library rejects the restore, naming the interaction's response variable

### Requirement: Deterministic execution
Item processing SHALL be a pure function of the item, the sequence of inputs, and the supplied timestamps, context, and random seed: the same inputs SHALL produce the same session state and outcomes.

#### Scenario: Replaying a session
- **WHEN** the same item is processed twice with identical inputs, timestamps, context, and seed
- **THEN** both sessions end with identical variables
