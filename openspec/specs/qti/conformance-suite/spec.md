# qti/conformance-suite Specification

## Purpose

Defines what a complete implementation of QTI 3.0.1 does, as public fixtures any QTI implementation or player can be run against.

## Requirements

### Requirement: Built from public sources
Every fixture SHALL be derived from publicly available 1EdTech documents and SHALL cite the document and section it derives from. A citation of the QTI 3.0.1 information model, in a fixture or in the interpretation record, SHALL name a section by the number and title it has there, and SHALL quote what that section says, with `...` where the quotation leaves text out.

#### Scenario: Fixture without a citation
- **WHEN** a fixture names no public document and section
- **THEN** the suite's check fails and names the fixture

#### Scenario: Citation that the information model does not bear out
- **WHEN** a fixture or the interpretation record cites a section the information model does not have, one under another title, or words the section does not say
- **THEN** the suite's check fails, naming the fixture or the line of the record, and the section

### Requirement: Implementation-neutral fixtures
A fixture SHALL consist only of data and SHALL depend on no Provatia code. A runtime fixture holds QTI documents; a script of inputs with their timestamps, seed, and context; and the expected variables, state, and visible feedback after each step. A rendering fixture holds QTI documents, the actions a candidate performs, and the responses to be recorded.

#### Scenario: Another implementation runs the suite
- **WHEN** an implementer writes an adapter that feeds the inputs of the fixture for a single-selection choice item (`Q-2`) to their implementation and reports its state in the documented format, and declines the fixture of a templated item
- **THEN** the suite's runner, unmodified, reports the choice fixture as passed or failed and the templated one as pending

### Requirement: Random choices in fixtures
Where an outcome depends on a random choice, a runtime fixture SHALL state the property every valid choice has (a permutation, one in another order than the content declares, a subset of a given size, a value in a range), and SHALL let later steps refer to the choice the implementation reports.

#### Scenario: Reported order used by a later step
- **WHEN** a fixture records the order an implementation reports for a shuffled choice interaction of choices `A`, `B`, and `C`, and a later step responds with the first choice of that recorded order
- **THEN** the response sent is the first choice the implementation presented, whichever it is

#### Scenario: Shuffled choices
- **WHEN** a fixture for a shuffled choice interaction of the choices `A`, `B`, `C`, and `D`, with `D` fixed last, is run against an implementation that reports the order `C A B D` and one that reports `B C A D`
- **THEN** the fixture passes for both

#### Scenario: Choices left unshuffled
- **WHEN** a fixture for a shuffled interaction of ten choices asks for another order than the declared one, and the implementation reports the choices as declared
- **THEN** the fixture fails

### Requirement: Rendering fixtures
For every construct that reaches the candidate, the suite SHALL provide a fixture stating the actions a candidate performs and the response to be recorded.

#### Scenario: Match interaction
- **WHEN** a driver performs the associations a match rendering fixture prescribes
- **THEN** the response recorded equals the response the fixture expects

### Requirement: Coverage matrix
The suite SHALL include a matrix listing every element and attribute the QTI 3.0.1 XSD declares. Each entry SHALL name the fixtures that exercise it or be marked as having no behaviour of its own, with the reason. The coverage check SHALL fail for any other entry except the entries of `qti-custom-interaction` and `qti-custom-operator` and of their attributes.

#### Scenario: Element without a fixture
- **WHEN** an element of the XSD has no fixture and no recorded reason
- **THEN** the coverage check fails and names the element

### Requirement: Certification guide identifiers
Where the QTI 3 Conformance Certification Guide assigns a feature identifier to a behaviour, the fixture SHALL carry that identifier.

#### Scenario: Fixture of an identified feature
- **WHEN** a fixture exercises the behaviour the guide identifies as `Q-2`
- **THEN** the fixture carries the identifier `Q-2`

### Requirement: Feature A-11 shown
The suite SHALL hold a rendering fixture of a candidate whose PNP document gives `breaks` as true, who pauses the assessment and returns by the controls of the player under test, and a runtime fixture of the same pause, both of feature A-11.

#### Scenario: Break shown by a player
- **WHEN** the rendering fixtures run against a player in which a candidate granted breaks finds no control to pause
- **THEN** the fixture of A-11 fails, and the report counts the failure for A-11, Elevated Accessibility

### Requirement: Conformance report
The suite's runner SHALL report each runtime fixture as passed, as failed with the step and the first mismatch, or as pending when the implementation declines to run it. It SHALL also report the results of a run by feature identifier of the QTI 3 Conformance Certification Guide, by the guide's Basic and Advanced levels, and for the features the guide treats as elective, and SHALL name, for a feature that no fixture of the report carries, the kinds of fixture that do.

#### Scenario: Report by identifier
- **WHEN** the suite is run against an implementation that passes two of the three fixtures carrying `Q-2` and fails the third
- **THEN** the report lists `Q-2` with 2 passed and 1 failed

#### Scenario: Report by level
- **WHEN** the suite is run against an implementation on 10 fixtures, 4 of features the guide requires at the Basic level, 4 of features it requires at the Advanced level, and 2 of one elective feature, and the implementation fails 1 of the Advanced fixtures
- **THEN** the report lists the Basic level with 4 passed and 0 failed, the Advanced level with 3 passed and 1 failed, and the elective feature with 2 passed and 0 failed

#### Scenario: Feature of another kind of fixture
- **WHEN** the runtime fixtures are run, and only package fixtures carry `P-1` and no fixture carries `P-13`
- **THEN** the report refers for `P-1` to the package fixtures, and says of `P-13` that it has no fixture

### Requirement: Recorded interpretations
Where a public document is ambiguous, silent, or inconsistent with another, the suite SHALL record the passage, the interpretation taken, and the reason, and every fixture that depends on the interpretation SHALL refer to that record.

#### Scenario: Fixture depending on a recorded reading
- **WHEN** a fixture scores an item whose response processing names the `match_correct` template by a location without the `.xml` extension, which entry INT-001 of the interpretation record reads as the template
- **THEN** the fixture refers to INT-001, which states the reading and why it was chosen
