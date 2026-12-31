# platform/test-assembly Specification

## Purpose

Defines how an author assembles a test of their own from items of the item bank: its sections and question sets, their order, selection, times, rules, and instructions, the test parts that part them, and the scores and the pass mark it gives, stored in the kernel as a QTI 3.0.1 test.

## Requirements

### Requirement: Assembly
The assessment platform SHALL create a test from an assembly: a title, an optional time limit, and 1 or more test parts in order, each with 1 or more sections in order, each with a title, an optional time limit, and 1 or more items of the item bank in order. A title SHALL have 1 to 200 characters, and an assembly at most 100 sections and 1,000 items. The test SHALL be stored in the kernel as a QTI 3.0.1 test of those test parts and sections, in that order.

#### Scenario: Two sections
- **WHEN** an author assembles "Algebra 1" from one test part holding the section "Linear equations" with the items `q1` and `q2` and the section "Quadratics" with `q3`
- **THEN** the item bank lists the test "Algebra 1" at version 1, and a preview presents `q1`, `q2`, and `q3` in that order

#### Scenario: Two test parts
- **WHEN** an author assembles "Tryout 1" from the test part "Penalaran" holding the section "Penalaran Umum" with `q1` and `q2`, and the test part "Literasi" holding the section "Literasi Bahasa Indonesia" with `q3`
- **THEN** the test holds two test parts, and a preview presents `q1` and `q2` in the first and `q3` in the second

#### Scenario: Sixty questions in two versions each
- **WHEN** an author assembles a test part of 60 sections, each of two items of which it presents one
- **THEN** a preview presents 60 items, one of each section in their order

#### Scenario: Test part without a section
- **WHEN** an author assembles a test whose second test part names no section
- **THEN** the assessment platform refuses with 422, naming `/parts/1/sections`

