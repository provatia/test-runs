# Proposal

## Why

No self-hostable service stores QTI 3 content without loss, executes all of it, and exposes delivery, scoring, and results as an API that other products build on: the open-source options are monoliths that own the whole experience, and the services with such an API are closed. An institution that holds an examination whose outcome matters needs more than an API, from questions its teachers write without knowing QTI to results it can defend, and the candidates who prepare for Indonesia's testing programmes, from SKD CPNS and UTBK SNBT to TOEFL iBT, need simulations that follow each programme's structure, time, scoring, and screens. Provatia is that API, the libraries beneath it, the first-party clients that make it usable on its own, and a measured statement of which testing programmes it delivers, as practice tests and as real examinations.

## What Changes

- Add QTI libraries usable without Provatia: the QTI 3.0.1 content model, a runtime that executes every item and test construct, content packages read and written, and a public conformance suite.
- Add the kernel: one service holding a versioned content repository, deliveries, attempts, the candidate session, results, scoring, tenancy with a record of what each tenant used, and an ordered event log, behind a public HTTP API.
- Add the clients of the kernel's API: in TypeScript for the candidate endpoints, and in Rust for the management endpoints.
- Add the player: a headless attempt controller, design tokens, a component for every QTI construct, and a complete player assembled from them.
- Add the LTI tool: a service for LTI 1.3 Core, Deep Linking 2.0, and Assignment and Grade Services 2.0.
- Add the assessment platform: a service with an HTTP API and its TypeScript client, an event log of its own, a staff interface, and a candidate interface, which holds:

  | Area | What it holds |
  |---|---|
  | Organisations and staff | Organisations; staff added one by one or from a file, with six roles and two-step verification; assignments to examinations and rooms; platform credentials; and an audit trail |
  | Questions | Questions written without a word of QTI on the screen, in six kinds and six more behind one step; passages that several questions share; pictures, sounds, videos with captions, formulas, and help with words; a preview before the save; imported questions changed where nothing of them would be lost; many questions pasted at once |
  | Item bank | Content packages imported and exported; questions found by words, kind, topic, and use; question sets that several tests share |
  | Tests | Tests made from the template of a testing programme, whose structure, times, and scoring stay while an organisation puts its own questions in their places; questions of an imported test exchanged; tests assembled from sections, each with its time, rules for answering, instructions, and score; scores by topic, and pass marks |
  | Candidates and examinations | Candidate records, added one by one or from a file, with groups, access needs, and, by choice, photos, of which a candidate can be given a copy or have the whole erased; examinations with their window, rooms, subjects, and rules of the question screen, and, by choice, a retention once they are closed |
  | Starting | Entry by access code; admission by an invigilator or automatic; a device check, a start code that a coordinator releases, and the candidate's own Start |
  | Conduct | Invigilation, breaks that a candidate granted them takes alone within a limit, incidents, moves to a make-up examination, the report of an examination, and Safe Exam Browser |
  | Marking and results | Blind marking by item, recorded spoken answers, results released by staff or as each attempt ends, the outcomes candidates read, scores corrected, computed again from a mended question, or given to everybody for a faulty one, a candidate withdrawn after the close, rank and its cut, a result its candidate cancels, scores computed over a cohort, a public score board, signed score reports, and results as documents of QTI Results Reporting |

- Add a script that installs the three services on one machine, behind a proxy and with their databases, creates organisations, writes and restores backups, and upgrades.
- Support what QTI 3.0.1 content depends on: portable custom interactions, adaptive sections driven by CAT 1.0 engines, and the QTI 3 profile of AccessForAll PNP 3.0.
- Add `programmes/`, which states what testing programmes ask of what delivers them and shows, by runs, that Provatia meets it: SKD CPNS, PPPK, SKB CPNS, Seleksi Kedinasan, UTBK SNBT, TKA, TKA SD/MI and SMP/MTs, SIMAK UI, TBS LPDP, UKBI Adaptif, TOEFL ITP, TOEFL iBT, TOEIC, PTE Academic, IELTS Academic, IELTS General Training, IELTS for UKVI, JFT-Basic, JLPT, and EPS-TOPIK. For each, a format sheet and a journey sheet drawn from what its owner publishes, a reference simulation that holds nothing of the owner, and a verdict on each demand; one list of demands, those of delivering a real examination included; templates by which an organisation gives the programme with its own questions, named by what they are for; and a coverage matrix generated from the sheets and the verdicts. Rekrutmen Bersama BUMN, UM-PTKIN, UM UGM, and UKOM and UKMPPD wait for sources their owners publish in a form that can be read.

Not in this change:

