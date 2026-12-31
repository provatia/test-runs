# Proposal

## Why

No self-hostable service stores QTI 3 content without loss, runs all of it, and gives delivery, scoring, and results as an API that other products build on: the open-source options are monoliths that own the whole experience, and the services with such an API are closed. An institution whose examination matters needs more than an API, from questions its teachers write without knowing QTI to results it can defend. Candidates who prepare for Indonesia's testing programmes, from SKD CPNS and UTBK SNBT to TOEFL iBT, need simulations that follow each programme's structure, time, scoring, and screens.

## What Changes

| Part | What it is |
|---|---|
| QTI libraries | The content model of QTI 3.0.1, a runtime for every construct of an item and a test, content packages read and written, and a public conformance suite; usable without the other parts |
| Kernel | A service that stores content in versions, delivers it, times and scores attempts, and tells of each change in an ordered event log, for many tenants, behind a public HTTP API with a client in Rust and one in TypeScript |
| Player | An attempt controller without an interface, design tokens, a component for each QTI construct, and a complete player made of them; portable custom interactions and the supports of a PNP document included |
| LTI tool | A service for LTI 1.3 Core, Deep Linking 2.0, and Assignment and Grade Services 2.0 |
| Assessment platform | A service with an HTTP API and its TypeScript client, a staff interface, and a candidate interface, for the areas below |
| Installation | A script that installs the services on one machine, adds organisations, writes and restores backups, and upgrades |
| Testing programmes | What their owners ask of what delivers them, and, shown by runs, whether Provatia meets it ([coverage matrix](../../../../programmes/coverage-matrix.md)) |

| Area of the assessment platform | What it holds |
|---|---|
| Organisations and staff | Roles, two-step verification, assignments to examinations and rooms, platform credentials, and an audit trail |
| Questions and tests | Questions written without a word of QTI on the screen, pasted, or imported; an item bank with topics and question sets; tests assembled from sections, or made from the template of a testing programme |
| Candidates and examinations | Candidate records with groups, access needs, and photos; examinations with their window, rooms, subjects, and rules; access codes on printed slips, or as the link that a [shop](../../../../docs/platform-api/selling.md) gives each buyer |
| Conduct | Admission by an invigilator or automatic, start codes, breaks, incidents, make-up examinations, Safe Exam Browser, and a signed report |
| Marking and results | Blind marking, release, corrections, rescoring, and annulled questions; ranks with their cut, cohort scores, and a score board; and signed score reports |

### Not in this change

| Left out | Because |
|---|---|
| Webhooks and notifications; rostering, analytics, and credentials (OneRoster, Caliper, Open Badges, CLR, CASE, LTI Names and Role Provisioning Services); proctoring, and an adapter for the 1EdTech Proctoring Services Specification; psychometric analysis, marker calibration, and agreement statistics; marking by a model; tools such as calculators | A client builds them on either public API |
| Delivering an examination without a connection, registration, payment, and what else design decision "What Provatia leaves out, and why" names | It gives the reason of each |
| What QTI leaves to a vendor | Such content is stored and exported without loss, and not delivered (design decision "All of QTI 3.0.1 runs, but what it leaves to vendors") |
| A question that another tool shows, which a package names by an LTI link | The tool would give its score, which nobody here could compute again or explain |
| Converting content of QTI 1 or 2 | It is converted before it is imported. No simulated programme asks for it |
| An engine for adaptive tests | It needs calibrated items and a psychometrician. The CAT standard joins the engines that have both |
| 1EdTech certification, and anything that needs membership | It is an agreement renewed each year |
| Sign-in through an institution's identity provider, and passkeys | A password and a one-time password serve every organisation |
| Sign-up, billing, plans, quotas, and limits on an organisation's requests | Whatever signs customers up and bills them runs the kernel's commands, which create a tenant and state what it used. The proxy of an installation bounds what one address asks for |
| Approval of a question by a second person, and the states of a review | It would stop an organisation of one. The audit trail names who wrote each version, and whoever publishes an examination can preview its test |
| The difficulty of a question | Nothing in delivery reads a guessed one, and a measured one belongs to scoring over a cohort |
| Several topics on a question, or a tree of them | Scores by topic would count a question twice. No simulated programme asks for it |
| Search of the text of questions | A title is the question's first words, and the item bank finds titles |
| Writing the interactions associate, graphic associate, order, graphic order, position object, select point, slider, drawing, upload, end attempt, and custom ones; feedback chosen by an answer, and feedback of a test; sections within sections | The certification guide requires none of them. Content that holds them is imported, previewed, and delivered |
| Writing templated and adaptive questions, and parameters of item response theory | Those who know QTI write them, and import them |
| Writing some attributes of an interaction | No simulated programme needs one. Design decision "The editor and the assembly write what the Advanced level requires" lists them |
| Questions read from the files of a word processor or a spreadsheet | Pasting takes the text of both |
| Two authors at work on one question | Two saves make two versions, and the second author is told |
| An unfinished question on another computer | It stays in the browser it was begun in (design decision "A save is a version, and there are no drafts on the server") |
| Tests drawn by topic | An author takes them from the questions that the item bank lists for a topic |
| A template that an organisation makes or changes | Nothing would have checked its scoring |
| The questions of a reference simulation in an item bank | A sample could reach a candidate |
| Grade boundaries that staff set | A level that a template or a package computes from its score is delivered |
| An examination of several papers with one result | Each paper is an examination, and the score of one can enter another (design decision "A score from elsewhere is held with the entry") |
| An examination entered from a learning platform through LTI | No simulated programme asks for it |
| A break for a candidate whose PNP document grants none, a limit of its own for one candidate, and breaks for everyone between the parts of a test | An invigilator suspends the attempt, or every attempt |
| A PNP document in a launch from a learning platform, and so a break in the LTI tool | The assessment platform holds the access needs of a candidate with their record |
| An export of usage data | At 30 candidates a share of right answers of 50 % is known to ±18 points, and a discrimination of 0.3 to ±0.33 (95 % intervals). The results name the questions that these numbers let a teacher doubt, and give a psychometrician's program every response, from which it computes its own |
| Importing results | They would have no attempt and no pinned version, and nobody here could rescore them |
| Interfaces in other languages than English and Indonesian | The content of a test is in any language |
| The look of a testing programme | It is its owner's (design decision "The same behaviour, not the same look") |

## Impact

- **Services**: the kernel, which needs PostgreSQL and an object store, and the optional LTI tool and assessment platform, which each need PostgreSQL and a kernel. Content that names a CAT engine needs that engine.
- **APIs**: two public HTTP APIs under `/v1`, the kernel's and the assessment platform's, and the LTI endpoints of the tool, compatible as [Releasing](../../../../docs/releasing.md#compatibility) states.
- **Standards**, from public documents alone: QTI 3.0.1 with its content packages, its portable custom interactions, and its profile of AccessForAll PNP 3.0; CAT 1.0; LTI 1.3 with Deep Linking 2.0 and Assignment and Grade Services 2.0; TOTP (RFC 6238); and the keys of Safe Exam Browser.
- **Licences**: what others build into their own product, the QTI libraries, the player with its components and tokens, and the clients of both APIs, is under Apache-2.0. Everything else is under AGPL-3.0-only.