#### Scenario: Section without an item
- **WHEN** an author assembles a test whose first test part has a second section that names no item
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/1/items`

#### Scenario: More than 100 sections
- **WHEN** an author assembles a test of two test parts with 51 sections each
- **THEN** the assessment platform refuses with 422, naming `/parts`

#### Scenario: More than 1,000 items
- **WHEN** an author assembles a test of 1,001 items
- **THEN** the assessment platform refuses with 422, naming `/parts`

### Requirement: Title of a test part
A test part SHALL have the title that its assembly states, or, where that states none, those of its sections in order, joined by a comma and a space, so that whoever reads its score, its time, or its opening knows all that it holds. Of titles that are longer than 200 characters together it SHALL have the first 199 and an ellipsis.

#### Scenario: Test part titled by its sections
- **WHEN** an author assembles a test of a test part with the sections "Matematika" and "Bahasa Indonesia" and one with the section "Kimia", and states no title for either
- **THEN** the first is titled "Matematika, Bahasa Indonesia" and the second "Kimia"

### Requirement: Item versions of an assembly
An assembly SHALL name each item by its identifier and, optionally, a version, and the test SHALL reference the version named or, when none is named, the item's latest version at the moment the test is created.

#### Scenario: Item updated after assembly
- **WHEN** an author assembles a test naming the item `q1` without a version while `q1` is at version 2, and `q1` later gains version 3
- **THEN** the test still presents version 2 of `q1`

#### Scenario: Item missing from the item bank
- **WHEN** an author assembles a test naming an item identifier the item bank does not hold
- **THEN** the assessment platform refuses with 422, naming the member of the assembly that names it

### Requirement: Navigation
An assembly SHALL state the navigation mode `linear` or `nonlinear`, and each test part of the test SHALL have that mode. Between test parts a candidate SHALL go forward alone, so that an author who wants a section closed before the next opens puts them in two.

#### Scenario: Linear navigation
- **WHEN** an author assembles a `linear` test, and a candidate has left its first item
- **THEN** the candidate cannot return to it

#### Scenario: Three sections of one nonlinear test part
- **WHEN** an author assembles one test part of the sections `TWK`, `TIU`, and `TKP` in a `nonlinear` test, and a candidate at the last item of `TKP` opens the first item of `TWK`
- **THEN** the candidate is shown the first item of `TWK` and may change its response

#### Scenario: Section in a test part of its own
- **WHEN** an author assembles a `nonlinear` test of two test parts of one section each, and a candidate has gone on to the second
- **THEN** the candidate opens the items of the second in any order, and none of the first

### Requirement: Rules for answering
Each test part and each section SHALL be able to state how many tries a candidate has at a question, 1 to 100 or without limit, whether a question may be left unanswered, or answered incompletely, whether a comment may be written, whether answers can be read again at the end, and whether feedback and solutions may be shown. What a section does not state is its test part's, and what neither states QTI's default, but feedback and solutions may be shown ("Solutions of an assembled test").

#### Scenario: Two tries
- **WHEN** an author assembles a test whose explanations are read after each item and whose test part allows 2 tries, and a candidate answers its first question wrong
- **THEN** the candidate may try once more, and not a third time

#### Scenario: Section that must be answered
- **WHEN** the second section of a `linear` test whose explanations are read after each item states that no question may be left unanswered
- **THEN** a candidate goes on without an answer in the first section, and not in the second

### Requirement: Rules without effect
Another number of tries than one, questions that must be answered, and answers that must be complete SHALL be refused with 422, naming the member, in a test whose answers are sent together, since QTI holds no candidate to them there, and the refusal SHALL say so.

#### Scenario: Tries where answers are sent together
- **WHEN** an author assembles a test whose explanations are read after it, so that its answers are sent together, and whose test part allows 2 tries
- **THEN** the assessment platform refuses with 422, naming `/parts/0/rules/tries`

### Requirement: Solutions of an assembled test
Each test part of an assembled test SHALL let a review show its solutions and its feedback, unless its rules state otherwise, so that the examination alone states whether and when its candidates read them (`specs/platform/results-release` "When solutions are shown").

#### Scenario: Practice test assembled in the item bank
- **WHEN** a candidate completes an assembled test in an examination whose candidates read the solutions as each result is released
- **THEN** their review holds the correct response and the explanation of each item

#### Scenario: Examination that shows no solutions
- **WHEN** a candidate completes an assembled test in an examination whose candidates read their responses alone, and its results are released
- **THEN** their review holds no correct response and no explanation

### Requirement: When explanations are shown
An assembly SHALL be able to state when a candidate reads the explanation of an item, its feedback: `after_test`, the default, for which the test submits its items simultaneously, so that no feedback is seen during the test, or `after_each_item`, for which it submits them individually, and the candidate reads the explanation as they submit the item, whatever the examination states.

#### Scenario: Explanations after the test
- **WHEN** a candidate answers the items of an assembled test that states no `explanations_shown`, whose items explain their answers, and goes back to each
- **THEN** no item the candidate is shown during the attempt holds its explanation

#### Scenario: Explanation after each item
- **WHEN** a candidate submits an item of an assembled test that states `after_each_item`
- **THEN** the candidate reads the explanation of that item

### Requirement: Instructions in a test
The test and each section of an assembly SHALL be able to state instructions to candidates, under the rules of "Texts of a question" of `specs/platform/questions` but without a picture, a sound, or a video, which candidates read with each question they are at in it, written from the side on which their first letter begins.

#### Scenario: Instructions of a section
- **WHEN** an author assembles a test whose section "Listening" states "You hear each recording once", and a candidate opens its second question
- **THEN** the candidate reads the instructions with it, and not with the questions of the next section

#### Scenario: Instructions in Arabic
- **WHEN** an author assembles a test with the instructions "اقرأ النص ثم أجب.", and a candidate whose interface is in English opens its first question
- **THEN** the instructions run from right to left, with the full stop at their left end

### Requirement: Time limit
The test and each section of an assembly SHALL each be able to state a time limit of 1 to 86,400 seconds, which the test SHALL carry as the maximum time of the test or of that section, and of a section alone in its test part as that of the test part, so that the next opens when it ends. A test or section assembled without one SHALL have no time limit of its own.

#### Scenario: Ninety minutes
- **WHEN** an author assembles a test with a time limit of 5,400 seconds and none on its sections, and a candidate starts it
- **THEN** the attempt reports 5,400 seconds remaining in the test and no other remaining time

#### Scenario: Forty-two minutes and thirty seconds
- **WHEN** an author assembles a test whose section "Penalaran Matematika", alone in the second of its three test parts, has a time limit of 2,550 seconds, and a candidate enters it
- **THEN** the attempt reports 2,550 seconds remaining in it, and presents the third test part once they are over

#### Scenario: Timed sections within a test part
- **WHEN** an author assembles a test with a time limit of 1,800 seconds and one test part of three sections with a time limit of 600 seconds each, and a candidate spends 600 seconds in the first
- **THEN** the items of the first section close, and the attempt reports 1,200 seconds remaining in the test

#### Scenario: Time limit of zero
- **WHEN** an author assembles a test with a time limit of 0 seconds
- **THEN** the assessment platform refuses with 422, naming `/time_limit_seconds`

#### Scenario: Time limit over 24 hours
- **WHEN** an author assembles a test whose first test part has a third section with a time limit of 86,401 seconds
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/2/time_limit_seconds`

