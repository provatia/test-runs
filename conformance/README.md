# Conformance suite

Fixtures, written from public 1EdTech documents only, against which any QTI 3.0.1 implementation or player can be run, and the tools that check and run them, as `specs/qti/conformance-suite` requires. The runner is `tools/provatia-conformance`, and Provatia's runtime is run through `tools/provatia-runtime-adapter`.

## Commands

`check`, `run`, and `report` are commands of `cargo run --package provatia-conformance --`. Each reads the repository from its root and exits with status 1 when it fails.

| Command | Does | Fails when |
|---|---|---|
| `conformance/fetch-sources.sh [--record]` | Downloads the [fetched sources](#fetched-sources); `--record` adds the checksums that `sources.sha256` lacks | A file differs from its checksum, or has none |
| `pnpm generate-media` | Draws the images and the tone of the fixtures and of the gallery of `@provatia/player-components`, and the tone of `content/operations`, so that they hold no third-party material; every run writes the same pixels and samples. It does not write the SVG images, which are documents of their own, or the one-second video of `rendering/catalog/sign-language` and `sign-language-default-entry` | |
| `conformance/validate-documents.sh <directory>...` | Validates offline, with `xmllint`, the QTI documents, the manifests, and the PNP documents below the directories against their XSDs | A document does not validate |
| `check` | Checks the suite, as [below](#what-check-checks) | A rule is broken |
| `run -- <adapter> [<argument>...]` | Runs every runtime fixture against an implementation through its [adapter](#adapter-protocol), and writes the [report](#conformance-report). Provatia's adapter is `target/debug/provatia-runtime-adapter`, after `cargo build --workspace` | A fixture fails or is pending, or the adapter misses the [deadline](#adapter-protocol) |
| `report <verdicts>` | Writes the [report](#conformance-report) of a player from the file of its verdicts on the rendering fixtures | A fixture failed, or the file does not give each rendering fixture one verdict |
| `pnpm --filter @provatia/player-components test-rendering` | Runs the [rendering fixtures](#rendering-fixtures) against Provatia's player, and writes its verdicts to `packages/player-components/test-results/rendering-verdicts.txt` | A fixture fails |

### What `check` checks

| Of | Rule |
|---|---|
| A fixture's format | It matches the JSON Schema in `schemas/` that the first component of its identifier names |
| Its sources | It cites one or more, each a document of [Public sources](#public-sources) with a section. One of the information model has the number and title of the section, and quotes what the section says; a quotation of another stands in its page. Each has `...` where it leaves text out, and one piece long enough to look up |
| Its documents | Each reads, unless the creation of the fixture's session must be rejected, and is named by the fixture's file or another of its documents, but in a package. No identifier is a choice's of two interactions, unless the fixture names INT-016, by which it may be. In a runtime fixture each interaction that may hold a prompt has one, and each hotspot a label. In a rendering fixture a text it expects hidden or unspoken stands in one of them |
| Its features | Appendix A of the Conformance Certification Guide lists each, and one that a document can use is used by a document of the fixture, as INT-024 reads it. None of its documents uses a feature that the level at which the fixture [counts](#conformance-report) does not require |
| All fixtures | Each document stands in the directory of one, and no two fixtures give one identifier to documents that differ, those of packages aside. One of them lists each feature of the guide, and a document of one holds each element and attribute of the QTI XSD, but for the [coverage exclusions](#coverage-exclusions), which excuse no feature that the guide requires at a level or for Elevated Accessibility |
| The [interpretation record](interpretations.md) | Its citations of the information model hold as those of a fixture do, each entry is relied on by a fixture, a test, or a source, and each name of an entry in the repository has one |
| The model of `provatia-qti` | It reads each element and attribute of the QTI XSD, and of the PNP profile's below `access-for-all-pnp`, the document of one candidate: no client sends the records of several |

## Layout

| Path | Holds |
|---|---|
| `fixtures/runtime/` | [Runtime fixtures](#runtime-fixtures) |
| `fixtures/rendering/` | [Rendering fixtures](#rendering-fixtures) |
| `fixtures/package/` | [Package fixtures](#package-fixtures) |
| `schemas/` | The JSON Schemas of the fixture formats |
| `feature-constructs.tsv` | The [constructs](#feature-constructs) by which a document uses a feature |
| `coverage-exclusions.tsv` | The [coverage exclusions](#coverage-exclusions) |
| `corpus-exclusions.tsv` | The [corpus exclusions](#corpus-exclusions) |
| `interpretations.md` | Each ambiguity of a public document, and the reading taken |
| `empty-state-adapter.sh` | An [adapter](#running-the-suite-against-another-implementation) that reports no state |
| `fetch-sources.sh`, `sources.sha256` | The download of the [fetched sources](#fetched-sources) and their checksums |
| `validate-documents.sh`, `catalog.xml` | Offline validation of QTI documents against the XSDs |
| `generate-media.ts`, `test/` | The script `pnpm generate-media` runs, and the test that the committed media hold what it writes, which the root's `pnpm test` runs |

## Public sources

Every fixture cites one of these documents and a section of it.

| Document | Location |
|---|---|
| QTI specification index | https://www.1edtech.org/standards/qti/index |
| QTI 3.0.1 information model | https://www.imsglobal.org/sites/default/files/spec/qti/v3/info/imsqti_asi_v3p0p1_infomodel_v1p0.html |
| QTI 3.0.1 XSD | https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd |
| QTI 3 Best Practices and Implementation Guide | https://www.imsglobal.org/spec/qti/v3p0/impl |
| QTI 3 Beginner's Guide | https://www.imsglobal.org/spec/qti/v3p0/guide |
| QTI 3 Conformance Certification Guide | https://www.imsglobal.org/spec/qti/v3p0/conf |
| QTI 3 shared vocabulary and CSS classes | https://www.imsglobal.org/spec/qti/v3p0/vocab |
| QTI 3 content package manifest XSD, the QTI 3 profile of IMS Content Packaging 1.2 | https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd |
| QTI 3 standard response processing templates | https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/ (`match_correct.xml`, `map_response.xml`, `map_response_point.xml`, `CC2_match.xml`, `CC2_match_basic.xml`, `CC2_map_response.xml`) |
| QTI 3 profile of AccessForAll PNP 3.0, XSD | https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_afa3p0pnp_v1p0.xsd |
| AccessForAll PNP 3.0 information model | https://www.imsglobal.org/spec/afa/v3p0/info |
| CAT 1.0 implementation guide | https://www.imsglobal.org/spec/cat/v1p0/impl |
| CAT 1.0 information model | https://www.imsglobal.org/spec/cat/v1p0/info |
| CAT 1.0 REST binding | https://www.imsglobal.org/spec/cat/v1p0/bind |
| QTI examples | https://github.com/1EdTech/qti-examples |
| XML Inclusions (XInclude) 1.0, Second Edition | https://www.w3.org/TR/2006/REC-xinclude-20061115 |
| XML Schema Part 1: Structures, Second Edition | https://www.w3.org/TR/2004/REC-xmlschema-1-20041028 |
| XML Schema Part 2: Datatypes, Second Edition | https://www.w3.org/TR/2004/REC-xmlschema-2-20041028 |
| Extensible Markup Language (XML) 1.0, Second Edition | https://www.w3.org/TR/2000/REC-xml-20001006 |
| Extensible Markup Language (XML) 1.0, Fifth Edition | https://www.w3.org/TR/2008/REC-xml-20081126 |
| Namespaces in XML 1.0, Third Edition | https://www.w3.org/TR/2009/REC-xml-names-20091208 |
| XML Base | https://www.w3.org/TR/2001/REC-xmlbase-20010627 |

Where the three CAT 1.0 documents disagree, fixtures follow the REST binding, and `interpretations.md` records each case.

- The standalone portable custom interaction specification is not public. The Best Practices guide defines the API in section 3.7.12 and its JSON variable binding in Appendix C.
- The Best Practices guide is cited in its document version 2.0, of 1 October 2024. Its page heads section 3.7.12.7 with the number 3.7.7 and sections 3.7.12.7.3 to 3.7.12.7.6 with 3.7.19.3 to 3.7.19.6; fixtures give the number that follows from the place.
- The Conformance Certification Guide defines the feature identifiers (`Q-2`, `I-9a`, `T-2`) and those required at the Basic and Advanced levels. Features only in its appendix are in scope, and are elective for certification unless section 3.3 requires them for Elevated Accessibility certification.

## Fetched sources

The sources are not committed, and their checksums are.

```mermaid
flowchart LR
  web["1EdTech's and W3C's sites, and the pinned<br/>commit of 1EdTech/qti-examples"] -- "fetch-sources.sh" --> sources["sources/, each file<br/>at the path of its URL"]
  sums["sources.sha256"] -- "a file that differs is removed" --> sources
  sources --> validation["XSD validation, offline<br/>through catalog.xml"]
  sources --> corpus["The corpus tests<br/>of provatia-qti"]
  sources --> check["check: what is quoted,<br/>covered, and modelled"]
  sources --> tests["The tests of the MathML and SSML<br/>declarations and of the guide's<br/>feature identifiers"]
```

| Source | Note |
|---|---|
| The QTI 3.0.1 XSD, the PNP profile's, and the content package manifest's, with every schema they import | A schema's absolute `schemaLocation` maps to its local file by prefix |
| The QTI 3.0.1 information model, the QTI 3 Best Practices and Implementation Guide, Conformance Certification Guide, and shared vocabulary, the three CAT 1.0 documents, the AccessForAll PNP 3.0 information model, XInclude 1.0, XML Schema Parts 1 and 2, the Second and Fifth Editions of XML 1.0, Namespaces in XML 1.0, and XML Base | A page of HTML each, those the site renders under `www.imsglobal.org/spec/` without the line of the token that changes with each request. The other specifications are cited and not fetched |
| The six standard response processing templates | |
| `1EdTech/qti-examples` | Also unpacked to `sources/qti-examples/`, with its commit in `.commit` |
| The PNP examples of the Best Practices guide, extracted from its page into `sources/pnp-examples/` | The no-break spaces that indent them become spaces, since XML does not read them as whitespace |

To add a source, or move to another commit of `qti-examples`:

1. Change the script, and delete any replaced line of `sources.sha256`.
2. Run the script with `--record`, which alone writes checksums.
3. Move the new line to the place of its URL in the script, and commit it with the change.

## Running the suite against another implementation

Any QTI 3.0.1 implementation is run against the runtime fixtures through an adapter written for it, with the runner and the fixtures unchanged:

```mermaid
flowchart LR
  fixtures["Runtime fixtures"] --> runner["provatia-conformance run"]
  runner -- "open, input" --> adapter["The implementation's adapter"]
  adapter -- "report, rejected, pending, error" --> runner
  runner --> report["Conformance report"]
```

| Step | What it needs |
|---|---|
| Read what a fixture asks of an implementation | [Runtime fixtures](#runtime-fixtures): the session, the inputs, the [values](#values) in the JSON binding of the Best Practices guide, and the [expectations](#expectations), with the [matchers](#random-choices) that accept any valid random choice |
| Write the adapter | [Adapter protocol](#adapter-protocol): it creates a session for each `open`, applies each `input`, and reports every member of the session it can; it answers `pending` for a session or an input the implementation does not support, and the runner reports the fixture as pending |
| Run the fixtures | `run`, as [Commands](#commands) gives |
| Read the results | [Conformance report](#conformance-report): each fixture's verdict, with the step and the first mismatch of a failure, and the results by the guide's identifiers and levels |
| Find what a failure concerns | The fixture's file, below `fixtures/` at its identifier: its `title` says what it checks, and its `sources` cite the passage |

`empty-state-adapter.sh` answers every request with a report of the fixture's subject that holds no member, `{"report": {"item": {}}}` or `{"report": {"test": {}}}`. Each fixture expects some state, or the rejection of an input, so `cargo run --package provatia-conformance -- run -- conformance/empty-state-adapter.sh` reports every runtime fixture as failed, which the test `the_empty_state_adapter_fails_every_runtime_fixture` of `provatia-conformance` checks by running the script as this command does. `tools/provatia-runtime-adapter` is a complete adapter, for Provatia's runtime.

A player is run against the [rendering fixtures](#rendering-fixtures) by a driver written for it, and a reader of content packages against the [package fixtures](#package-fixtures) by a test of its own; neither goes through the runner.

## What Provatia adds

An item may carry these beside what QTI defines. Each is an extension the XSD admits, so the item stays valid, and is named for what it does, as section 2.3.1 of the Best Practices guide asks:

| Attribute or card | On | Values | Another player | Entry |
|---|---|---|---|---|
| `data-questions` | `qti-assessment-item` | How many questions the item stands for, 0 to 999 | Counts the item as one question | INT-124 |
| `data-length-hint` | `qti-text-entry-interaction` with an `expected-length` of 1 to 20 | `dashes` | Shows no dashes for the characters missing | INT-123 |
| `data-counter-unit` | `qti-extended-text-interaction` of the class `qti-counter-up` | `words` | Counts characters | INT-098 |
| `data-clipboard` | `qti-extended-text-interaction` | `interaction` | Lets text be pasted into the answer from outside, and copied out of it | INT-098 |
| `data-least-words`, `data-greatest-words` | `qti-extended-text-interaction` | A whole number of words | Shows the same: Provatia's player shows neither | INT-120 |
| Card `ext:tests-listening` | The catalog an `audio` refers to | Empty | Shows the same | INT-120 |
| Card `ext:says-nothing` | The catalog a `video` refers to | Empty | Shows the same | INT-120 |
| `data-preparation-seconds`, `data-response-seconds` | `qti-portable-custom-interaction` of the type `urn:provatia:interaction:recording` | Seconds | Runs the module the package holds | [The recording interaction](../docs/player.md#the-recording-interaction) |

Provatia also answers otherwise, in these cases, than an engine or a player that keeps to the letter of the standard, or that computes as most do. The fixtures that show them list no feature, so that neither fails a feature by them:

| Provatia | The other | Fixtures | Entry |
|---|---|---|---|
| Gives NULL for a result that its base type cannot hold: an infinity rounded to an integer, an integer beyond 64 bits, a sum beyond the floats, the logarithm of 0 | Gives the infinity, or the larger integer | `runtime/expressions/outside-the-value-space` | INT-033 |
| Finds a NaN to be the same value as no other | Finds two NaN to be the same, as XML Schema does | `runtime/expressions/nan-beside-nan` | INT-116 |
| Computes with decimals as they are written, so that 0.1 and 0.2 make 0.3 | Computes with binary floats, and gives 0.30000000000000004 | `runtime/expressions/decimals`, `runtime/outcome-processing/weighted-tenths` | INT-119 |
| Takes a letter and its accent, typed as two characters, for the one character that looks the same | Finds two strings that differ | `runtime/text-entry/composed-letters` | INT-122 |
| Leaves out the white space around the text typed into a text entry | Keeps it, so that a right answer with a space after it is wrong | `rendering/text-entry/white-space-around` | INT-121 |
| Shows no feedback that rests on a score still awaited | Shows the feedback that the initial value of the outcome gives | `runtime/feedback/awaited-score`, `runtime/test-feedback/awaited-score` | INT-044, INT-151 |
| Awaits a score for an outcome that a CAT engine reports outside its declared range | Takes what the engine reports as the score | `runtime/adaptive-section/estimate-outside-range` | INT-155 |
| Processes the responses of an item never attempted when its session closes | Leaves the outcomes at their defaults | `runtime/completion/never-attempted` | INT-108 |
| Takes a drawing as a PNG file whatever its canvas is | Takes the format of the canvas alone | `runtime/drawing/png-from-any-canvas`, `rendering/drawing/svg-canvas` | INT-035 |

## Runtime fixtures

A runtime fixture states, as data only, what an implementation must do with a QTI item or test: the session to create, a script of inputs with their timestamps, and what the implementation must report after each. It depends on no Provatia code; an implementation is run against it through an [adapter](#adapter-protocol).

Each fixture is a directory under `fixtures/runtime/` holding a `fixture.json` and the QTI documents it uses. The fixture's identifier is its directory's path below `fixtures/`, such as `runtime/choice/single-selection`, by which the report names it. `schemas/runtime-fixture.schema.json` is the JSON Schema of `fixture.json`; the definitions it shares with the other formats are in `schemas/fixture-definitions.schema.json`, to which it refers by a relative reference.

### Members

| Member | Contents |
|---|---|
| `title` | What the fixture checks, in one sentence |
| `features` | The feature identifiers of the Conformance Certification Guide it exercises, such as `Q-2`. A feature that INT-024 gives a construct is listed only where one of the fixture's documents holds that construct |
| `sources` | One or more public passages it derives from: `document`, named as in [Public sources](#public-sources); `section`; and a `quote`, which a citation of the information model needs |
| `interpretations` | The identifiers of the entries of `interpretations.md` it depends on |
| `scenarios` | The spec scenarios it verifies, as `<spec path>#<scenario title>` |
| `subject` | `{"item": "<path>"}` or `{"test": "<path>"}`, relative to `fixture.json`, and with a test optionally `pnp`, the path of the candidate's PNP document, `pnp.xml`, whose additional testing time adjusts the maximum times of the session as INT-065 reads it. A test's item references resolve relative to the test document, and an item's `template-location` relative to the item document |
| `session` | `at`, the creation time; `seed`, a non-negative integer from which the implementation derives every random choice; optionally `context` (`candidateIdentifier`, `environmentIdentifier`, `testIdentifier`, and declared context `variables`), `additionalSeconds`, seconds added to the maximum time of each timed unit it names by identifier in place of the additional testing time of the PNP document, which is Provatia's and no part of QTI (`specs/kernel/accommodations` "Additional time for each timed unit"), `partSchedule`, the `testPart`, `opensAt`, and `closesAt` of each test part of a schedule, Provatia's too (`specs/kernel/deliveries` "Schedule of test parts"), and `expect`, what the implementation reports once the session is created |
| `steps` | The inputs in order, each with `at`, its timestamp; `input`; and optionally `expect`. Empty when the session's creation must be rejected |

Timestamps are RFC 3339 date-times with an offset. The implementation measures every duration and time limit from them alone. An input takes effect at its timestamp, once every maximum time that has elapsed by then has ended its timed unit, so that ending stands whether the input is accepted or rejected. A timed unit whose time limits allow late submission is the exception: it stays open when its maximum elapses, and ends with the first submission accepted after it.

### Inputs

| `type` | Further members | Meaning |
|---|---|---|
| `begin` | | Begin an attempt at the item, or at the current item of a test |
| `respond` | `responses`: values by response identifier | Record responses without ending the attempt |
| `submit` | optionally `endAttemptInteraction`: a response identifier | End the attempt; when the identifier is given, the attempt is ended through that end-attempt interaction |
| `navigate` | `target`: `"next"`, `"previous"`, or `{"item": "<item key>"}` | Move within a test |
| `endTestPart`, `endTest` | | The candidate ends the current test part or the test |
| `terminate` | | The delivery system ends the test |
| `suspend`, `resume` | | Suspend or resume the session |
| `grantTime` | `scope`: an identifier; `seconds` | Extend the maximum time of the test, a test part, a section, or an item reference |
| `stage` | `section`; `items`: item reference identifiers; optionally `outcomes`, and `itemOutcomes` by item reference identifier | A CAT engine's next stage of an adaptive section, with the outcome values it returns in its test result and its item results. An empty `items` ends the section |
| `noStage` | `section` | No stage will come for the adaptive section |
| `externalScore` | optionally `item`; `outcome`; `value` | A value for an externally scored outcome |
| `reevaluate` | optionally `item`; `document`: a path relative to `fixture.json` | Re-evaluate the closed item session against another version of the item |
| `comment` | `text` | A candidate comment on the item, or on the current item of a test |
| `play` | `interaction`: a response identifier | The candidate played the media of a media interaction |
| `restore` | | The delivery system saves the session and replaces it by the session restored from what it saved, as after a restart |

An item key is an item reference identifier, followed by `[n]` for the n-th instance when a section selects with replacement (`I1[2]`). In a test, `externalScore` and `reevaluate` name the item, and `externalScore` without one scores an outcome of the test; in an item fixture they omit it.

### Values

Every QTI value, in inputs and in what an implementation reports, uses the JSON binding of Appendix C of the QTI 3 Best Practices and Implementation Guide: `{"base": {"identifier": "A"}}`, `{"list": {"identifier": ["A", "C"]}}`, and `{"record": [...]}`. NULL is written by the cardinality of its variable, as Appendix C does: `{"base": null}` for single, `{"list": null}` for multiple and ordered, and `{"record": null}` for record. A float or a duration that is not finite is the string `INF`, `-INF`, or `NaN` (INT-002); a duration in years or months is not one (INT-005).

### Expectations

An `expect` holds `rejected`, and `item` or `test`, matching the subject. Every input must be accepted unless its step states `"rejected": true`; this holds also for steps without `expect`. A rejected input must leave the session as it was.

The session's `expect` may instead be `{"rejected": true}`: the implementation must reject the creation of the session, so that no session exists. Such a fixture has no steps and expects nothing reported, and the runner reads none of its documents, which may therefore be ones that do not read.

What may be expected of an item session (`item`, and each entry of a test's `items`). In a test, `feedback` and `presented` report the item as its item session control lets the candidate see it: after its last attempt, with its feedback only where `show-feedback` is true, and with nothing of it where `allow-review` is false:

| Member | Contents |
|---|---|
| `state` | `initial`, `interacting`, `suspended`, or `closed` |
| `variables` | Values by variable identifier, including the built-in `numAttempts`, `duration`, and `completionStatus` |
| `feedback` | The visible modal feedback, feedback blocks, and inline feedback, each as an object of its `element` (`qti-modal-feedback`, `qti-feedback-block`, or `qti-feedback-inline`) and of its attributes `outcome-identifier`, `identifier`, and `show-hide`, as `outcome`, `identifier`, and `showHide`; a feedback that declares no `show-hide` has its default, `show` |
| `awaitingExternalScore` | Once the session is closed, each outcome awaiting an external score, as `outcome` and `kind` (`human` or `externalMachine`) |
| `comment` | The candidate's comment held with the item session, or `null` where none is attached |
| `order` | The presented order of the choices of each shuffled interaction, by its response identifier; for a match interaction, the choices of its first set and then those of its second |
| `solution` | Once the session is closed, its response variables in the solution state, by response identifier: the correct responses of the session, or NULL where none is declared. Before, `null` |
| `solutionAvailable` | In a test, whether the candidate may enter the solution state: the session is closed and the item's effective `show-solution` is true |
| `presented` | The item as presented with its feedback, by the `id` of each element of the item's body, modal feedback, and catalogs that carries one: `null` where the item as presented holds no element with that `id`, as when its template content or feedback is hidden, and otherwise an object of `element`, its local name; `text`, its text, that of the elements inside it included, with each run of whitespace read as one space and the text trimmed; and, for an `object`, `parameters`, the `value` of each `param` by its `name` |

What may be expected of a test session (`test`):

| Member | Contents |
|---|---|
| `state` | `interacting`, `suspended`, `awaitingStage`, `awaitingOpening` while a test part of `partSchedule` has not opened, or `closed` |
| `position` | `testPart` and `item` (an item key), or `null` once the session has ended |
| `moves` | `next`, `previous`, `endTestPart`, `endTest` (each a boolean), and `items`, the item keys a candidate may navigate to |
| `variables` | Test-level values by variable identifier |
| `feedback` | The visible test feedback, each as an object of its attributes `access`, `outcome-identifier`, `identifier`, and `show-hide`, as `access`, `outcome`, `identifier`, and `showHide` |
| `presented` | The item keys of the session in order |
| `items` | Item session expectations by item key |
| `remaining` | Seconds of maximum time remaining by scope identifier, or `null` where no maximum applies |
| `rubricBlocks` | The `id` of each rubric block that applies at the position, by view (`author`, `candidate`, `proctor`, `scorer`, `testConstructor`, `tutor`): those of the test, its test part, the sections enclosing the item from the outermost, and the item, in that order |
| `stageRequest` | The adaptive stage awaited, as `section` and `itemResults` (the item results to report, in the form CAT 1.0 prescribes), or `null` |

The comparison rules:

- An object in an expectation states only what is checked: each of its members must be reported and match, and members it does not state are ignored.
- Arrays match element by element in order, except the `feedback` and `awaitingExternalScore` members of an item or a test expectation, and the `responseVariables`, `templateVariables`, and `outcomeVariables` of an item result of `stageRequest`, which match as multisets: each element expected matches a distinct element reported, with none left over.
- A value matches by what it denotes in QTI 3.0.1. The binding writes a multiple and an ordered container alike, as a `list`, so the runner reads the cardinality of each variable from its declaration in the fixture's documents: a value of multiple cardinality, an unordered container, matches as a multiset, and one of ordered cardinality in order. A `pair` matches in either order, since the association is undirected, and a `record` matches field by field, by name, in any order. An empty container and an empty string match NULL, since "Empty containers and empty strings are always treated as NULL values" (QTI 3.0.1 information model, 2.2.2).
- Integers match when they are equal. Other numbers, floats among them, match when they differ by at most 10<sup>−9</sup> times the larger of 1 and their magnitudes. Durations match when they denote the same length of time; one in years or months, or one that is not finite, matches only as written (INT-005, INT-002).

### Random choices

Where an outcome depends on a random choice, an implementation may choose differently from another with the same seed, so the fixture states a property every valid choice has. A matcher is an object whose members begin with `$`, used wherever a value or a list of identifiers is expected:

| Matcher | Matches |
|---|---|
| `{"$permutationOf": [...], "$fixed": [...], "$reordered": true}` | A permutation of the listed identifiers in which each identifier in `$fixed` keeps its position in the list. With `$reordered`, the order must differ from the listed one: a valid shuffle of ten identifiers draws the listed order once in 3,628,800 times, so a fixture asks for it where at least ten may move |
| `{"$subsetOf": [...], "$size": n, "$includes": [...]}` | Distinct identifiers drawn from the list, `$size` of them, including every one in `$includes`, in the order of the list, which a section keeps that no `qti-ordering` shuffles |
| `{"$range": [min, max]}` | A single numeric value from `min` to `max` inclusive |
| `{"$capture": "<name>"}` | Anything, and records the reported value under the name; it may be added to any of the matchers above |
| `{"$captured": "<name>"}` | A value equal to the one recorded under the name: each matches the other by these rules, so neither holds a member the other lacks. In an input, it is replaced by that value before the input is sent |

`$permutationOf` and `$subsetOf` apply to a list of identifiers, such as `presented` and the members of `order`.

## Rendering fixtures

A rendering fixture states, as data only, what a delivery system gives a player to show, what a candidate does with it, and what the player must show and record. Like a runtime fixture it depends on no Provatia code: a player is run against it by a driver written for that player, which performs the actions through the player's interface as a candidate would.

Each fixture is a directory under `fixtures/rendering/` holding a `fixture.json` and the files it uses, identified by its path below `fixtures/`, such as `rendering/choice/max-choices`. `schemas/rendering-fixture.schema.json` is the JSON Schema of `fixture.json`.

| Member | Contents |
|---|---|
| `title`, `features`, `sources`, `interpretations`, `scenarios` | As for a [runtime fixture](#members) |
| `subject` | What the player is given: an item, test feedback, or both |
| `host` | HTML the host page holds beside the player, absent when it holds none |
| `viewportWidth` | The width, in CSS pixels, of the viewport the player is shown in, absent when the fixture leaves it to the driver |
| `actions` | What the candidate does, in order; absent when the candidate does nothing |
| `expect` | What the player records and shows once the actions are done |

Members of `subject`, whose paths are relative to `fixture.json`:

| Member | Contents |
|---|---|
| `item` | The item as the delivery system presents it, its template content and feedback those the session's values show (`specs/qti/item-processing` "Presented content"), with the shared stimuli it names |
| `test` | The test the item is presented in, whose rubric blocks for the `candidate` view it is shown with: those of the test, its test part, and the sections that enclose the item's reference, outermost first |
| `testFeedback` | The test feedback of `test` to show, each by the attributes `access`, `outcome-identifier`, and `identifier`, as `access`, `outcome`, and `identifier` |
| `responses` | The responses the item's session holds when the player shows the item, by response identifier, such as the defaults an attempt starts with. One left out is NULL |
| `review` | `true` when the item is shown in the review state, after its last attempt |
| `refusal` | What the delivery system names when it refuses the submission of `item`, before the candidate acts: for each response, the attributes that declare the constraints it breaks, among `min-choices`, `max-choices`, `min-associations`, `max-associations`, `match-min`, `match-max`, `required` of a gap, `min-strings`, `max-strings`, `pattern-mask`, and `min-plays` |
| `pnp` | The candidate's PNP document, `pnp.xml`, whose supports the player applies. The delivery system gives the player the catalog cards it selects, and leaves the catalogs out of the documents, as `specs/kernel/accommodations` requires of the kernel |

Members of `expect`:

| Member | Contents |
|---|---|
| `responses` | The responses held, by response identifier, in the JSON binding of [Values](#values): those the candidate's actions recorded, and those of `subject` they left alone |
| `drawn` | The drawing interactions, each by its response, whose recorded file must show every line drawn: at each point of a `draw` action it has another colour than the canvas's image |
| `submitted` | Whether the actions end the attempt at the item, as an end-attempt interaction does |
| `spoken` | Texts the player must read aloud, in this order, each whole, whatever it reads before, between, and after them |
| `unspoken` | Texts it must not read aloud |
| `shown` | What the player must show, as observations |
| `hidden` | What it must not show, as observations no element meets |

Any other reference in the content, such as an image or a stylesheet, resolves against the path of the document that holds it.

An action names an interaction by the identifier of the response it is bound to:

| `type` | Further members | Meaning |
|---|---|---|
| `select` | `interaction`; `choice`: a choice identifier | The candidate selects the choice. A choice already selected is left as it is |
| `deselect` | `interaction`; `choice` | The candidate clears the selection of the choice. A choice not selected is left as it is |
| `read` | `interaction`; `choice` | The candidate moves the marker of the line reader to the line of the choice, by whatever means the player gives |
| `type` | `interaction`; `text`, in which a line feed starts a new line; `string`, in an extended text interaction bound to a container, which of its strings the text is, from 1 | The candidate types the text into a text entry or an extended text interaction, or into the field a portable custom interaction shows |
| `order` | `interaction`; `choices`: choice identifiers | The candidate arranges these choices of an order or a graphic order interaction in this order |
| `associate` | `interaction`; `pair`: two choice identifiers | The candidate associates the two choices: of an associate or a graphic associate interaction, either way round; or, in this order, a choice of the first set of a match interaction with one of its second, a choice of a gap match interaction with a gap, or a gap image of a graphic gap match interaction with a hotspot |
| `point` | `interaction`; `point`: x from the left and y from the top, in the coordinates of the image (INT-061) | The candidate marks the point of the image of a select point interaction, presses the image of a hotspot interaction there, or places the object of a position object interaction with its centre at the point of the stage |
| `slide` | `interaction`; `value` | The candidate moves a slider to the value |
| `play` | `interaction` | The candidate plays the media of a media interaction to its end |
| `upload` | `interaction`; `file`: `name`, `mime`, and `data`, the file's bytes in base64, as the JSON binding writes a file | The candidate chooses the file for an upload interaction |
| `draw` | `interaction`; `points`: two or more, in the coordinates of the canvas's image | The candidate draws a line through the points on the canvas of a drawing interaction |
| `activate` | `interaction` | The candidate activates an end-attempt interaction |
| `reveal` | `interaction`; `choice` | The candidate reveals a choice that answer masking hides |
| `listen` | | The candidate has the item read aloud to its end, by the means the player gives |
| `pause` | | The candidate, whose PNP document grants breaks, pauses the assessment by the control of the player |
| `return` | | The candidate returns to the assessment they paused, by the control of the player. The delivery system gives the player the item again, with the responses its session holds |
| `open` | `support`, as a card's `support` names it; `text`, the text of the element that refers to the catalog | The candidate opens, at that element, the content of the support's card that the player shows on request, as the definition of a glossary term |
| `magnify` | `size` | The candidate chooses, by the control of the player, to see the content this many times its size |
| `recolor` | | The candidate chooses, by the control of the player, another colour for the text and another for its background, whichever the player offers |

An action the player does not allow, such as selecting a choice beyond `max-choices` or opening the card of a support that is not on, is still performed: the candidate tries it, and what the fixture expects shows that it had no effect. A response matches as a runtime fixture's value does ([Expectations](#expectations)); a `file` states the members that are checked, as a file the player names itself states its `mime` alone; otherwise a response matches exactly.

An observation finds what the player shows by one of these members:

| Member | Finds |
|---|---|
| `text` | An element by the text it shows, with each run of whitespace read as one space and the text trimmed |
| `role` | An element by its role of WAI-ARIA 1.2, as HTML Accessibility API Mappings maps elements to roles, with its accessible name, `name`, and a text it shows, `text`, when given |
| `control` | What the candidate operates in the interaction that `within` names, with its accessible name, `name`, when given: `choice`, the choice that `within` names; or `play` or `rewind`, the control that `data-qti-media-player-controls` names so (INT-064). QTI prescribes neither its role nor its words, so the driver knows which element it is |
| `media` | An `audio` or a `video` |
| `id` | The element showing the content element that carries this `id` |

It holds when one element found, visible to the candidate, as an option of a list counts once the list is, has every property it states:

| Member | The element |
|---|---|
| `within` | Is shown by the interaction bound to the response `interaction`, and by its choice `choice` when given |
| `level` | Is a heading of this level |
| `characters` | Is a text field sized to show this many characters: its content box is from three quarters to one and a half times as wide as that many zeros of its font, since a browser sizes a field by the average width of its font's characters |
| `lines` | Is a text field sized to show this many lines: its content box is from three quarters to one and a half times as high |
| `value` | Holds this value: the text of a field, the text of the option a list has selected, or the number a slider stands at |
| `language` | Has text in this language, a BCP 47 language tag, or the empty string where content declares it unknown; the page around the player declares none |
| `direction` | Is laid out in this direction, `ltr` or `rtl` |
| `style` | Has these computed values of CSS properties, by property name, serialised as CSS Object Model serialises computed values |
| `attributes` | Carries these HTML attributes, by name, each with its value, or `null` for one it does not carry: the WAI-ARIA attributes, which assistive technology reads, and those a browser acts on. A URL is relative to the fixture. A boolean attribute of HTML that is present counts as the empty string, whatever its value. A WAI-ARIA relation relates the element to the elements of these ids, whether it names them in its own tree or was given them from the tree around its own, as the property that reflects the relation reads them; a relation the browser does not reflect, and `headers`, names elements of its tree |
| `above` | Is laid out above the element showing this text, overlapping it horizontally |
| `beside` | Is laid out beside the element showing this text, overlapping it vertically |
| `after` | Follows the element showing this text in the reading order |
| `container` | Stands in an element that also holds the element showing the text `with` and is `width` CSS pixels wide |
| `at` | Is drawn with its top left corner at this point of the image of its interaction, in the coordinates of the image (INT-061) |
| `block` | Is laid out as a block, on lines of its own |
| `modal` | Is shown in a modal dialog, which leaves the rest of the page inert while it is open |
| `monospace` | Shows its text in a font whose characters keep one width |
| `playing` | Is media playing |
| `source` | Is an image showing, or media playing, the file at this path, relative to the fixture |
| `controls`, `captions` | Is media offering the controls of playback, and caption tracks in each of these languages |
| `showing` | Is media showing the caption track in this language, whose file has loaded |
| `description` | Has this accessible description, as Accessible Name and Description Computation 1.2 computes it |
| `magnified` | Is shown this many times as large as the player shows it without the PNP document: its text by the size of its font, times the zoom of the element and of every element around it, or, for an element that shows no text, by the width of its box |
| `recolored` | Shows its text in another colour, and on another background, than the player shows them without the PNP document |
| `background` | Is shown on this colour: its own background colour, or else that of the nearest element around it that has one |
| `lightOnDark` | Shows text of a higher relative luminance, as WCAG 2.2 defines it, than the colour it is shown on |
| `lineHeight` | Has lines this many times as far apart, for the size of its font, as the player shows them without the PNP document |
| `fontSizeOf` | Has the font size of the element showing this text |
| `highlight` | Is on the line the player highlights in this colour, as a line reader marks the line being read |

A colour is written as CSS Object Model serialises a computed colour, as `rgb(255, 255, 0)`.

### Provatia's driver

`packages/player-components/test/rendering/` runs the fixtures against Provatia's player in Chromium. `tools/player-testing/src/actions.ts` performs an action on the item, and `driver.test.ts` one on a control beside it, such as that for a break. A fixture without actions runs once; one with actions runs once in each modality:

| Modality | Runs | How the candidate acts |
|---|---|---|
| Pointer | Every fixture with actions | With the pointer of a mouse |
| Touch | Every fixture with actions | By touch, which the Chrome DevTools Protocol emulates |
| Keyboard | Every fixture with actions but one that presses a point of a hotspot, which no key does | With the keyboard alone, moving the focus with Tab and, in a group of radio buttons, the arrow keys |
| Tapping | A fixture with an action on an interaction whose component drags: an order, a gap match, a graphic gap match, a position object, or a drawing interaction | By touch that never drags, through the equivalent the component offers without dragging |

The driver does the kernel's part as well: it selects the catalog cards of the PNP document and the rubric blocks for candidates. A rendering fixture that expects another card or block to be withheld, such as `catalog/dormant`, therefore shows nothing of Provatia's kernel. The tests in `crates/provatia-qti/tests/qti/catalog_cards.rs` and the runtime fixture `rubric-blocks/by-view` hold it to that.

## Package fixtures

A package fixture states, as data only, what a reader of QTI 3 content packages yields from a package: each QTI document it holds, with the references the document makes resolved to files of the package. Like the other kinds, it depends on no Provatia code.

Each fixture is a directory under `fixtures/package/` holding a `fixture.json` and, in `package/`, the files of the package as its archive holds them, with `imsmanifest.xml` at the root. `schemas/package-fixture.schema.json` is the JSON Schema of `fixture.json`, and `conformance/validate-documents.sh conformance/fixtures/package` validates the manifest and the QTI documents of every fixture.

| Member | Contents |
|---|---|
| `title`, `features`, `sources`, `interpretations`, `scenarios` | As for a [runtime fixture](#members) |
| `expect` | `schema`: the schema the metadata of the manifest names; where the manifest declares them for the package, `lom` and `curriculumStandards`, as for a document; `documents`: every test, section, item, and stimulus of the package, in the order the manifest declares their resources; and, where the package holds them, `externalMetadata`, `ltiLinks`, and `variants` |

What a document states:

| Member | Contents |
|---|---|
| `resource` | The identifier of the manifest resource that declares it |
| `kind` | `test`, `section`, `item`, or `stimulus` |
| `path` | Its path in the package: relative to the root, with `/` between segments |
| `identifier` | The identifier its root element declares |
| `references` | Each reference it makes to another file of the package, as written, after the `xml:base` of the elements that hold it, with the path that reference resolves to: item, section, and stimulus references, the LTI resource links item references name, the files its content loads, and the files of an adaptive section. Absent where it makes none |
| `modules` | For an item, each module its portable custom interactions name, with its `primary` and `fallback` location: the `file` of the package that holds it, with `waitSeconds`, the seconds a delivery engine waits for it, 0 for no limit, or `null` where none names a file of the package. Absent where it names none |
| `qtiMetadata` | The QTI metadata the manifest declares for its resource, each member named as its element in the QTI metadata schema, `imsqti_metadatav3p0_v1p0.xsd`: a boolean for an `xs:boolean`, and an array for an element that may repeat. Absent where the resource declares none |
| `lom`, `curriculumStandards` | The text of the LOM and of the curriculum standards metadata the manifest declares for its resource, each run of white space as one space and none at its ends. Absent where the resource declares none |

What the other members of `expect` state, each in the order the manifest declares it:

| Member | Contents |
|---|---|
| `externalMetadata` | Each resource of type `resourcemetadata/xml` or `resourceextmetadata/xml`: its `resource`, its `path`, the resources that depend on it, which it `describes`, and the `qtiMetadata` its LOM holds, absent where it holds none |
| `ltiLinks` | Each resource of type `imsbasiclti_xmlv1p3`, an LTI resource link: its `resource` and its `path` |
| `variants` | Each `cpx:variant` of a resource: the `resource` that declares it, its `identifier`, and the resource that is the alternative, its `variant` |

A reader passes the fixture when it reads the package without rejecting it and yields these documents and no other, each with exactly the references, modules, and metadata stated, and the schema, external metadata, LTI resource links, and variants stated. The test `the_reader_yields_what_each_package_fixture_expects` of `provatia-qti-package` runs Provatia's reader against every package fixture.

## Adapter protocol

The runner runs a fixture against an implementation through an adapter: a program, written for that implementation, that the runner starts once per run and talks to over its standard input and output. Each message is one JSON object on one line, and the adapter answers each request with exactly one line within 30 seconds. One that ends, or gives no such answer, ends the run, and the error names the fixture and the step.

```mermaid
sequenceDiagram
  participant runner as provatia-conformance run
  participant adapter as Adapter
  participant implementation as Implementation
  loop each runtime fixture
    runner->>adapter: open, with the subject and session
    adapter->>implementation: create a session
    adapter-->>runner: report, rejected, or pending
    loop each step
      runner->>adapter: input, at its timestamp
      adapter->>implementation: apply the input
      adapter-->>runner: report, marked rejected if the implementation rejected it, or pending
    end
  end
```

Requests from the runner:

| Request | Meaning |
|---|---|
| `{"open": {"fixture": "<id>", "subject": {...}, "session": {...}}}` | Create a session for a fixture. `subject` holds the absolute path of each document. `session` is the fixture's `session` without `expect`. Any session already open is discarded |
| `{"input": {...}, "at": "<timestamp>"}` | Apply an input to the open session, with every `$captured` already replaced and the `document` of a `reevaluate` input made absolute |

Answers from the adapter:

| Answer | Meaning |
|---|---|
| `{"report": {"item": {...}}}` or `{"report": {"test": {...}}}` | The state after the request, with the members listed under [Expectations](#expectations). An answer to an input that the implementation rejected adds `"rejected": true` |
| `{"rejected": true}` | Only to `open`: the implementation rejected the creation of the session, and no session exists. The runner reports a fixture whose session expects `"rejected": true` as passed, and any other as failed |
| `{"pending": "<reason>"}` | The implementation does not support the session, to `open`, or the input, to an input. The runner reports the fixture as pending, naming the step for an input, and sends none of its further steps; a step that failed before has already ended the fixture as failed |
| `{"error": "<message>"}` | The request could not be carried out. The runner reports the fixture as failed with the message and moves to the next fixture |

A member that an expectation states and the report lacks fails the step, so an adapter reports every member it can.

## Conformance report

`run` writes a line for each runtime fixture, as passed, as pending with the reason the adapter gave, or as failed with the step and the first mismatch, and then the totals. A step is named by its index in `steps`, from 0, and its time, `step 0, at 2026-01-05T09:00:05Z`, by which a reader finds it in the fixture. A reason or message of the adapter that holds a control character, which could start another line, fails its fixture as a breach of the protocol. The results by the QTI 3 Conformance Certification Guide follow, from the table of its identifiers in `tools/provatia-conformance/src/certification.rs`, each line with the fixtures passed, pending, and failed:

| Line | Counts the fixtures |
|---|---|
| `Basic level` | That count at the Basic level |
| `Advanced level beyond Basic` | That count at the Advanced level. Section 2.1 of the guide says Advanced certification "includes all of the features and functionality of the Basic level", and the fixtures of the Basic level are not counted again |
| `<identifier>, <requirement>`, for each identifier of Appendix A | That carry the identifier. The lines are grouped by what the guide requires of the feature, `Basic`, `Advanced`, `Elevated Accessibility`, and `elective`, and follow the order of Appendix A within each group. Where no fixture of the report carries it, the line names the kinds of those that do in place of the counts, such as `P-1, Basic: see the package fixtures`, which the tests of a package reader run, or says `no fixture` |

A fixture counts at the lowest level that requires every feature it carries, and at no level when it carries none or one that neither level requires, as INT-058 reads sections 3.1 to 3.3 of the guide; INT-024 decides which identifier section 3.1 requires where it and Appendix A differ.

`report` writes the same report of a player's verdicts on the rendering fixtures, with no pending fixture. The rendering fixtures' run writes the verdicts with the reporter `packages/player-components/test/rendering/conformance-verdicts.ts`, beside Vitest's default reporter, which shows each failure in full: a line for each rendering fixture, as passed, or as failed with the first line of the first failure of its tests in any modality.

CI writes both reports of Provatia's own, and fails unless every fixture passed. That is not the whole of the Advanced level, which Provatia does not claim: the level requires `I-19`, the shared interaction vocabulary, in full, and the player leaves out what [Shared vocabulary](../docs/player.md#shared-vocabulary) names, each with its reason. No fixture asks for it. Nor does one show the labels of choices, such as those of `qti-labels-upper-alpha`: a browser draws them from a CSS counter, and tells no page their text.

`S-0`, which the Basic level requires, counts at the Advanced one, since a section document reaches a session through a reference, `S-9`. `P-7`, which the Advanced level requires, counts at none, since the fields of its metadata are elective, `M-1` to `M-10`.

No fixture asks for what the information model leaves open: the direction of a slider whose `reverse` is true, "a hint to rendering systems" (5.134.6); the refusal of a file that an upload interaction does not name among "The expected set of mime-types" (5.165.1); and that a section draws its items at random, of which `select`, "The number of child elements to be selected" (5.129.1), says nothing. Nor for what the best practices guide leaves open: that a test whose draw a vendor's algorithm makes is refused, where "A delivery engine [...] should ignore the qti-selection entirely" (4.5.1, INT-132); and the words of the "clue to the student" that time counts (4.3).

## Feature constructs

`feature-constructs.tsv` gives, in the order of the certification guide's Appendix A, each `feature` that a document can use, and its `constructs`, with a comma between them. A document uses a feature by holding any one of them (INT-024). They are written much as CSS writes a selector:

| Written | Stands for |
|---|---|
| `a`, `a > b`, `a b`, `a > b ~ c` | An element `a`, a `b` that an `a` holds, a `b` at any depth in an `a`, and a `c` that an `a` holds after a `b`. The document's root stands in `:root`, a card stands for the support that it serves too, and after `~` a reference to a section stands for the section |
| `[b]`, `a[b]`, `a[b=value]`, `a[b]:empty` | An attribute `b` that is not empty: of any element, of an `a`, of that value, and of an `a` that holds no element. `[aria-*]` is each attribute of ARIA that the file does not name |
| `.b`, `.qti-*` | A class `b`, and one that begins with `qti-` |
| `a=text` | An `a` that holds that text alone |
| `interaction`, `html`, `mathml`, `ssml`, `xinclude` | An interaction, and an element of that vocabulary. A `.qti-*` or an attribute after `interaction` stands on it or in it, and one without it in none |

## Coverage exclusions

`coverage-exclusions.tsv` lists the elements and attributes of the QTI XSD that no document of a fixture holds, and the features the certification guide leaves elective that no fixture lists, in the order of their names:

| Column | Holds |
|---|---|
| `entries` | One or more, with a space between them: an element by the name the XSD writes, such as `qti-rule` or `m3:math`, or an attribute of one, such as `qti-gap-img/@top`. A `*` stands for every element, or for every attribute whose name begins with what is before it: `*/@label`, `track/@aria-*`. Or a feature by its identifier: `A-25` |
| `reason` | Why no fixture shows them: they have no behaviour of their own, a vendor gives it, the player leaves them out, or no observation can state it |

`check` fails for an entry that nothing without a fixture matches, so a new fixture takes the line of what it shows away.

## Corpus exclusions

The tests of `provatia-qti` read every QTI 3 document of the pinned `qti-examples`, write it back, and validate the result against the XSD. `corpus-exclusions.tsv` lists the documents the library rejects, with one row for each violation:

| Column | Holds |
|---|---|
| `document` | The path below `sources/qti-examples/`, by which the rows are sorted |
| `diagnostic` | The first diagnostic that reports the violation, with its line and column |
| `reason` | The rule the document breaks: of the XSD, of the Schematron rules in it, or of `specs/qti/content-model` |

A listed document that the library reads, or rejects with other violations, fails the tests.
