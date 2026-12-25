# qti/content-inspection Specification

## Purpose

Derives from a QTI document, without executing it, how an item appears in each QTI view, which catalog cards a PNP document selects, what it declares, and which features it uses.

## Requirements

### Requirement: Views by role
The library SHALL produce an item as it is to be seen in a given QTI view (`author`, `candidate`, `proctor`, `scorer`, `testConstructor`, `tutor`). Rubric blocks SHALL be limited to those whose `view` includes the requested view.

#### Scenario: Scorer view
- **WHEN** the `scorer` view of an extended text item is produced
- **THEN** it contains the rubric block declared for scorers and not the one declared for candidates

### Requirement: Content the candidate view omits
The `candidate` view SHALL omit correct responses, mappings, response processing, template processing, outcome declarations, template and context declarations, whose values can be a correct response, and feedback content, wherever the item holds them: as all that an interaction holds, and in an element of a vendor kept as written, whose catalogs it omits as well, since nothing says for which candidates their cards are.

#### Scenario: Candidate view of a choice item
- **WHEN** the `candidate` view of a choice item is produced
- **THEN** it contains the prompt and choices and no correct response, mapping, processing rule, or feedback

#### Scenario: Withheld content in every place of every interaction
- **WHEN** the `candidate` view is produced of an item with any interaction, in which feedback, a rubric block of scorers, or a correct response stands in any place that its declaration admits
- **THEN** it holds nothing of it

#### Scenario: Template default that makes the correct response
- **WHEN** the `candidate` view is produced of an item whose template processing sets the correct response from a template variable it leaves at its default value
- **THEN** it holds neither that variable's declaration nor any context declaration

#### Scenario: Correct response in a vendor's element outside the content
- **WHEN** the `candidate` view is produced of an item in which a vendor's element of the companion materials holds a correct response, a rubric block of scorers, and a catalog
- **THEN** it holds the vendor's element without any of them

#### Scenario: Feedback in a catalog card
- **WHEN** the `candidate` view is produced of an item whose catalog card holds inline feedback
- **THEN** it holds the card without the feedback

### Requirement: Catalogs of omitted content
A view SHALL hold, of an item's catalogs, wherever they stand, only those that content it holds, or a card of another catalog it holds, refers to: the cards of another would give content it omits in another form.

#### Scenario: Catalog of what a view omits
- **WHEN** the `candidate` view is produced of an item whose feedback block refers to a catalog of the item, and whose prompt refers to another
- **THEN** it holds the catalog of the prompt and not the catalog of the feedback

#### Scenario: Catalog that only omitted content leads to
- **WHEN** the `candidate` view is produced of an item whose feedback refers to a catalog whose card refers to another
- **THEN** it holds neither catalog

#### Scenario: Catalog inside content that a view holds
- **WHEN** the `candidate` view is produced of an item in which a rubric block for candidates, a template block, and a portable custom interaction each hold a catalog that they refer to and one that only a feedback block refers to
- **THEN** it holds each with the first catalog and without the second

#### Scenario: Catalog of the companion materials
- **WHEN** the `candidate` view is produced of an item in whose companion materials a vendor's element refers to one catalog of the item, and a rubric block of scorers inside it to another
- **THEN** it holds the first catalog and not the second

### Requirement: Catalog cards for a PNP document
Given a PNP document, the library SHALL limit the catalog cards of a view to those whose support the PNP document activates at initialisation or offers as an option, and SHALL omit cards whose support the PNP document prohibits or does not mention.

#### Scenario: Sign language requested
- **WHEN** a view is produced for a PNP document that activates `sign-language` and the item carries `sign-language` and `braille` cards
- **THEN** the view contains the `sign-language` card and not the `braille` card

#### Scenario: Support offered as an option
- **WHEN** a view is produced for a PNP document that offers `glossary-on-screen` as an option and the item carries `glossary-on-screen` and `keyword-translation` cards
- **THEN** the view contains the `glossary-on-screen` card and not the `keyword-translation` card

#### Scenario: Prohibited support
- **WHEN** a view is produced for a PNP document that activates `audio-description` and `sign-language` at initialisation and prohibits `audio-description`, and the item carries `audio-description` and `sign-language` cards
- **THEN** the view contains the `sign-language` card and not the `audio-description` card