### Requirement: Least time
An assembly SHALL be able to state a least time of the test, of at least 1 second and at most its time limit, before which a candidate cannot end it.

#### Scenario: Thirty minutes at least
- **WHEN** an author assembles a test with a least time of 1,800 seconds, and a candidate wants to end it after 600
- **THEN** the candidate stays in it, and may end it after 1,800

#### Scenario: Least time above the time limit
- **WHEN** an author assembles a test with a time limit of 600 seconds and a least time of 900
- **THEN** the assessment platform refuses with 422, naming `/least_time_seconds`

### Requirement: Selection and shuffling
A section of an assembly SHALL be able to state that its items are shuffled, and that a number of them from 1 to the number it names, chosen at random for each attempt, is presented.

#### Scenario: Ten of twenty, shuffled
- **WHEN** a section of 20 items selects 10 and shuffles, and two candidates take the test
- **THEN** each candidate is presented 10 of the 20 items

#### Scenario: Selecting more than the section holds
- **WHEN** a section of 5 items selects 6
- **THEN** the assessment platform refuses with 422, naming the section's `select`

### Requirement: Question set in a test
An assembly SHALL be able to name a question set in the place of a section it states, by its identifier and, optionally, a version. The test SHALL refer to the version named or, when none is, to the latest at the moment the test is created, and the set SHALL have a score as a section has. A test SHALL hold a set once.

#### Scenario: Set in two tests
- **WHEN** an author assembles two tests that each name the set "Ratios" of 5 of 20 items, and a candidate takes one of them
- **THEN** the candidate is presented 5 of the 20, and the result gives the set's score under its identifier in that test

#### Scenario: Set twice in one test
- **WHEN** an author assembles a test whose first and third sections name one set
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/2/question_set`

#### Scenario: Section that is no question set
- **WHEN** an author assembles a test whose second section names a section that was imported
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/1/question_set`

### Requirement: Test score
An assembled test SHALL declare the outcome `SCORE` as the sum of the `SCORE` outcomes of the items presented, unless "Score out of 100" makes another of it, and, for each test part and each section, an outcome named by its QTI identifier as the sum of those of the items presented in it, all set by the test's outcome processing. Each SHALL declare as its maximum the most points to reach in it, where each of its items declares a maximum and the most is the same for every candidate.

