# qti/conformance-suite Specification

## Purpose

Defines what a complete implementation of QTI 3.0.1 does, as public fixtures any QTI implementation or player can be run against.

## Requirements

### Requirement: Built from public sources
Every fixture SHALL be derived from publicly available 1EdTech documents and SHALL cite the document and section it derives from. A citation of the QTI 3.0.1 information model, in a fixture or in the interpretation record, SHALL name a section by the number and title it has there, and SHALL quote what that section says. What a fixture quotes of another document SHALL stand in it. A quotation has `...` where it leaves text out.

#### Scenario: Fixture without a citation
- **WHEN** a fixture names no public document and section
- **THEN** the suite's check fails and names the fixture

#### Scenario: Citation that the information model does not bear out
- **WHEN** a fixture or the interpretation record cites a section the information model does not have, one under another title or none, or words the section does not say
- **THEN** the suite's check fails, naming the fixture or the line of the record, and the section

#### Scenario: Quotation that its document does not hold
- **WHEN** a fixture quotes the QTI 3 Conformance Certification Guide with a word that the guide does not say, or with one word alone, which nobody could look up
- **THEN** the suite's check fails, naming the fixture, the document, and the quotation

### Requirement: Implementation-neutral fixtures
A fixture SHALL consist only of data and SHALL depend on no Provatia code. A runtime fixture holds QTI documents; a script of inputs with their timestamps, seed, and context; and the expected variables, state, and visible feedback after each step. A rendering fixture holds QTI documents, the actions a candidate performs, and the responses to be recorded.

#### Scenario: Another implementation runs the suite
- **WHEN** an implementer writes an adapter that feeds the inputs of the fixture for a single-selection choice item (`Q-2`) to their implementation and reports its state in the documented format, and declines the fixture of a templated item
- **THEN** the suite's runner, unmodified, reports the choice fixture as passed or failed and the templated one as pending

### Requirement: Documents that a reader can tell apart
Two fixtures of the suite SHALL give no two items, tests, or stimuli that differ one identifier, so that an implementation can hold the whole suite at once; a package is read by itself. In a runtime fixture, each interaction that may hold a prompt SHALL have one, and each hotspot a label.

#### Scenario: Two items of one identifier
- **WHEN** an item of one fixture has the identifier of an item of another fixture, and holds other content
- **THEN** the suite's check fails, naming both fixtures and the identifier

#### Scenario: Hotspot without a label
- **WHEN** a hotspot of a runtime fixture's item has no `hotspot-label`
- **THEN** the suite's check fails, naming the fixture and the hotspot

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
For every construct that reaches the candidate, the suite SHALL provide a fixture stating the actions a candidate performs and the response to be recorded. A text that a fixture expects not to be shown or read aloud SHALL stand in its documents, since the fixture would otherwise pass whatever a player does.

#### Scenario: Match interaction
- **WHEN** a driver performs the associations a match rendering fixture prescribes
- **THEN** the response recorded equals the response the fixture expects

#### Scenario: Hidden text that no document holds
- **WHEN** a rendering fixture expects the text "A mon" to be hidden, and its item says "A moon"
- **THEN** the suite's check fails, naming the fixture and the text

### Requirement: Every element and attribute covered
Each element and attribute the QTI 3.0.1 XSD admits in a document SHALL stand in a document of a fixture, or the suite SHALL record why no fixture shows it: it has no behaviour of its own, a vendor gives its behaviour, or it is a hint that the player leaves out. The suite's check SHALL fail for any other, for a record that nothing needs, and for a document that no fixture names, and name it.

#### Scenario: Element without a fixture
- **WHEN** no document of a fixture holds an element of the XSD, and the suite records no reason for it
- **THEN** the suite's check fails and names the element

#### Scenario: Reason that nothing needs
- **WHEN** the suite records a reason for an attribute that a document of a fixture holds, or that the XSD does not declare
- **THEN** the suite's check fails and names the attribute

#### Scenario: Document that its fixture names nowhere
- **WHEN** the directory of a runtime fixture holds an item that neither the fixture's file nor another of its documents names
- **THEN** the suite's check fails and names the item, which no implementation reads

### Requirement: Certification guide features
A fixture SHALL list the features of the QTI 3 Conformance Certification Guide whose behaviour it shows, by the guide's identifiers. The suite's check SHALL fail for a listed feature that a document can use and none of the fixture's does, for a feature that one of them uses and the level of the listed ones does not require, and for one that no fixture lists, unless the guide leaves it elective and the suite records why.

#### Scenario: Feature that no document uses
- **WHEN** a fixture lists `T-2`, time limits of the test, and the only time limits of its documents are those of a test part
- **THEN** the suite's check fails, naming the fixture and `T-2`

#### Scenario: Document beyond the level of its fixture
- **WHEN** a fixture lists features that the guide requires at the Basic level alone, and its test shuffles a section, `S-4`, which the guide requires at the Advanced level
- **THEN** the suite's check fails and names the test and `S-4`, for which an implementation of the Basic level would fail the fixture

#### Scenario: Required feature without a fixture
- **WHEN** no fixture lists `A-11`, which the guide requires for Elevated Accessibility
- **THEN** the suite's check fails and names `A-11`

#### Scenario: Elective feature without a fixture
- **WHEN** no fixture lists `A-25`, which the guide leaves elective, and the suite records no reason for it
- **THEN** the suite's check fails and names `A-25`

#### Scenario: Break shown by a player
- **WHEN** the rendering fixtures run against a player in which a candidate whose PNP document gives `breaks` as true finds no control to pause
- **THEN** the fixture of `A-11` fails, and the report counts the failure for `A-11`, Elevated Accessibility

### Requirement: Verdict on each fixture
The suite's runner SHALL report each runtime fixture as passed, as failed with the step and the first mismatch, or as pending when the implementation declines to run it, and SHALL succeed only when every one passed. An adapter that ends, or gives no answer in time, SHALL end the run, which names the fixture and the step.

#### Scenario: Fixture the implementation declines
- **WHEN** an implementation answers the opening of a fixture with `pending` and the reason that choice interactions are not supported
- **THEN** the runner reports the fixture as pending with that reason, and does not succeed

#### Scenario: Adapter that ends
- **WHEN** an adapter ends at the second input of a fixture
- **THEN** the run ends without success and names the fixture and that step

### Requirement: Conformance report
The report of a run SHALL give the results by feature identifier of the QTI 3 Conformance Certification Guide, by the guide's Basic and Advanced levels, and for the features the guide treats as elective, and SHALL name, for a feature that no fixture of the run carries, the kinds of fixture that do.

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

#### Scenario: Choices of two interactions with one identifier
- **WHEN** an item of a fixture gives the identifier `Venus` to a hottext and to a choice of its order interaction, and the fixture does not refer to INT-016, which reads the identifiers of choices as unique within their interaction alone
- **THEN** the suite's check fails and names the item and `Venus`, for which an implementation that reads them as unique in the item would refuse the fixture