- What a client can build on either public API: webhooks and notifications; rostering, analytics, and credentials (OneRoster, Caliper, Open Badges, CLR, CASE, LTI Names and Role Provisioning Services); a proctoring service and an adapter for the 1EdTech Proctoring Services specification; psychometric analysis, marker calibration, and agreement statistics; scoring engines; candidate tools such as calculators.
- Of the standards:
  - The execution of what QTI leaves to a vendor, `qti-custom-interaction`, `qti-custom-operator`, and a `qti-selection` or a `qti-ordering` that a vendor extends: content that uses them is stored and exported without loss, and is not delivered.
  - The conversion of content of QTI 1 or 2 to QTI 3: such content is refused, and is converted before it is imported. No simulated programme asks for it.
  - An engine for adaptive tests: it needs calibrated items and a psychometrician, and the CAT standard joins the engines that have both.
  - 1EdTech certification, which is an agreement renewed each year, and anything that needs consortium membership.
- Of organisations and staff:
  - Sign-in through an institution's identity provider, and passkeys.
  - Tenant and organisation sign-up, billing, plans, quotas, and limits on the rate of an organisation's requests. The kernel states what each tenant used, from which a control plane bills, and the proxy of an installation bounds what one address asks for.
- Of writing questions:

  | Left out | Why |
  |---|---|
  | Approval of a question by a second person | It would stop an organisation of one. The audit trail names who wrote each version, and whoever publishes an examination can preview its test |
  | Difficulty | Nothing in delivery reads a guessed one, and a measured one belongs to scoring over a cohort |
  | Several topics on a question, or a tree of them | Scores by topic would count a question twice. No demand of a simulated programme asks for it |
  | Search of the text of questions | The title is the question's first words, and the item bank finds titles |
  | Writing the interactions the guide calls elective: associate, graphic associate, order, graphic order, position object, select point, slider, drawing, upload, end attempt, and custom ones | Two items of the reference simulations hold one, paragraphs that PTE Academic has put in order; they are imported, previewed, and delivered. A sound played a stated number of times and the recording of a spoken answer are elective too, and are written, since programmes use them |
  | Writing some attributes of an interaction, such as a pattern for a typed answer or a least number of pairs, which design decision "The editor and the assembly write what the Advanced level requires" lists | No demand of a simulated programme needs one. An item that states one is imported, previewed, and delivered |
  | Feedback chosen by an answer, feedback of a test, and sections within sections | The guide requires none of them. No simulation holds the first two, and three of them, IELTS Academic, IELTS General Training, and TKA SD/MI and SMP/MTs, nest sections and are imported |
  | Templated and adaptive questions, and parameters for scoring over a cohort | They are written by those who know QTI, and imported |
  | Files of a word processor or a spreadsheet | Pasting takes the text of both |
  | Working on one question at the same time | Two saves make two versions, and the second author is told |
  | An unfinished question on another computer | It is kept in the browser it was begun in, as a new test is |

- Of tests:
  - Tests assembled by topic, and the review states of an item bank.
  - A template that an organisation makes or changes, whose scoring nothing would have checked, and the questions of a reference simulation in the item bank of a tenant, from which a sample could reach a candidate.
  - Grade boundaries that staff set. A level that a template or a package computes from its score is delivered.
- Of examinations:
  - What design decision "What Provatia leaves out, and why" leaves out of delivering one, from delivery without a connection to registration and payment.
  - An examination of several papers with one result.
  - Entering one from a learning platform through LTI.
- Of breaks:
  - A break for a candidate whose PNP document does not name `breaks`; an invigilator suspends their attempt.
  - A limit of its own for one candidate, which an invigilator meets by suspending the attempt for longer.
  - Breaks that a test places between its parts for everyone.
  - A PNP document in a launch from a learning platform, and so a break in the LTI tool.
- Of results:
  - An export of usage data, as design decision "Usage data is not exported" states.
  - Importing results, which would have no attempt, no pinned version, and nobody here to rescore them.
- Of the interfaces:
  - Languages other than English and Indonesian. The content of a test is in any language.
  - The look of a testing programme: its colours, its type, its marks, and the arrangement of its screens; and the visual branding of Provatia itself.
- One directory for each product: the assessment platform's crates and packages are named and bounded so that they can move.

## Capabilities

### New Capabilities