#### Scenario: Three items of one point
- **WHEN** an author assembles a test of three items in one section, each declaring `SCORE` with a maximum of 1, and a candidate answers two correctly
- **THEN** the result's test `SCORE` is 2 and the test's description gives `SCORE` the maximum 3

#### Scenario: Three scored sections of one test part
- **WHEN** an author assembles one test part of the sections `TWK` of 30 items, `TIU` of 35, and `TKP` of 45, each item declaring `SCORE` with a maximum of 5, and a candidate's items score 85 in `TWK`, 95 in `TIU`, and 170 in `TKP`
- **THEN** the result gives `TWK` 85, `TIU` 95, `TKP` 170, and `SCORE` 350, and the test's description gives them the maxima 150, 175, 225, and 550

#### Scenario: Score of each test part
- **WHEN** an author assembles the test part `PU` of two sections of 10 items and the test part `PK` of one section of 20 items, each item declaring `SCORE` with a maximum of 1, and a candidate answers 12 items of `PU` and 15 of `PK` correctly
- **THEN** the result gives `PU` 12, `PK` 15, and `SCORE` 27

#### Scenario: Item without a declared maximum
- **WHEN** an author assembles a test of the sections `S1` and `S2` in one test part `P1`, in which one item of `S2` declares `SCORE` without a maximum
- **THEN** the test declares `SCORE`, `P1`, and `S2` without a maximum, and `S1` with the sum of its items' maxima

#### Scenario: Questions of equal worth drawn
- **WHEN** an author assembles a test whose section `S1` presents one of two items and whose section `S2` holds one, each declaring `SCORE` with a maximum of 1
- **THEN** the test declares `SCORE` with the maximum 2, and `S1` with 1

#### Scenario: Questions of unequal worth drawn
- **WHEN** the section `S1` of the test part `P1` presents one of two items that declare the maxima 4 and 0.5
- **THEN** the test declares `SCORE`, `P1`, and `S1` without a maximum, and `S2` with the sum of its items' maxima

### Requirement: Score out of 100
An assembly SHALL be able to state as `score_scale` that the test's `SCORE` is `points`, the default, or `out_of_100`: the candidate's points, multiplied by 100 and divided by the maximum of all the questions the candidate was given, seen or not, rounded to 2 decimals, a half upwards, and no less than 0. Its maximum is then 100, and the least score of the test ("Pass mark") is one out of 100, compared with the rounded score. The scores of sections and topics SHALL stay points.

#### Scenario: Thirty-five questions
- **WHEN** an author assembles a test of 35 items of 1 point with the scale `out_of_100` and a least score of 75, and one candidate answers 26 right and another 27
- **THEN** the first reads 74.29 of 100 and has not passed, and the second reads 77.14 and has

#### Scenario: Time over after 5 of 35 questions
- **WHEN** the time of a test out of 100 with 35 questions of 1 point ends once a candidate has answered the first 5, all right, and has seen no other
- **THEN** the test's score is 14.29

#### Scenario: Questions of unequal points
- **WHEN** a test out of 100 has the sections "Aljabar" of 20 points and "Geometri" of 30, and a candidate gets 18 and 23
- **THEN** the test's score is 82 of 100, and those of the sections stay 18 of 20 and 23 of 30

#### Scenario: Selected questions
- **WHEN** a section of a test out of 100 gives each candidate 2 of 3 questions of 1, 2, and 3 points, and a candidate who is given the first and the third gets the third right and never sees the first
- **THEN** the test's score is 75

#### Scenario: Essay still to be marked
- **WHEN** a candidate of a test out of 100 gets 2 of the 4 points of its choices, and a marker later gives the essay 4 of 6
- **THEN** the result is not final and gives no score before the mark, and it is final with 60 after it

#### Scenario: Wrong answers that cost points
- **WHEN** a candidate of a test out of 100 has less than 0 points
- **THEN** the test's score is 0

