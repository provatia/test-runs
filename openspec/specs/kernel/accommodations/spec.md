# kernel/accommodations Specification

## Purpose

Defines how the PNP document supplied when an attempt starts is applied to that attempt.

## Requirements

### Requirement: PNP document for an attempt
The kernel SHALL accept, with the request that starts an attempt, a PNP document conforming to the QTI 3 profile of AccessForAll PNP 3.0, carried as XML text in a member of the JSON request, of at most 65,536 bytes of UTF-8, and SHALL refuse to start the attempt with an invalid or a longer document.

#### Scenario: Document too long
- **WHEN** an attempt is started with a PNP document of 65,537 bytes, and another with one of 65,536 bytes
- **THEN** the kernel refuses the first start, naming `/pnp_document`, and starts the second attempt

#### Scenario: Invalid document
- **WHEN** an attempt is started with a PNP document whose `magnification` gives `all-content` the `zoom-amount` `large`, which is not a number
- **THEN** the kernel refuses to start the attempt and returns a diagnostic naming the line and column of `zoom-amount`

### Requirement: Additional testing time from the PNP document
The kernel SHALL create the attempt's test session with the additional testing time its PNP document declares, though an `activate-as-option-set` names it, since the time is a condition of the whole attempt that no candidate turns on, unless its `prohibit-set` names it.

#### Scenario: Fixed additional minutes
- **WHEN** an attempt is started with a PNP document declaring 15 additional minutes in a delivery whose test has a 30-minute maximum
- **THEN** the attempt reports 45 minutes remaining at its start

#### Scenario: Prohibited additional testing time
- **WHEN** an attempt is started with a PNP document declaring 15 additional minutes whose `prohibit-set` names `additional-testing-time`, in a delivery whose test has a 30-minute maximum
- **THEN** the attempt reports 30 minutes remaining at its start

### Requirement: Additional testing time refused
The kernel SHALL refuse a start, whether or not the candidate has an open attempt in the delivery, whose PNP document declares a time multiplier below 1 or not finite, since the AccessForAll PNP 3.0 information model gives the multiplier as additional time (sections 4.1.20 and 5.6.1), or a negative number of minutes.

#### Scenario: Multiplier below 1
- **WHEN** a client starts an attempt with a PNP document declaring a time multiplier of 0.5, for a candidate who has an open attempt in the delivery
- **THEN** the kernel refuses the start, naming the PNP document

#### Scenario: Multiplier not finite
- **WHEN** a client starts an attempt with a PNP document declaring the time multiplier `INF`
- **THEN** the kernel refuses the start, naming the PNP document, and records no attempt

### Requirement: Supports reach the candidate
The kernel SHALL return to the candidate, with the attempt, its PNP document and which supports are active, offered, and prohibited (`specs/qti/content-inspection` "Supports of a PNP document"), and SHALL include in every item view, as a member that `specs/kernel/candidate-session` "Further item view members" lists, the catalog cards that `specs/qti/content-inspection` "Catalog cards for a PNP document" selects in each document of the view, each naming its document.

#### Scenario: Sign language activated
- **WHEN** an attempt is started with a PNP document that activates `sign-language` at initialisation
- **THEN** the attempt, as returned to the candidate, lists `sign-language` as active, and each item carries its `sign-language` cards

#### Scenario: Support offered as an option
- **WHEN** an attempt is started with a PNP document whose `magnification` gives `all-content` a `zoom-amount` of 2 and that offers `magnification` as an option
- **THEN** the attempt, as returned to the candidate, lists `magnification` as offered and not as active, and returns the PNP document whose `magnification` gives `all-content` a zoom amount of 2

#### Scenario: Cards of a shared stimulus
- **WHEN** a candidate whose PNP document activates `sign-language` at initialisation retrieves an item presenting a shared stimulus whose catalog holds a `sign-language` card and a `braille` card
- **THEN** the item view carries the stimulus's `sign-language` card, naming the stimulus, and not its `braille` card

#### Scenario: Prohibited support
- **WHEN** an attempt is started with a PNP document that prohibits `calculator-on-screen`
- **THEN** the attempt, as returned to the candidate, lists `calculator-on-screen` as prohibited

### Requirement: Cards in a review
The kernel SHALL include in the review of a completed attempt, with each item reviewed and with the review's test feedback, the catalog cards that `specs/qti/content-inspection` "Catalog cards for a PNP document" selects in each document shown, each naming its document.

#### Scenario: Cards in a review
- **WHEN** a candidate whose PNP document activates `sign-language` at initialisation reviews a completed attempt whose reviewed item's catalog holds a `sign-language` card and a `braille` card
- **THEN** the review of the item carries the item's `sign-language` card, naming the item, and not its `braille` card

### Requirement: Catalogs leave the candidate's markup
No markup the kernel returns to a candidate, of an item, a shared stimulus, a rubric block, or test feedback, SHALL carry a catalog.

#### Scenario: Markup without catalogs
- **WHEN** a candidate whose PNP document prohibits `audio-description` retrieves, submits, and reviews an item whose catalog holds an `audio-description` card and a `braille` card
- **THEN** no markup of the item view, the submission, or the review carries either card

### Requirement: Returning the PNP document
The kernel SHALL return an attempt's PNP document unchanged, including supports the kernel does not act on, to clients with the attempt and with its result, and SHALL leave it out of a list of attempts, which a monitor reads every few seconds: 100 documents would make a page of up to 6.25 MiB.

#### Scenario: Support the kernel does not act on
- **WHEN** an attempt is started with a PNP document that describes a physical environment need
- **THEN** the attempt and its result return the document with that need intact, and a list of the delivery's attempts returns none

### Requirement: Additional time for each timed unit
A client starting an attempt SHALL be able to give additional seconds for each timed unit it names, the test or a test part, section, or item reference by its identifier, and the kernel SHALL give each unit named those seconds in place of the additional testing time of the attempt's PNP document, and every other unit that of the PNP document. It SHALL refuse a start that names a unit the test does not hold, or gives a number of seconds below 0.

#### Scenario: Two parts, two allowances
- **WHEN** an attempt of a test whose first part allows 7,200 seconds and whose second allows 600 is started with 1,800 additional seconds for the first and 300 for the second
- **THEN** the attempt reports 9,000 seconds for the first part and 900 for the second

#### Scenario: Unit the test does not hold
- **WHEN** a client starts an attempt with additional seconds for `P3`, which the test does not hold
- **THEN** the kernel refuses the start with 422 and the code `invalid_request`, naming `P3`, and records no attempt

#### Scenario: Unit the test does not hold, with an attempt open
- **WHEN** a client starts an attempt with additional seconds for `P3`, which the test does not hold, for a candidate who has an open attempt in the delivery
- **THEN** the kernel refuses the start with 422 and the code `invalid_request`, naming `P3`