| Capability | Covers |
|---|---|
| `qti/content-model` | The QTI 3.0.1 and PNP document model: reading, validation, and lossless writing |
| `qti/content-inspection` | What is derived from a document without executing it: views by role, catalog cards, description with the parts and sections of a test, feature inventory, and vendor-defined extensions |
| `qti/item-processing` | An item session: templates, response validation, response processing, adaptive attempts, outcomes, and feedback |
| `qti/test-processing` | A test session: structure, selection and ordering, navigation, branching, adaptive sections, time, outcome processing with test outcomes scored outside it, and test feedback |
| `qti/content-packages` | Content packages and their manifests, read and written |
| `qti/conformance-suite` | The public fixtures against which an implementation of QTI 3.0.1 is verified |
| `services/operations` | What the three services do alike: configuration, migrations, health, stopping, telemetry, and what a browser may do with an answer |
| `services/secrets` | The secrets that a service reads back, encrypted under a key that can be replaced |
| `services/api-conventions` | The rules of every endpoint of both HTTP APIs: paths, names, representation, errors, pagination, changes, and idempotency |
| `kernel/content-repository` | Content and assets of a tenant as immutable versions, with description, topics, what refers to them, import, and export |
| `kernel/deliveries` | A pinned test version made available to candidates, the rules of its attempts, the limit of its breaks, its lifetime, and its end |
| `kernel/attempts` | The attempt: starting, candidate session tokens, observing, suspending, granting time, completing, and erasing |
| `kernel/breaks` | The break of a candidate: who may take one, how long, what it stops and does not, and what ends it |
| `kernel/candidate-session` | What a candidate is shown and may do during an attempt |
| `kernel/review` | The review policy of a delivery and of an attempt, explanations, and what a candidate sees of a completed attempt |
| `kernel/accommodations` | A candidate's PNP document applied to an attempt |
| `kernel/adaptive-delivery` | Adaptive sections delivered as a client of CAT 1.0 engines |
| `kernel/results` | The record of an attempt's outcomes: revisions, retrieval, external scoring, and rescoring |
| `kernel/events` | The ordered event log through which clients follow the kernel |
| `kernel/access` | Tenants, the operator, API credentials and scopes, and candidate session tokens |
| `kernel/api-conventions` | The kernel's kinds of endpoint, the length of a text, and the client libraries built on its API |
| `kernel/safe-exam-browser` | A delivery's keys of Safe Exam Browser, the check of each request of its open attempts, and the suspension of an attempt a request from another browser reaches |
| `kernel/performance` | Budgets for candidate operations, and what keeps their cost from growing |
| `kernel/operations` | Running the kernel beside what every service does: dependencies, storage, tenant distribution, upgrades, readiness, and administration |
| `player/attempt-controller` | The headless attempt controller: state, operations, breaks, holding and delivering responses, highlights and notes, and following the kernel |
| `player/design-system` | Design tokens, themes, fonts, the gallery, screen and input rules, and interface strings |
| `player/rendering` | QTI content and every standard interaction rendered, the recording interaction included |
| `player/shell` | Navigation, time, breaks, save state, notices, highlights and notes, comments, and review in the complete player |
| `player/composition` | How a host uses the player whole or in parts |
| `player/portable-custom-interactions` | Portable custom interactions run and isolated |
| `player/accessibility` | Accessibility of the player, and the supports a PNP document names |
| `player/performance` | Budgets for the player's code, first render, and responsiveness |
| `lti/registrations` | Learning platforms and their links, bound to tenants of the kernel by the operator |
| `lti/messages` | How the tool trusts a message of a learning platform, and signs its own |
| `lti/launches` | What a launch leads to: a learner's attempt and its limit, the launches that start none, and the tool's pages |
| `lti/deep-linking` | The picker by which an instructor places a delivery in a course |
| `lti/score-publication` | Results of the kernel published to the grade book of a learning platform |
| `lti/personal-data` | What the tool keeps of a person, and its erasure |
| `lti/operations` | Running the tool beside what every service does: readiness, logs, telemetry, and the loss of its key |
| `platform/organisations` | Organisations, each bound to one tenant of the kernel: creation, isolation, and removal |
| `platform/staff` | Staff members: invitation, import, reset, deactivation, and the removal of a name |
| `platform/sign-in` | Passwords, two-step verification, failed sign-ins, staff sessions, and confirming who one is |
| `platform/access` | The scopes, the six roles, and platform credentials |
| `platform/assignments` | What binds an invigilator or a coordinator to an examination or to one room of it |
| `platform/audit` | The record of every action of a staff member or a platform credential |
| `platform/item-bank` | Content of an organisation: import, export, listing by kind and topic, versions, where content is used, question sets, the structure of a test, and preview |
| `platform/questions` | Writing, reading, and changing questions and passages, their files, and what is refused |
| `platform/test-assembly` | A test assembled from items of the item bank, in parts, sections, and question sets, with its times, rules, instructions, scores, and pass mark |
| `platform/test-templates` | A test in the form of a testing programme, made from its template and the questions of an organisation |
| `platform/candidates` | Candidate records, groups, accommodations, photos, and erasure |
| `platform/examinations` | An examination: its test, window, states, publication, close, deletion, and retention |
| `platform/attempt-settings` | What an examination states of how its attempts go: their end, schedule, final answers, supports, breaks, and context values |
| `platform/entries` | Entries: their numbers, access codes, rooms, and additional time, their withdrawal, and their move |
| `platform/admission` | Entry by access code, waiting, admission and readmission, the start and its start code, and the one usable candidate session token |
| `platform/invigilation` | Observing and intervening in the attempts of an examination and their breaks, incidents, and the report of an examination |
| `platform/marking` | Marking by item, blind, with one or two markers, tolerance, and adjudication |
| `platform/results` | Results as staff read them, a score from outside the test, and the export |
| `platform/results-release` | When results reach the candidates, what a candidate reads, and cancelling a result |
| `platform/rescoring` | An examination scored again with another version of a question |
| `platform/ranks` | The ranks of an examination's entries, and their cut |
| `platform/results-documents` | Results as documents of QTI Results Reporting |
| `platform/cohort-scoring` | Scores computed over an examination's attempts, or for an ability at each completion: standardised scores and scores from an item response model |
| `platform/score-board` | The public score board of an examination's released results by entry number |
| `platform/score-reports` | The signed, numbered report of a released result, its published and revoked keys, its public lookup, its download, and its list for staff |
| `platform/safe-exam-browser` | An examination taken in Safe Exam Browser: its configuration and keys, the check of its entries' requests, and the quit link |
| `platform/events` | The ordered event log through which clients follow the assessment platform |
| `platform/api-conventions` | The assessment platform's kinds of endpoint, its answers when the kernel fails, requests from other origins, and its client |
| `platform/operations` | Running the assessment platform beside what every service does: dependencies, commands, instances, and following the kernel |
| `platform/performance` | Budgets for entry, admission, and the start when the candidates of an examination arrive together, and for cohort scores and ranks |
| `platform/staff-interface/navigation` | Signing in, the areas of a staff member's roles, and what a page may load |
| `platform/staff-interface/actions` | What is asked first, kept, refused, said, and taken back |
| `platform/staff-interface/loading` | What a screen loads and when, and what it says meanwhile |
| `platform/staff-interface/accessibility` | Keyboard, screen reader, narrow screens, languages, times, and numbers |
| `platform/staff-interface/examinations` | Creating an examination, its settings, entries, record, and report |
| `platform/staff-interface/invigilation` | Admitting candidates and watching over their attempts |
| `platform/staff-interface/results` | Marking, and reading, correcting, and withdrawing results |
| `platform/staff-interface/questions` | Writing, pasting, correcting, finding, and previewing questions |
| `platform/staff-interface/tests` | Making a test from a template or from scratch, and question sets |
| `platform/staff-interface/candidates` | Candidate records and groups |
| `platform/staff-interface/settings` | Staff members, the audit trail, retentions, and one's own account |
| `platform/candidate-interface` | The candidate interface: entry, waiting, the start, the examination, and the released result |
| `programmes/coverage` | The format sheets, journey sheets, demands, reference simulations, verdicts, what staff write themselves and what a template brings, and coverage matrix by which Provatia states which testing programmes it delivers |