### Requirement: Questions of a score out of 100
An assembly with the scale `out_of_100` SHALL be refused with 422 where an item declares no maximum, naming the item, or the question set that holds it, and where a candidate could be given questions that hold no point together, naming `/score_scale`.

#### Scenario: Imported question without a maximum
- **WHEN** the third item of the first section of such an assembly declares `SCORE` without a maximum
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/0/items/2`

#### Scenario: Question set with a question without a maximum
- **WHEN** the second section of such an assembly is a question set, one of whose items declares `SCORE` without a maximum
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/1/question_set`

#### Scenario: Selection that may hold no point
- **WHEN** the only section of such an assembly gives each candidate 1 of 2 questions, of 0 and 5 points
- **THEN** the assessment platform refuses with 422, naming `/score_scale`

### Requirement: Scores shown to candidates
An assembly SHALL be able to state as `scores_shown` the label, of 1 to 100 characters, by which candidates read the test's score, and that they read after it that of each section, by its title, or of each topic. The test SHALL declare these for the view `candidate`, so interpreted, and every other score, but as "Least score that candidates read" says, for no view. Without it, candidates SHALL read the test's score alone, or, where it has a pass mark, whether they passed alone.

#### Scenario: Section scores shown
- **WHEN** an author assembles one test part of the sections `TWK`, `TIU`, and `TKP`, stating the scores of the sections and the label "Total"
- **THEN** the test declares `SCORE`, `TWK`, `TIU`, and `TKP` for the view `candidate`, the first interpreted as "Total" and the others by their titles, and the outcome of the test part for no view

#### Scenario: Label of 101 characters
- **WHEN** an author assembles a test whose score is labelled with 101 characters
- **THEN** the assessment platform refuses with 422, naming `/scores_shown/total_label`

### Requirement: Scores by topic
Where an assembly states that candidates read the score of each topic ("Scores shown to candidates"), the test SHALL declare, after every other outcome, one outcome for each topic of its items, in the order in which they first occur, as the sum of the `SCORE` outcomes of the presented items of that topic, for the view `candidate`, with the topic as its `interpretation`, and with the sum of its items' maxima as its own where each declares one and every candidate is given all of them.

#### Scenario: Two topics
- **WHEN** an author assembles a test of three items of the topic `Ratios` and two of `Percentages`, each with a maximum of 1, that states scores by topic, and a candidate answers all but one of `Ratios` correctly
- **THEN** the candidate reads `Ratios` 2 of 3 and `Percentages` 2 of 2 after the test's score of 4 of 5

#### Scenario: Topic changed after the assembly
- **WHEN** an author changes the topic of an item from `Ratios` to `Percentages` after a test that holds it was assembled
- **THEN** the version of the test keeps the item under `Ratios`, and the next version assembled from it holds the item under `Percentages`

### Requirement: Score of what has no topic
Where a test that states scores by topic holds an item without one, it SHALL declare one more such outcome, after those of the topics, for the items without a topic, with the label of 1 to 100 characters the assembly states for it, so that the scores by topic add up to the points of the test. An assembly without that label SHALL be refused with 422, naming `/scores_shown/without_topic_label`.

#### Scenario: Item without a topic
- **WHEN** a test holds three items of the topic `Ratios` and one of none, each with a maximum of 1, labels what has none "Other", and a candidate answers two of `Ratios` and the other correctly
- **THEN** the candidate reads the total 3 of 4, `Ratios` 2 of 3, and "Other" 1 of 1

#### Scenario: Label missing
- **WHEN** an author assembles that test without a label for what has no topic
- **THEN** the assessment platform refuses with 422, naming `/scores_shown/without_topic_label`

### Requirement: Number of scores candidates read
An assembly by whose `scores_shown` candidates would read more than the 20 outcomes of `specs/platform/results-release` "Scores without a value" SHALL be refused with 422, naming `/scores_shown`.