### Requirement: Document description
The library SHALL describe any valid document without executing it: its kind, QTI identifier, title, outcome variables with their types and the `normal-minimum`, `normal-maximum`, `external-scored`, `view`, and `interpretation` each declares, the interactions it uses, a portable custom interaction by its type, the context variables it and the items it refers to declare, with their types, and, for a test or a section document, whether it has adaptive sections and which CAT engines they reference.

#### Scenario: Test with a declared score range
- **WHEN** a test declaring a `SCORE` outcome with `base-type="float"` and `normal-maximum="40"` is described
- **THEN** the description lists `SCORE` as a float outcome with a maximum of 40

#### Scenario: Outcome for candidates
- **WHEN** a test declaring a `TWK` outcome with `view="candidate"` and `interpretation="Tes Wawasan Kebangsaan"` is described
- **THEN** the description lists `TWK` with the view `candidate` and that interpretation

#### Scenario: Outcome scored by a person
- **WHEN** an item declaring a `SCORE` outcome with `external-scored="human"` and `normal-maximum="5"` is described
- **THEN** the description lists `SCORE` as scored externally by a person, with a maximum of 5

#### Scenario: Test with an adaptive section
- **WHEN** a test holding a section with adaptive selection whose `qti-adaptive-engine-ref` has the `href` `https://cat.example.org/engine`, and a fixed section of one item with a choice interaction and one with a text entry interaction, is described
- **THEN** the description states that the test has adaptive sections, names `https://cat.example.org/engine` as the CAT engine referenced, and lists the choice and text entry interaction types

#### Scenario: Portable custom interactions of two types
- **WHEN** an item holding two portable custom interactions of the type identifier `urn:fdc:example.org:fuel` and one of `urn:fdc:example.org:heat` is described
- **THEN** the description lists one of each type

#### Scenario: Section document and shared stimulus
- **WHEN** a section document holding a reference to an item with a choice interaction is described, and so is a shared stimulus
- **THEN** the section's description gives the kind section, its identifier and title, and the choice interaction type, and the stimulus's gives the kind stimulus, its identifier and title, and no outcome and no interaction type

#### Scenario: Context variables of a test and its items
- **WHEN** a test that declares the context variable `COHORT` as a single string, and refers to an item that declares `SUBJECTS` as multiple identifiers and to one, in a section document, that declares `COHORT` as a single integer, is described
- **THEN** the description lists `COHORT` as a single string, `SUBJECTS` as multiple identifiers, and `COHORT` as a single integer, in that order

### Requirement: Conformance feature inventory
For any valid document, the library SHALL report the conformance features it uses, identified by the feature identifiers of the QTI 3 Conformance Certification Guide.

#### Scenario: Choice item with a response processing template
- **WHEN** the inventory is requested for an item with one choice interaction scored by the `match_correct` template
- **THEN** the inventory includes `Q-2` and `I-9b` and does not include `I-9a`

### Requirement: Vendor-defined extensions are identified
For any valid document, the library SHALL report, with its location, each element whose behaviour a vendor defines: each `qti-custom-interaction`, each `qti-custom-operator`, and each `qti-selection` and `qti-ordering` that carries an attribute or an element of a vendor's namespace (interpretation INT-132).

#### Scenario: Custom operator in response processing
- **WHEN** an item's response processing contains a `qti-custom-operator`
- **THEN** the library reports the operator and its location

#### Scenario: Selection by a vendor's algorithm
- **WHEN** a section of a test declares a `qti-selection` with an attribute of a vendor's namespace, and a `qti-ordering` with none
- **THEN** the library reports the selection and its location, and does not report the ordering

### Requirement: Structure of a test
The description of a test SHALL give its own time limits, and its test parts in order, each with its identifier, its title where it has one, its navigation and submission modes, and its time limits, and the sections of each part in order, nested as they are, each with its identifier, title, time limits, the identifiers of the item references it holds, and the number its selection presents.

#### Scenario: One part of three sections
- **WHEN** a test of one nonlinear test part with a `max-time` of 6000 seconds, holding three sections of 30, 35, and 45 item references, is described
- **THEN** the description gives the test no time limit of its own, the part with its nonlinear navigation and its maximum of 6,000 seconds, and its three sections in order with 30, 35, and 45 item references and no time limit of their own

#### Scenario: Section that selects
- **WHEN** a section holding 40 item references selects 20 of them, with a `max-time` of 2550 seconds, is described
- **THEN** the description gives the section with 40 item references, 20 presented, and a maximum of 2,550 seconds