### Modified Capabilities

None.

## Impact

- **APIs**: Two public HTTP APIs under `/v1`, the kernel's (management, candidate, and operator endpoints) and the assessment platform's (staff, candidate, and public endpoints), and the LTI endpoints of the tool, compatible as `docs/releasing.md` states.
- **Dependencies**: PostgreSQL and an object store at run time; a CAT engine only for content that names one. The assessment platform and the LTI tool each need PostgreSQL and a kernel. The staff interface loads ProseMirror when a text is edited, and MathLive and Temml when a formula is, all under the MIT licence; the fonts of MathLive are under the SIL Open Font License 1.1.
- **Standards implemented**, from public documents alone: QTI 3.0.1; IMS Content Packaging as profiled by QTI 3; the portable custom interaction API of the QTI 3 Best Practices and Implementation Guide; CAT 1.0; the QTI 3 profile of AccessForAll PNP 3.0; QTI Results Reporting 3.0; LTI 1.3 Core, Deep Linking 2.0, and Assignment and Grade Services 2.0; TOTP (RFC 6238) on HOTP (RFC 4226); the Config Key and Browser Exam Key of Safe Exam Browser. The password, rate-limit, and session rules follow NIST SP 800-63B-4 and the OWASP cheat sheets `design.md` cites.
- **Operations**: Three deployable executables: `provatia-kernel`, and the optional `provatia-lti-tool` and `provatia-platform`.
- **Licences**: what others build into their own product, the QTI libraries, the player with its components and tokens, and the clients of both APIs, is under Apache-2.0; everything else is under AGPL-3.0-only.
- **Repository**: `programmes/` beside `conformance/`, its check in `pnpm check`, and its runs in the suite `simulations` of `tools/end-to-end`, which CI runs.
- **Sources**: the public pages and documents of the owners of each testing programme, whom `programmes/README.md` names, and of the developers of Safe Exam Browser.
