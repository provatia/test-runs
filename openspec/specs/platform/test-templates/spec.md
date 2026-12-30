# platform/test-templates Specification

## Purpose

Defines how an author makes a test in the form of a testing programme from its template and their own questions, which fill the template's sections, while its parts, times, rules, and scoring stay as the template has them.

## Requirements

### Requirement: Templates offered
A request with `content:read` SHALL list the templates and read one: its name and what sets it apart, in English and in Indonesian, its test parts and sections in order with their time limits, and for each section the number and the kinds of its questions, the points it asks for, and what one answer gives. The templates SHALL come with the release, the same for every organisation.

#### Scenario: Sections of a template
- **WHEN** an author reads the template of SKD CPNS
- **THEN** it states one test part of 100 minutes with the sections TWK of 30 questions and 150 points, TIU of 35 and 175, and TKP of 45 and 225

### Requirement: Estimates of a template
A template SHALL say which of its scores are estimates of the simulation (`specs/programmes/coverage` "Scores estimated from placeholders").

#### Scenario: Score that is an estimate
- **WHEN** an author reads the template of TOEIC's Listening and Reading, whose tables are placeholders
- **THEN** the template states that its scaled scores are estimates of the simulation

#### Scenario: Estimate of a part left out
- **WHEN** an author reads the template of SKB CPNS without the psychological test, whose placeholders alone make the final score of the reference simulation an estimate
- **THEN** the template states no estimate, and labels that score "Nilai akhir"

### Requirement: Names of templates
A template SHALL be named by what its test is for. A name that `programmes/templates.json` lists as a mark SHALL stand neither in its name, its description, its identifier, nor the words it is found by, nor in a title or a label that a candidate reads in its test. That file SHALL be the one place that lists the marks, and the check of the programmes SHALL fail on a template that breaks this rule.

#### Scenario: Mark in a description
- **WHEN** the description of a template holds a name that `programmes/templates.json` lists as a mark
- **THEN** the check fails, naming the template and the name

#### Scenario: Mark in a title of the test
- **WHEN** a format sheet titles a test part, a section, or a score that candidates read with a name listed as a mark, and a template keeps it
- **THEN** the check fails, naming the template, the name, and the title

### Requirement: Test from a template
A request with `content:write` SHALL create a test from a template, a title, and for each section that asks for questions its questions and question sets, in order, each optionally in a version. The test SHALL have the template's test parts, times, rules, and scoring, and SHALL hold no question but those named.

#### Scenario: Band of a section
- **WHEN** an author fills the template of IELTS Academic, and a candidate gets 30 of the 40 points of Listening
- **THEN** the result gives Listening the band that the reference simulation gives for 30 points

#### Scenario: Section left empty
- **WHEN** a request names no question for the second section of a template
- **THEN** the assessment platform refuses with 422, naming that section, and the item bank holds no new test

#### Scenario: Later version of a question
- **WHEN** an author creates a test from a template with `q1` at version 2, and `q1` later gains version 3
- **THEN** the test still presents version 2

### Requirement: Page of instructions in a template
A page of instructions that candidates of a testing programme read before a test part SHALL stand in its template in its place, with the text and the least time of the reference simulation, as a section of 0 questions. A request that makes a test SHALL name no such section, and the page SHALL be one item in the item bank, however many tests hold it.

#### Scenario: Instructions between two subtests
- **WHEN** an author names questions for the three subtests of the template of TBS LPDP, and a candidate of the test ends the first
- **THEN** the candidate reads the page "Petunjuk" for its least time, and the time of the second subtest runs once they go on from it

#### Scenario: Page named in a request
- **WHEN** a request names a question for a section of 0 questions
- **THEN** the assessment platform refuses with 422, naming the sections that ask for questions

#### Scenario: Tests that share a page
- **WHEN** an author makes three tests from the template of TBS LPDP, two of them at once
- **THEN** the item bank holds one item "Petunjuk", which each test presents twice, and the audit trail and the event log each hold its version 1 once

#### Scenario: Page deleted
- **WHEN** staff delete the tests that hold the page and then the page, and an author makes another test from the template
- **THEN** the item bank holds the page again, and the test presents it

### Requirement: Points of a section
The questions of a section SHALL give together the points the template asks of it, by the maxima they declare, in whatever number. Another sum SHALL be refused with 422, naming the section, its sum, and the points asked for; a question that declares no maximum SHALL be refused, naming it.

#### Scenario: Question missing
- **WHEN** an author gives TWK, which asks for 150 points, 29 questions of 5 points
- **THEN** the assessment platform refuses with 422, naming TWK, 145, and 150, and the item bank holds no new test

#### Scenario: Ten gaps in one question
- **WHEN** an author fills a section of 40 points with 30 questions of 1 point and one question of ten gaps that gives 1 point for each
- **THEN** the test is created, and a candidate who answers everything right gets the section's 40 points

### Requirement: Points of an answer
A section of a template SHALL state what one answer to its questions gives, such as an option chosen or a gap filled, from the worst answer to the best. The worst answer to a question SHALL give what the section states, and so SHALL the best where the worst gives other than 0; where it gives 0, "Points of a section" says the rest. A question that scores otherwise, one of a question set included, SHALL be refused with 422, naming it, what its answers give, and what the section asks for.

#### Scenario: Attitude asked with one right option
- **WHEN** an author gives TKP of the template of SKD CPNS, whose options give 1 to 5 points, a question whose right option gives 5 points and any other none
- **THEN** the assessment platform refuses with 422, naming that question, 1 to 5, and 0 to 5, and the item bank holds no new test