#### Scenario: More topics than candidates read
- **WHEN** an author assembles a test whose items have 21 topics and that states scores by topic
- **THEN** the assessment platform refuses with 422, naming `/scores_shown`

### Requirement: Pass mark
The assembly and each section or question set in its place SHALL be able to state a least score, of at most 2 decimals and at most the declared maximum where there is one. The test SHALL then declare the boolean outcome `PASS`, for the view `candidate` and directly after the test's `SCORE`, with the label the assembly states for it, if any, of 1 to 100 characters, as its `interpretation`; it SHALL be true only where every score with a least score reaches it.

#### Scenario: Least score of the test and of its sections
- **WHEN** an author assembles a test of the sections `PU`, with a least score of 12, and `PK`, with 10, and a least score of 25 for the test, and one candidate scores 12 and 13 and another 16 and 9
- **THEN** `PASS` is true for the first and false for the second, whose total is also 25

#### Scenario: Least score of each section
- **WHEN** an author assembles a test of one part with the sections `TWK`, with a least score of 65, `TIU`, with 80, and `TKP`, with 166, and one candidate scores 65, 80, and 166, and another 65, 80, and 165
- **THEN** `PASS` is true for the first and false for the second

#### Scenario: What the candidate reads
- **WHEN** an author labels the pass mark of a test "Passed", and a candidate who reached it reads their released result in English
- **THEN** the page shows "Passed" with "Yes" below the total

#### Scenario: Pass mark without a label
- **WHEN** an author states a pass mark and no label for it, and two candidates who reached it read their released results, one in Indonesian and one in English
- **THEN** the page shows "Lulus" with "Ya" to the first, and "Passed" with "Yes" to the second

#### Scenario: Least score above the maximum
- **WHEN** an author assembles a test of 60 points with a least score of 61
- **THEN** the assessment platform refuses with 422, naming `/pass_score`

#### Scenario: Least score of a section above the maximum
- **WHEN** an author assembles a test whose first section presents one of two items worth 4 points each and has a least score of 5
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/0/pass_score`

### Requirement: Least score that candidates read
Each score with a least score SHALL declare it as its `mastery-value`. Where `scores_shown` is stated, the test SHALL declare the score of each section with a least score for the view `candidate`, by its title, whether or not it shows those of the others: a total above the pass mark says nothing of the section that failed the test.

#### Scenario: Section below its least score
- **WHEN** a test shows its candidates the total alone, which has to reach 25 of 29, and its sections `PU` and `PK` ask for 12 of 16 and 10 of 13, and one candidate has 16 and 9
- **THEN** the candidate reads "Total 25 of 29 (25 to pass)", that they have not passed, "PU 16 of 16 (12 to pass)", and "PK 9 of 13 (10 to pass)"

### Requirement: Revising an assembled test
The assessment platform SHALL return the assembly of a test it assembled, with the QTI identifier of each test part and section, generated ones included, and SHALL create a new version of that test from a revised assembly. It SHALL refuse to return or revise the assembly of a test that was imported or made from a template, and of one whose creation was cut off before it was recorded, until that request is repeated.

#### Scenario: Adding an item
- **WHEN** an author adds the item `q4` to the first section of the assembly of "Algebra 1" at version 1, whose candidates read the score of each section
- **THEN** "Algebra 1" has version 2 with four items, its assembly still states the scores of the sections, and version 1 still presents three

#### Scenario: Test part moved
- **WHEN** an author reads the assembly of a test whose test parts received the identifiers `P1` and `P2`, puts `P2` first, and revises the test
- **THEN** version 2 presents the items of `P2` first, and its outcome `P2` sums the scores of those items

#### Scenario: Revision cut off before a colleague's
- **WHEN** the assessment platform fails once the kernel has stored an author's revision of a test, a colleague revises the test, and the author's request is repeated with its idempotency key
- **THEN** the repeat is answered with the test's next version, which holds what the author stated

#### Scenario: Creation cut off before a revision
- **WHEN** the assessment platform fails once the kernel has stored a test an author assembled, and the author revises that test, repeats its creation with the idempotency key, and revises it again
- **THEN** the first revision is refused with 409 and the code `test_not_assembled`, stating that the creation is to be repeated, and the second creates version 2

#### Scenario: Imported test
- **WHEN** an author requests the assembly of a test that was imported in a package
- **THEN** the assessment platform refuses with 409 and the code `test_not_assembled`

### Requirement: QTI identifier of an assembled test
An assembly SHALL be able to state the QTI identifier of the test, of each test part, and of each section. A test assembled without one SHALL receive an identifier the assessment platform generates, unique within the item bank, and a test part or section without one an identifier it generates, unique within the test. The assessment platform SHALL refuse with 422 a test part or section whose identifier is `SCORE` or is that of another test part or section of the assembly.

#### Scenario: Identifier stated
- **WHEN** an author assembles a test with the QTI identifier `algebra-1`
- **THEN** the item bank lists the test with the QTI identifier `algebra-1`

#### Scenario: Two tests assembled without an identifier
- **WHEN** an author assembles two tests, each without a QTI identifier
- **THEN** both are created, with different QTI identifiers

#### Scenario: Test parts named
- **WHEN** an author assembles a test of the test parts `PU` and `PK`
- **THEN** the test holds the test parts `PU` and `PK`, and declares the outcomes `PU` and `PK`

#### Scenario: Identifier generated beside a stated one
- **WHEN** an author assembles a test whose first test part has the QTI identifier `P2` and whose second has none
- **THEN** the second test part receives an identifier other than `P2`

#### Scenario: Two test parts of one identifier
- **WHEN** an author assembles a test of two test parts, each with the QTI identifier `PU`
- **THEN** the assessment platform refuses with 422, naming `/parts/1/qti_identifier`, and the item bank holds no new test

#### Scenario: Section named SCORE
- **WHEN** an author assembles a test whose first section has the QTI identifier `SCORE`
- **THEN** the assessment platform refuses with 422, naming `/parts/0/sections/0/qti_identifier`

### Requirement: Generated identifiers across versions
An identifier that the assessment platform generates for a test part, a section, or the score of a topic SHALL be none that an earlier version of the test had, so that an examination that names a score by its identifier never names another's. The score of a topic, and that of the items without one, SHALL keep the identifier that an earlier version gave it, unless the assembly gives that identifier to a test part or a section.

#### Scenario: Section replaced by another
- **WHEN** a test has a section of the generated identifier `S1`, and an author revises it with another section, stated without an identifier, in its place
- **THEN** the other section receives an identifier other than `S1`

#### Scenario: Topics in another order
- **WHEN** a test scores the topic `Ratios` as `T1` and `Percentages` as `T2`, and an author revises it with an item of `Algebra` and those of `Percentages` before those of `Ratios`
- **THEN** the next version scores `Ratios` as `T1`, `Percentages` as `T2`, and `Algebra` as `T3`, and a draft examination that ranks by `T1` still ranks by `Ratios` once it offers that version

#### Scenario: Topic that returns
- **WHEN** a version of that test holds no item of `Ratios`, and the version after it holds one again
- **THEN** that version scores `Ratios` as `T1`

#### Scenario: Identifier of a topic given to a section
- **WHEN** an author gives the identifier `T1` to the section of the next version of that test
- **THEN** that version scores `Ratios` as an identifier that no version had

### Requirement: Refused tests
When the kernel refuses the test of an assembly, the assessment platform SHALL create nothing and SHALL return the kernel's code and diagnostics.

#### Scenario: QTI identifier of an imported test
- **WHEN** an author assembles a new test with the QTI identifier `algebra-1` while the item bank holds an imported test `algebra-1`
- **THEN** the assessment platform refuses with 409 and the code `qti_identifier_in_use`, and the item bank holds no new test or version