#### Scenario: Wrong answer that costs nothing
- **WHEN** an author gives VERBAL of the template of SIMAK UI, whose wrong answers take 1 point away, a question of 4 points whose wrong answers take none
- **THEN** the assessment platform refuses with 422, naming that question

#### Scenario: Cost in a section without one
- **WHEN** an author gives TWK a question set whose second question takes 1 point away for a wrong answer
- **THEN** the assessment platform refuses with 422, naming the set and its second question

### Requirement: Question that does not show what an answer gives
A question whose document does not show what an answer gives (`specs/qti/content-inspection` "Scores of one answer") SHALL be taken for a section, since it may well score as the section does.

#### Scenario: Question whose scoring is not shown
- **WHEN** an author gives TWK an imported question whose rules multiply its points
- **THEN** the test is created

### Requirement: Places of a section
Where a template gives each question of a section a weight or a time of its own, the section SHALL have as many places as the template states, each filled by one question in the order named, and each question SHALL give the points of its place. The items of a question set named there SHALL take the places in the set's order, without its instructions.

#### Scenario: Second task counts twice
- **WHEN** an author fills the two places of Writing of IELTS Academic, and a marker gives both tasks 24 of 36 points
- **THEN** the second task counts twice in the band, as in the reference simulation

#### Scenario: Question of other points
- **WHEN** the second place of a section asks for 36 points, and the question named second gives 2
- **THEN** the assessment platform refuses with 422, naming the second question

### Requirement: Question sets in a template
A question set named in a section without places SHALL stand in it whole, in its version, with its order and its instructions, and SHALL count with the points of its items. A set that presents only some of its items SHALL be refused with 422, naming it, since its points differ from one candidate to another.

#### Scenario: Three passages
- **WHEN** an author fills Reading of IELTS Academic, which asks for 40 points, with three sets of 13, 13, and 14 points
- **THEN** the test is created, and a candidate reads each set's instructions with its questions alone

#### Scenario: Set that presents five of twenty
- **WHEN** a request names in a section a set that presents 5 of its 20 items
- **THEN** the assessment platform refuses with 422, naming the set

### Requirement: Assembly of a test from a template
The assessment platform SHALL refuse to return or revise an assembly of a test made from a template, as it does for an imported test, with 409 and `test_not_assembled`. Such a test SHALL be changed by "Exchanged questions" of `specs/platform/item-bank`, and SHALL be returned with the identifier of its template.

#### Scenario: Assembly asked for
- **WHEN** an author requests the assembly of a test made from a template
- **THEN** the assessment platform refuses with 409 and the code `test_not_assembled`

#### Scenario: Third question exchanged
- **WHEN** an author exchanges the third of the 30 questions of a test made from a template
- **THEN** version 2 holds the new question third and every other question as before, and the test is returned with the identifier of its template

### Requirement: Cohort scores of a template
A template SHALL state the cohort scores that its candidates read (`specs/platform/cohort-scoring`), `standardised` where the template's questions carry no parameters of item response theory. An examination of a test made from a template SHALL hold them unless the request that creates it states others, as an empty list states none. A request that leaves them to the template SHALL need no `content:read` for them.

#### Scenario: Seven standardised scores
- **WHEN** a coordinator creates an examination of a test made from the template of UTBK SNBT, and states no cohort scores
- **THEN** the examination holds seven `standardised` cohort scores with the mean 500 and the standard deviation 100, and is published without another entry there

#### Scenario: Released at completion
- **WHEN** an administrator creates such an examination with `results_released` `at_completion`
- **THEN** the assessment platform refuses with 422, naming `results_released`, and the staff interface says beside that choice that some scores of the test need the results of all candidates

#### Scenario: Other scores stated
- **WHEN** an author who may create examinations states for such an examination seven cohort scores with the mean 510
- **THEN** the examination holds those

#### Scenario: Cohort score that staff alone read
- **WHEN** a testing programme computes beside its scores an ability that no candidate reads
- **THEN** its template states no cohort score, and the results of an examination of it can be released at completion

### Requirement: Standardised score in the place of an ability
A score that a testing programme places from an ability, and its template standardises over the cohort, SHALL have no level in the template, since it says where a candidate stands among the others and not what they can do. A candidate SHALL read beside it the points it is computed from.

#### Scenario: Subject of TKA
- **WHEN** 30 candidates of a test made from the template of Antropologi of TKA, whose reference simulation places an ability and gives its category, have their results
- **THEN** each reads their standardised score and beside it their points of 25, and no category

### Requirement: Cohort scores of another test
A change that gives a draft another test and states no cohort scores SHALL give it those of that test's template, and none where the test was not made from one, in the place of all it holds, those that staff stated included, since each names an outcome of the test before. A change to another version of the same test SHALL leave those the examination holds.

#### Scenario: Another test for a draft
- **WHEN** the coordinator gives a draft of that test one made from the template of Antropologi of TKA, and then an imported one
- **THEN** the draft holds the one cohort score of Antropologi, and then none

#### Scenario: Scores that staff stated, and another test
- **WHEN** a draft whose seven cohort scores an author changed to the mean 510 is given a test made from the template of Antropologi of TKA, and then its first test again
- **THEN** it holds the one of Antropologi, and then the seven of the template of UTBK SNBT with the mean 500

#### Scenario: Outcome that no cohort score sets any more
- **WHEN** a draft of that test is given an imported test that declares the test outcome `PU_STD` `externalMachine`, a single float
- **THEN** the draft holds no cohort score, and needs the score `PU_STD` of each candidate
