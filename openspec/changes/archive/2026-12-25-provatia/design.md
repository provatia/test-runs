# Design

Why Provatia is built as it is. `proposal.md` says what it is for; `specs/` says what it does, and a decision refers to a requirement rather than restate it. A requirement is cited as `<spec>` "Title", with the spec's path under `specs/`.

## Context

| Fact | Consequence |
|---|---|
| One maintainer reviews every change | Decision "Each unit has an independent check" |
| The source is public, and Provatia is not a 1EdTech member | Nothing depends on a private service; a fact about a standard comes from a public document, listed in `conformance/README.md#public-sources` and `docs/lti-tool.md#sources` |
| Most organisations arrive without QTI content, and their authors are teachers who have never heard of it | Questions are written in the staff interface, without a word of QTI on a screen (decisions "The QTI document is the question" and "A new question asks three things") |
| Most candidates of an examination start at once, and end at once | Candidate operations have budgets, met on a stated environment (decision "The reference environment is container limits") |
| The LTI tool, the candidate interface, and the staff interface show the player or a part of it, and a page of another's may; a host forks what it cannot change through a supported mechanism | Decision "The player is layered packages, changeable at four depths" |
| Libraries are used without the services | The QTI and LTI libraries know nothing of the kernel (decision "One crate or package for what is used or deployed alone") |
| The assessment platform serves an assumption, the examination whose outcome matters to the candidate, and no one institution's stated requirements | Its rules on admission, marking, and release are the plainest that serve an examination held in a supervised room or under a proctoring service |
| Candidates in Indonesia prepare for testing programmes, from SKD CPNS and UTBK SNBT to TOEFL iBT, by taking simulations of them, and the owners of some let others deliver the real examination | Provatia is measured against what each programme asks, from what its owner publishes (decision "The unit is the demand") |
| QTI 3 states most of what a programme asks in its content: a time limit on a part, a section, or an item; a score for each option; branch rules between parts; lookup tables; rounding | What a programme adds lies mostly around the content: what a candidate reads of their result and when, how an attempt starts, and the tools of the question screen |
| `conformance/` states a standard as fixtures that are data, cite their source, and run through an adapter, and `tools/end-to-end` takes a test as a candidate does | A testing programme is measured in the same two ways (decision "Two kinds of run") |

**Goals**

- Each client reaches a service through its public API alone, and a test proves it; a platform credential does what a staff member does, but sign a report and administer staff, credentials, and the organisation's own settings.
- The QTI runtime has no I/O, clock, or global state, and no correct response reaches a browser before the review policy allows it.
- An automated check decides whether QTI 3.0.1 is implemented whole.
- A candidate's name is held in one database, the assessment platform's.
- An installation is a kernel, PostgreSQL, and an object store; the LTI tool and the assessment platform are optional.
- An administrator of a new organisation writes a question and publishes an examination of it without leaving the path the screens offer, and nothing of an imported item is lost or changed unseen.
- Each testing programme of `programmes/` is simulated: every demand its sheets name is `met`, or met with a stated exception, shown by a run, or `outside`, with its reason.
- A real examination that its owner lets another deliver runs on Provatia: in a locked browser, with a check of who sits, forms drawn from a larger bank, and a report that others verify.
- A further testing programme is added as its two sheets and the runs that judge its demands, and changes no code where these are met.
- What a candidate meets stays one product: each screen, control, and word that meets a demand uses the design system, the glossary, and the places a candidate and a staff member already know.

**Non-goals**

- The QTI runtime in the browser, or third-party code in a service.
- A second implementation of what the kernel does. The assessment platform executes and times nothing and scores no response; a score over a cohort, which it computes, it writes through the kernel's external scoring, and it reads and writes QTI by the library the kernel uses.
- Deciding who a candidate is: a person or a proctoring service decides, and the assessment platform records it.
- Questions worth practising on. A reference simulation shows that the form runs, and its items teach nothing.

## Decisions

### Architecture

#### Three layers, separated by process boundaries

```mermaid
flowchart LR
  lp["Learning platform"]
  host["Host page with the player"]
  staff["Staff interface"]
  cand["Candidate interface with the player"]
  third["Other clients"]
  lti["LTI tool"]
  platform["Assessment platform"]
  kernel["Kernel"]
  ltidb[("Tool's PostgreSQL")]
  pdb[("Platform's PostgreSQL")]
  pg[("Kernel's PostgreSQL")]
  store[("Object store")]
  cat["CAT engine"]
  lp -- "LTI 1.3" --> lti
  lti --> ltidb
  staff & cand -- "platform API" --> platform
  platform --> pdb
  lti & platform & host & third -- "kernel API" --> kernel
  cand -- "candidate endpoints" --> kernel
  kernel --> pg & store
  kernel -- "CAT 1.0" --> cat
```

| Layer | Holds | Rule |
|---|---|---|
| Kernel | `provatia-kernel` | Only what cannot be built on its API (decision "The kernel boundary") |
| First-party clients | The player, the LTI tool, the assessment platform | The public API alone, each in a process of its own |
| Third-party clients | Everything else | The same API |

A process that holds only an API credential cannot reach past the API, which a module inside the kernel could. Each client service has its own database, so a learning platform's registrations or a candidate's name never enter the kernel's schema. The candidate's browser speaks to the kernel directly during an attempt, so a stopped assessment platform delays an admission and interrupts no attempt in progress.

*Alternative: the LTI endpoints, staff, and examinations inside the kernel.* One process and one API fewer; names, passwords, and marks would enter the kernel's schema, and an installation that needs only delivery would carry them.

*Alternative: the candidate endpoints under a prefix of the page's origin, which the proxy sends on to the kernel.* On another origin, the browser asks for permission at each new address, a round trip each time. Measured over HTTP/2 in Chromium, Firefox, and WebKit against a stand-in, at 50 and 150 ms a round trip, without name lookups or lost packets, the first question comes four round trips later, 0.22 and 0.61 s, once an attempt; two are the new connection. Next takes one longer, 0.05 and 0.15 s, the first time, and one when it is pressed at once after an answer, whose save it waits for. The prefix would give each service a second address of the kernel and the player one of its assets, which stay apart so that no uploaded file runs beside a staff session. It would send the cookies of the assessment platform to the kernel, and an operator's proxy would have one more route that stops examinations when it is wrong.

#### The kernel boundary

A responsibility is in the kernel if it needs the kernel's transaction, its secrets, or a place in the critical path of an attempt.

| In the kernel | Because |
|---|---|
| Content versions, pinning, atomic import, export, description | Reproducibility needs one transaction; a client should not parse QTI to learn a test's score range |
| QTI execution, the candidate view, time, the activity trail | They decide what a candidate sees and how the attempt is scored |
| Issuing and revoking candidate session tokens, suspending, granting time, terminating, previewing, the end of a delivery | Only the holder of the secret and of the clock can |
| External scoring, rescoring, result revisions, views for scorers | They change or expose the record of outcomes |
| Erasing a candidate, deleting a delivery | Only the holder of the data can delete it |
| The event log | Clients need one transactional source to follow |
| The CAT client | CAT 1.0 makes the delivering system the engine's client, and the attempt's clock stands still while it waits for the engine |
| Tenancy, credentials, the operator API | Isolation and authentication cannot be delegated |

| Outside the kernel | Built by |
|---|---|
| Admission: windows, attempt limits, eligibility | The client, by not starting the attempt: the assessment platform, or the LTI tool for a link |
| Webhooks, notifications | A relay that follows an event log |
| Events of content | The assessment platform's log, which names each version and who wrote it |
| Candidate tools, physical accommodations | The host page through the player's tool interface; a person |
| Statistics, search of texts | Clients of the results API and the event log |
| Documents of Results Reporting | The assessment platform, from the results API |
| Quotas, plans, sign-up, billing | A control plane on the operator API, which states what each tenant used in a month |
| Bounds on what one address asks for | The proxy in front of the services (`docs/installing.md` "In front of the services") |

*Alternative: windows and attempt limits on deliveries.* Each client's rules differ, such as cohorts, retakes, and paid retries, so a kernel policy would be too simple for most or grow into a rules engine.

#### Rust for the services and libraries, TypeScript in the browser

The runtime is an interpreter over expression trees and state machines, where exhaustive matching turns a missing case into a compile error. Each service ships as one static executable. What runs in a browser is TypeScript.

*Alternative: TypeScript throughout.* One language. What it would gain most, a runtime shared with the browser, would bring the answer key to the candidate's device, and each service would ship with a JavaScript engine.

#### QTI is written here

The model, runtime, packaging, the renderer of every QTI element, the portable custom interaction bridge, and the conformance suite are written in this repository, so Provatia's reading of QTI is in one place. Every other need takes a dependency where one serves it.

*Alternative: adopt an open-source QTI 3 player or model.* A second interpretation of QTI at the centre of the product, whose component model would settle how the player can be changed.

#### A dependency is taken by its licence, its advisories, and what could replace it

`docs/dependencies.md` states the criteria under "Taking one", and records each dependency with the need it serves and, where the need leaves a choice, why it and not another. What a release contains is under a licence of the `allow` list of `deny.toml`, and what is only run is replaceable by another implementation of the same interface. An advisory of a flaw counts against every crate and package, those that others bring included; one that calls a crate unmaintained counts against those this repository names itself, since one that another crate brings is that crate's to replace. A release image starts from `scratch`, so it carries no package of an operating system to assess or patch.

Every version is pinned, and advisories and deprecations are looked for on each change of a manifest or a lockfile, and once a day.

*Alternative: a release in the last 12 months.* It would tell of a package that nobody keeps before an advisory does, and refuse one that is complete, as `csv` and `unicode-bidi` are.

#### One crate or package for what is used or deployed alone

| Directory | Holds |
|---|---|
| `crates/provatia-qti`, `-qti-runtime`, `-qti-package`, `-lti` | The libraries: the QTI and PNP model with views, inspection, and the documents of Results Reporting; item and test sessions; content packages; LTI 1.3 messages |
| `crates/provatia-api` | What the two APIs share and that owns no table: problem documents, typed identifiers, limits, cursors, query parameters |
| `crates/provatia-service` | What the three executables share as processes: configuration, logs, telemetry, connections, notifications, sealing, serving files, stopping |
| `crates/provatia-authoring` | What turns the questions and tests that an author states into QTI documents, and reads them back |
| `crates/provatia-kernel`, `-lti-tool`, `-platform` | The three services, each an executable of its directory's name |
| `crates/provatia-kernel-client`, `packages/kernel-client`, `packages/platform-client` | The clients: Rust of the kernel's management endpoints, TypeScript of its candidate endpoints and of the assessment platform's API |
| `packages/attempt-controller`, `tokens`, `player-components`, `player` | The player's layers |
| `packages/staff-interface`, `candidate-interface` | The two interfaces of the assessment platform |
| `tools/` | Crates and packages used only by tests and checks, each described by its README |

The layers are held by checks:

| Rule | Held by |
|---|---|
| Nothing depends on `provatia-kernel` or `provatia-platform` | The `bans` of `deny.toml` |
| `provatia-qti-runtime` is used by the kernel, by its conformance adapter, so that the conformance runner does not depend on what it judges, and by tests, which score with it the questions that `provatia-authoring` writes, the tests that the assessment platform assembles, and the templates of `provatia-programmes` | The same |
| What carries Apache-2.0 (the QTI libraries, the player, its tokens and components, and the clients of both APIs) depends on nothing under AGPL-3.0 | `scripts/check-licences.ts` |
| `@provatia/candidate-interface` depends on neither React nor the staff interface, so a candidate's page loads Lit and the player alone | Its manifest, and the first-load budget of `specs/platform/candidate-interface` "First load of the candidate interface" |

Outside their tests, `provatia-service` and `provatia-api` depend on no other Provatia crate, and the library crates on neither. Idempotency keys and authentication stay in each service: they own tables, and a crate that owned tables would be a shared schema. Notifications own none, so their outbox, their listener, and the waiting requests they wake are in `provatia-service`.

The crates and packages of the assessment platform sit in the same Cargo and pnpm workspaces as the rest. Their names, their dependency rules, guides of their own, and the spec group `platform/` keep a move to a directory of their own a matter of moving directories.

*Alternative: one crate and one package.* Simpler to build; the QTI libraries and the attempt controller could not be used without the rest.

### QTI

#### All of QTI 3.0.1, each element and attribute in a fixture

The runtime executes and the player renders every construct of the QTI 3.0.1 assessment test, section, and item information model, but what it leaves to a vendor: `qti-custom-interaction`, `qti-custom-operator`, and a `qti-selection` or a `qti-ordering` that a vendor extends (interpretation INT-132). Those are modelled, stored, and exported, and `specs/kernel/deliveries` "Deliverable content" refuses to deliver them. An `xi:include` with an `xpointer` is rejected (`specs/qti/content-packages` "Unresolvable inclusions"): QTI admits it, and no public document says which XPointer schemes content uses.

`provatia-conformance check` fails on an element or attribute of the XSD that no document of a fixture holds, unless `conformance/coverage-exclusions.tsv` says why (`specs/qti/conformance-suite` "Every element and attribute covered"). QTI 3.0.1 content depends on three other specifications, implemented too: the portable custom interaction API, CAT 1.0, and the QTI 3 profile of AccessForAll PNP 3.0.

*Alternative: the certification guide's Advanced level and chosen features.* Valid content would be refused at delivery, and the choice would follow whichever client was in view.

#### The model is typed, and reading validates

`provatia-qti` represents QTI as Rust types that follow the XSD: required attributes are fields, enumerations are enums, content models are sum types. One statement after each struct says what each field holds of its element, and reading, writing, and the walk over content follow from it. Reading XML into the model is the validation, but for what `specs/qti/content-model` "What reading leaves to a validator" names; referential and type checks run once on the whole document, and diagnostics carry source positions. A model built in code is written as it is, and judged where it is read. `specs/qti/content-model` "Lossless round trip" defines what a write keeps.

The XSD is used in tests alone: the writer's output is validated against it with `xmllint`, and `provatia-conformance check` fails on an element or attribute of it, or of the PNP profile's, that the model lacks. MathML 3 and SSML 1.1 content is kept as written and checked against declarations in `provatia-qti` of their schemas, with the W3C notices of those schemas; a test fails where the declarations and `xmllint` judge an element differently. The schemas and the `1EdTech/qti-examples` corpus are fetched by pinned URL and checksum, and not redistributed.

The crate also holds what `specs/qti/content-inspection` defines, so the rule for what a candidate may see is tested beside the model it applies to.

*Alternative: validate against the XSD at run time.* `libxml2` would be a C dependency of every user of the crate, beside the typed model.

*Alternative: `serde`.* It stops at the first fault of a document, and its errors name no line.

#### The runtime is a pure state machine

`provatia-qti-runtime` has an item session and a test session. A test session takes every input with a timestamp (begin, respond, submit, navigate, suspend, resume, grant time, an adaptive stage, an external score, a re-evaluated item), and an item session those that its clock depends on. An input changes the session, which then gives what the caller needs: the moves available, the presented content, the visible feedback, the outcomes, the time remaining, and any request for an adaptive stage. The caller supplies the time, and a seed when a session is created.

- Behaviour is tested as inputs in and state out, without mocks.
- Selection and ordering are computed once from the seed and stored in the state, and so are an item's shuffling and template values once the candidate reaches it, so no later code, nor a newer release, computes again what a candidate was shown.
- State is saved in the parts `specs/qti/test-processing` "Saved and restored sessions" states, so a caller stores and loads each apart.

*Alternative: a runtime that reads the clock and a random source.* Simpler signatures; sessions could not be reproduced, and tests would control global state.

#### Outcome processing runs where something reads the outcomes

Outcome processing "takes place each time the candidate submits the responses for an item (when in individual submission mode)" (QTI 3.0.1 information model, section 2.9), and reads every item. Each run starts from the outcomes' defaults, so the last alone decides the result; the earlier runs matter only to what reads the outcomes meanwhile, to a rule that draws a random number, and where a run may take more work than one may, since it then leaves the outcomes of the run before (interpretation INT-054). A test is therefore examined when its content is built: where nothing reads its outcomes before it ends, a submission needs its own item alone, and outcome processing runs when the part ends (`specs/qti/test-processing` "Restoring some of the items" and "Submission with some of the items"). A session that holds every item processes its outcomes at each submission, and the conformance suite runs such sessions.

The session of an item the candidate never reached follows from the seed of its instance, so it is derived when read and never stored (`specs/qti/test-processing` "Session of an item never reached").

*Alternative: outcomes computed from the change of one item's.* Constant work for a sum; the expressions QTI permits are many, and each would need a second evaluation that agrees with the first.

#### A conformance suite written from public documents

No official suite is available without membership, so `conformance/` is built here, as `specs/qti/conformance-suite` specifies: fixtures that are data only, each citing the public passage it derives from, and a record of each ambiguity with the reading taken, `conformance/interpretations.md`.

The runner compares the values an adapter reports with a fixture's as JSON, and reads durations, which have several forms, with its own reader. It does not depend on `provatia-qti-runtime`, which `deny.toml` holds, so a fault there cannot hide a mismatch.

*Alternative: tests written beside the code.* They would encode what the code does, and no other implementation could run them.

### Services

#### An installation is PostgreSQL and an object store

An installation runs PostgreSQL 17 or later and an object store, a directory or an S3-compatible service, of which the tests use SeaweedFS and no other was tried; a delivery whose content names one needs a CAT engine. There is no broker and no cache service: PostgreSQL holds the queues of work and the event logs beside the data, so a change commits together with its event and with the work it leaves, and `LISTEN` and `NOTIFY` wake the requests that wait for a change.

*Alternative: a message broker for events and a cache for sessions.* Two more services, and a change and its event would not commit together.

#### A service has one clock, that of its database

What a service times goes by PostgreSQL's clock, which every instance reads with the rows it acts on: the time of an attempt, a lease, the window of an examination, an expiry, and the order of the audit trail (`specs/platform/operations` "One clock for every instance"). `docs/installing.md` "Clocks" lists what still goes by the computer of an instance, and how far that may be off.

*Alternative: the clock of each instance's computer.* The runtime counts on from the last moment it was given, so where two computers differ by 2 seconds, each pair of requests they answer in turn takes 2 seconds from the candidate, and the difference must be watched and bounded for as long as the service runs.

#### A script keeps an installation on one machine

`installation/installation.sh` types what an operator would have to: it installs, creates an organisation, writes and restores a backup, upgrades, and adds the LTI tool. On the worst day a step left out is told by nothing, as the positions of the events that a restoration moves on. The passwords, the keys, and the certificate's place stand in one file, `/etc/provatia/installation.env`, which the script gives to Compose, and `compose` hands any other command to it. The guides say what each command does, in which order, and why, for an installation on several machines.

- What is refused changes nothing. What fails is taken back as far as nothing is lost by it: an upgrade that fails returns to the images and the databases from before that step.
- `new-customer` undoes its own steps when one is refused, and does not go on at the next run: it could not tell a tenant that it left half-made from one of the same name that serves a learning platform.
- A restoration asks the kernel for tenants, and not the platform for organisations: an installation that serves learning platforms alone has none.
- The script deletes no backup: when the newest is bad, the older ones are needed. The guide says how many to keep, and gives the line that removes the rest.
- The LTI tool is a service behind a profile of Compose, which a line in the settings turns on. Its role and its database are made when it is added, or when a backup from before is restored, since `create-databases.sh` runs at the first start of PostgreSQL alone, and its password stays out of PostgreSQL's environment, where it would have Compose replace the running server. An overlay for the tool would be three files: it stands in those for the proxy and for the host's network too.

*Alternative: an executable of our own.* It would need Docker's socket, a build, and a release before the first installation. A script is read before it is run, and continued by hand where it stops.

*Alternative: Docker's secrets.* They are files in a container, and the services take their configuration from the environment alone.

#### Row-level security keeps the data of each customer apart

Every row of a customer's data names its customer: the tenant in the kernel, the registration of a learning platform in the LTI tool, the organisation in the assessment platform. A transaction takes one of two roles, and neither can bypass the policies. One reads the rows of the customer that a setting of the transaction names, which one function sets; without the setting it reads none. The other reaches what is looked up before a customer is known, such as the directory of tenants, the digest of an access code, or the number of a score report, and what belongs to the installation, such as the signing keys and the rows of the queues that are due. The guides say what each role reaches (`docs/lti-tool.md` "Registration isolation", `docs/platform.md` "Organisation isolation").

*Alternative: a condition in each statement.* A statement that lacked it would read every customer's rows, and nothing would show it.

#### A policy hides its tenant from the planner

A policy compares a row's tenant with `(SELECT provatia_current_tenant())`, a subquery whose value planning does not know, and not with the function itself. PostgreSQL folds a stable function to its value when it plans (PostgreSQL 17, `src/backend/optimizer/util/clauses.c`, `estimate_expression_value`), and expects almost no rows of a tenant its statistics do not list, such as a new one, so an index that finds every row of the tenant costs it as little as one that finds the attempt's. For a subquery it takes "a result averaged over all possible values" (`src/backend/utils/adt/selfuncs.c`, `var_eq_non_const`), and keeps the narrow index. `specs/kernel/performance` "Rows read by a candidate's request" holds it. The assessment platform's policies compare the organisation the same way, and a test of each of the two fails on a policy that does not compare so.

A list of identifiers joined as a table, `unnest($1)`, is as unknown to planning, which then expects each identifier to hold an equal share of the rows (`eqjoinsel_inner`): all of them, where the statistics list one test. Reading the whole table then costs as little as its index. So a statement that joins such a list, of identifiers that many rows may each name, also asks for `= ANY($1)`, whose values planning looks up in the statistics (`scalararraysel`). `specs/kernel/performance` "Rows read beside another tenant's" holds it.

*Alternative: indexes that begin with the identifier they find, and not the tenant.* Every later index would have to keep to it, and the lists of a tenant need indexes that begin with the tenant.

#### API shape and identifiers

Both APIs are JSON over HTTP under `/v1`, with QTI documents as XML, on the rules of `specs/services/api-conventions`. Identifiers are UUIDv7 values written `<prefix>_<base32>`, so they sort by creation time, which gives a list a stable order, and an identifier sent to an endpoint of another type is refused.

A repeated request is answered from the resource it made or acted on, which its idempotency key names beside a digest of the request, so a secret shown once is never stored.

The OpenAPI document of each API is generated from its handlers, served, committed, and compared in CI, and every response of the tests is validated against it; the TypeScript clients' types are generated from it.

Content of every kind stands at one set of endpoints, `/v1/content`: the root element of a document and the prefix of an identifier say its kind, and the description gives each kind a type of its own, told apart by `kind`.

*Alternative: endpoints for each kind of content.* Four sets of them would do the same, and a client would pass the kind beside the identifier that states it.

*Alternative: bare UUIDs.* An identifier of another type could not be refused, and a log would not show what an identifier names.

#### An answer goes out before the rest of its request is read

A service may refuse a request whose body still comes, as an upload with a credential that was revoked. It answers at once, then reads what still comes and drops it, for 30 seconds at most and 5 without a byte, nginx's defaults for the same, so that the client learns why and the connection serves its next request.

*Alternative: close the connection with the answer.* The reset that follows can take the answer from a client that still sends (RFC 9112, section 9.6): a page that sends 30 MB learns in Firefox of a failed network alone.

*Alternative: read the body first.* A person would wait for a whole upload to learn that it is refused.

#### Secrets are random, and stored as digests unless they must be read back

| Secret | Form | Stored |
|---|---|---|
| API credential | `pvk_<tenant>_<random>` | SHA-256 digest |
| Candidate session token | `<tenant>_<random>`, with its expiry | SHA-256 digest |
| The operator credential | Configuration | Not in a database |
| Staff session, device cookie, entry token, invitation and reset links | `<organisation>_<random>`, 256 bits | SHA-256 digest |
| Platform credential | `ppk_<organisation>_<random>` | SHA-256 digest |
| The credentials of a delivery's CAT engines | Read back to call the engines | Sealed with AES-256-GCM under a key of the kernel's configuration, which a command replaces as the next row's |
| An organisation's API credential, a two-step verification secret, the secret of an examination's start codes, the private part of a report key, an access code | Read back to call the kernel, to verify a code, to show the current start code, to sign, and to print a list again | Sealed with AES-256-GCM under a key of configuration, which a command replaces by another while instances serve that read both; an access code also as a digest keyed by it, by which the entry page finds it |
| The quit password of an examination in Safe Exam Browser | Read back for the invigilator who types it | Sealed as the row above; its SHA-256 stands in the examination's configuration |
| The LTI tool's API credential of a registration, and the private part of its signing key | Read back to call the kernel, and to sign | Sealed as the row above, under a key of the tool's configuration |

Each credential, token, session, and link that a service issues begins with its tenant or organisation, so a request is routed before any row is read; an access code, which a person types, is found by its digest. A credential's prefix names its kind when it leaks. What is sealed keeps the rules of `specs/services/secrets`. Issuing a new candidate session token is how a launch tool resumes an attempt or opens a completed one for review.

A client reads the tenant and scopes of its own API credential (`specs/kernel/access` "Reading the API credential of a request"), so the assessment platform checks the nine scopes an organisation needs without provoking a refusal on each operation.

*Alternative: signed, self-contained candidate session tokens.* They would need key management and could not be revoked, and every request reads the attempt record anyway.

*Alternative: access codes as digests alone.* Nothing readable at rest; an invigilator who lost the printed list could not print it again without replacing every code, during an examination.

#### Work that no request finishes is claimed with a lease

Such work is a row of a queue. A worker claims one with `SKIP LOCKED` and a lease, so that one instance does it at a time, and another takes up what the first left undone once the lease ends. A lease can end while its worker still runs, so every step is idempotent. A row that fails waits, longer each time up to a bound. No transaction stays open across an outbound call.

The kernel has four queues, `attempt_deadlines`, `delivery_ends`, `bulk_jobs`, and `cat_engine_calls`, whose rows a worker claims through a function that names their tenant, and then processes in transactions of that tenant. A worker looks every second, and that of the calls to CAT engines, for which a candidate waits, at once when its own instance has queued one. Their lease is of 60 seconds, extended only by an update that names it. A row that fails waits 1 second at first and 4 minutes at most, and is then tried beside those that did not fail, so that it holds up none of them. Every change to an attempt locks its record first. A bulk job processes 10 attempts a claim and is released, so the jobs of every tenant take turns. What is done once for the installation, the gauges, the collection of the object store, and the deletion of expired records, runs in the instance that holds a lease on the database `main`; another takes it when the lease ends.

*Alternative: a transaction held open for as long as the work runs.* No lease to extend; each call to a CAT engine and each bulk job would keep a connection, and hold back what a vacuum may remove from every table of the database.

#### Events are written with their change and read up to the lowest number held

An event is a row written in the transaction of the change it reports, in either service. A transaction may take a place in the log and commit after one with a later place, so a reader needs to know up to where the log is whole. A trigger gives each statement that records events a number of a sequence, which the transaction holds as the key of an advisory lock until it ends; its events take later numbers. A reader takes the last number given, then the lowest held from `pg_locks`, and reads up to the lesser:

| A transaction that records events and | The reader |
|---|---|
| Takes its numbers after the reader took the last one given | Stops before them |
| Holds a number when the reader looks at the locks | Stops at that number |
| Has released it by then | Sees its events: PostgreSQL makes a commit visible before it releases the locks (PostgreSQL 17, `src/backend/access/transam/xact.c`, `CommitTransaction`) |

Each lock has a key of its own, so no writer waits for another, and a transaction that records no event holds nothing back, whatever else runs on the server (`specs/kernel/events` "Order of events recorded at once"). PostgreSQL warns that looking into `pg_locks` very often "could have some impact on database performance" (PostgreSQL 17, "pg_locks"); a read looks once, once more for each notification it waits for, and every 100 ms while an event is held back.

A position is the event's number encrypted as one AES-256 block under a key of the tenant's, or of the organisation's, and written as an identifier without a prefix, since the plain numbers are shared by every tenant on the database and would count the others' events (`specs/kernel/events` "Positions reveal no other tenant's activity"). A position is a non-negative number of 64 bits, so a block not encrypted under the key, such as another tenant's position, decrypts to one with a probability of 2^-65, and is refused otherwise. The key is never rotated, since clients store positions.

*Alternative: the oldest transaction in flight as the horizon.* No lock; a transaction left open by any application on the server would hold back every tenant's events.

#### An event is kept for 90 days, and what it told is read again after

An event of either log is kept for 90 days, the longest a client may stop and go on as if it had not. What it told of is kept longer: an attempt until its candidate is erased or its delivery deleted (`specs/kernel/operations` "Attempts kept"), an entry's admissions as long as the entry, and the audit trail as long as the organisation.

Events are deleted in the order of the log, so each log is whole from its first event. A read after a position whose next events are gone is refused, with the position of the log's end: the client reads the resources and then the events after that position, so a change made meanwhile is in one or the other, as the Kubernetes API answers a watch that begins too early (Kubernetes documentation, "Efficient detection of changes"). The kernel deletes expired events 1,000 a transaction in the instance that holds the lease, and the assessment platform as work of its queue. The LTI tool and the assessment platform do as their guides tell a client when their stored position is refused.

*Alternative: read from the first event kept, after a refusal.* A client would apply 90 days of events, each older than the resource it has just read.

#### Upgrades replace instances one at a time

Upgrades replace instances one at a time on an already migrated database, so two consecutive releases serve together. From the first release on:

| Change | Rule |
|---|---|
| A migration | Only adds, in statement forms that leave the previous release's reads and writes working, and inserts into `schema_compatibility` the oldest schema version whose kernel may serve the database it leaves. A shipped migration never changes |
| Removing a column or a table | A migration of a later release, once no supported release uses it |
| A stored form of attempt state the previous release cannot read | The release reads the new form and writes the old; the next one writes the new |

Before the first release there is no installed base, so migrations and stored forms are edited in place, and the upgrade test exercises the rules with a synthetic successor.

*Alternative: stop every instance to upgrade.* Simpler migrations; every open attempt would be interrupted.

### Kernel

#### Tenants are placed on several databases when one is not enough

Instances hold no state, so they are added until one database primary is the limit; then tenants are placed on several. Configuration lists the databases; `main` holds the tenant directory, and the operator names a tenant's database. API credentials and candidate session tokens begin with the tenant's identifier, so a request is routed before tenant data is read. Each instance caches where each tenant is placed, which never changes. A tenant's state stands beside its data, where the statement that verifies a request's secret reads it, so a suspension holds from its answer on, and the loss of `main` stops no tenant of another database that the instance has served before. A tenant that needs more than one primary is outside this design.

*Alternative: a schema or a database per tenant.* Migrations and connection pools would grow with the tenants, where this adds a database when load requires it.

*Alternative: the state in the tenant directory alone, cached by each instance.* A suspension would reach the instances seconds late, and one that cannot read `main` would have to refuse every tenant.

#### A tenant has one client that starts attempts

The kernel starts an attempt for whoever holds an API credential with `attempts:write`, and leaves admission to that client. A second client undoes the admission of the first: the learners of a learning platform whose LTI tool shares the tenant of an organisation's examinations would open tomorrow's. So the kernel refuses the second credential at the moment it is asked for (`specs/kernel/access` "One client that starts attempts"), and the LTI tool one with scopes it does not use, as the assessment platform's has (`specs/lti/registrations` "Scopes of a registration's API credential"). The request can say that both are wanted, since a client whose credential is revoked before it holds the next is refused in the middle of examinations.

*Alternative: a sentence in each guide.* An operator who adds a learning platform reads the guide of the tool, and not that of the platform it endangers.

*Alternative: a mark on each credential of the client it is for.* Whoever shares a tenant would type the same mark twice.

#### A package stays compressed until a file of it is needed

Reading a package expands each entry once, to check its size and its CRC-32, and keeps its place in the archive; whoever needs a file's bytes expands it anew, so an import holds the archive and the files it works on. An instance holds 256 MiB of packages at once, two of the greatest size, exports included; one beyond that waits 10 seconds for that room and 10 for its turn, and is then refused with the time after which to ask again, before Provatia's client gives up at 30 seconds. A document sent alone takes a turn of its own, since an import keeps its turn while it stores assets.

The documents of a package are bounded apart: a document can take 150 times its text once read, and a ZIP archive can hold that text in a thousandth of its length. An import drops the model of an item or a stimulus once it is checked, and keeps its references and variables. It counts from the text of a document what reading it will take, before it reads it (`docs/kernel.md` "The memory of a package's documents"). The documents of a package take at most 256 MiB less the package's length (`specs/kernel/content-repository` "Memory of a package's documents"), and a package at most 128 MiB ("Package size"). An export counts in its own limit what it takes from the manifests of the imports its content came from, and reads them one after the other ("Manifests of an export").

What an instance reads for attempts is bounded too, since the candidates of many tests come back together when it begins anew (`specs/kernel/content-repository` "Memory of the tests of attempts"). The memory of a test is summed before its documents are read, and what is read at once shares 128 MiB, as much as one test may take: ordinary tests are read eight at a time, and one at the limit alone. Of those that take more than an ordinary one, one at a time waits for room, so that an ordinary test waits behind one of them at most.

Which test a request needs is known only within its transaction. Where its instance lacks that test, the request gives the transaction up, with its connection and its locks, and begins again once the test is read. So a crowd at large tests leaves the connections, and the rows of its deliveries, to everybody else.

*Alternative: seats for those that wait, as many as half of the connections.* Whoever finds none would be refused at once. A class of 40 that starts one new test, which is read once for all of them, would fill the 16 seats and see an error.

*Alternative: the body staged in the object store and read by ranges.* An import would hold no archive; each file read would be a request to the store, and the package library would become asynchronous.

*Alternative: every test read as it is asked for.* 32 tests at the limit, one for each connection, were read within 3.4 s on 4 CPUs, where they take 14 s one after the other, and took 3,381 MiB: the system ends an instance that has what `docs/kernel.md` adds up, and it begins anew before the same candidates.

#### Items and sections are placed in a root of their own for an assembled test

The kernel resolves a test's reference "by relative path within that root, to the latest version stored at that path" (`specs/kernel/content-repository` "Content paths"), each import has a root of its own, and an assembled test takes items of many imports, each in the version it names. So a root may be created holding versions of the tenant's items and sections ("Items placed in a root" and "Sections placed in a root"): the kernel places each under a directory named for the root that stored it, and the test refers to those paths and pins them, so an assembly of 1,000 items takes two requests. An item stays one content object, with the images, styles, and stimuli of its own root. An export writes each such root's files under its directory; module locations of portable custom interactions are paths from the package's top (interpretation INT-026), so their files are written there too, and an export is refused when two imports hold different files at one of those paths. What a root is created with never changes, so each version of an assembled test has a root of its own.

*Alternative: export the items and import them into a new root.* Every assembly would add a version to each of its items, and the item bank's versions would not say what an author changed.

#### A title is looked for in order, without an index

Each content object holds the title of its latest version, and the list looks for the text in it, in the order of the list, until its page is full: for a text most titles hold that is a few pages, and for one that a single title of 100,000 holds, every object of the tenant, about 1,900 pages (`docs/kernel.md`, "Growth"). An index cannot serve the tenant's role: row-level security applies a condition before its policy only when the condition's function is `LEAKPROOF` (PostgreSQL 17, "Row Security Policies"), which those of `LIKE` and of array operators are not.

*Alternative: a trigram index read by a function that runs as a role of its own.* Two extensions, a role that reads every tenant's content, and a function that still read in order for a text of one or two letters.

#### An object that no row names is deleted once a day

No transaction spans a write to the object store. Each write takes a key of its own, and a request names what it wrote within a deadline or names nothing, so an older object no row names will never be named. Once a day, the instance that holds the lease removes such objects (`specs/kernel/operations` "Object store collection"); they are left by a failed transaction, a stopped instance, or a replaced file, and cost storage alone. It first deletes the roots that hold no content and were last added to more than 30 days ago, whose assets nothing can present (`specs/kernel/content-repository` "Roots without content"). An erasure does not wait for it: an attempt records that an upload to it began, and its removal deletes every object under it.

*Alternative: the request that fails deletes what it wrote.* A stopped instance deletes nothing, so the daily look would still be needed.

#### Assets are served under a signed prefix that keeps package paths

A browser loads an asset from `/v1/assets/<grant>/<root>/<path>`, which the kernel streams from the object store. A grant is a signed value naming the tenant, the delivery, and the hour it was issued in. Every asset belongs to a root: an import creates one for its package, and a client names one for assets it uploads. The path is the asset's within its root, so a relative reference inside a stylesheet or a module resolves to its sibling. Every candidate of a delivery receives the same URL for an asset within an hour, and the response is immutable until the URL expires, so a network in front of the kernel serves repeats; responses allow any origin, since the grant is the access control. `specs/kernel/candidate-session` "Asset URL lifetime" says how long a URL lives, and the attempt controller retrieves the item again before then (`specs/player/attempt-controller` "Asset URLs renewed before expiry"). Candidate files are not served here (`specs/kernel/candidate-session` "Candidate files are downloaded").

*Alternative: URLs signed by the object store, one per object.* The kernel would stream nothing; a relative reference between assets would not resolve, and the filesystem backend would need another mechanism.

#### A delivery's end is the kernel's

A delivery may state `ends_at`, at which the kernel closes it and completes every open attempt (`specs/kernel/deliveries` "End of a delivery"). A client would end attempts only as often as it looks, and while it runs. The candidate reads the time left from the kernel, which shows only an end it holds, and a last response is accepted or refused at one moment for every candidate. A request after `ends_at` finds the end applied, as one after a time limit does, and the worker of `delivery_ends` completes the attempts no request touches within the bound of `specs/kernel/performance` "Simultaneous end", which also bounds attempts started together under one time limit. A changed `ends_at` reaches a candidate with the next response, at most one longest wait later.

*Alternative: the client terminates the open attempts at the end.* Attempts would end up to a minute apart, run on while the client is stopped, and the player would show 20 minutes to a candidate whose attempt ends in 5.

#### Rules of an examination are settings of the delivery

An examination states rules of its attempts that no attribute of QTI holds whole. The kernel holds them as settings of the delivery (`specs/kernel/deliveries`), which it enforces and the player shows. The same package then serves examinations that differ in them.

| Rule | What the QTI 3.0.1 information model has for it | What that leaves open |
|---|---|---|
| An answer is final once chosen | `max-attempts` in a part that submits each question by itself: once no attempt is left, "the values of the response variables are fixed" (2.2.1, 7.19.1) | The question closes with its answer, and its recording with it, which EPS-TOPIK plays twice (`programmes/eps-topik/format.json`) |
| The end waits until every question is answered | `allow-skipping`, in such a part too: false, it lets no question be submitted without an answer (7.19.6) | The candidate can end the part while questions are neither submitted nor answered |
| A test part opens and closes at a time of day | Time limits, which count how long a part takes (7.40) | When it begins |

A schedule may be changed after the publication, as the window may, but only until the first attempt starts, so that an examination moved to another day keeps its parts in step. Every candidate's attempt also carries the supports the examination offers to all, such as contrast and text size, beside those of their own PNP document.

*Alternative: settings in the package.* A package would need attributes of Provatia's own, and could not serve two examinations that differ in them.

*Alternative: an examination for each subtest.* It closes each subtest at its time, but costs a candidate an access code for each, and gives no result across them.

#### Forms are drawn from one test

A test's selection draws different items for different candidates, each item as likely as any other, so what an author does for fewer candidates to see an item is to write more of them. Staff are told, before they publish, of each examination that can present items of the same identifiers, whatever its test, also where the two share them on purpose, as two sessions of one test do.

*Alternative: a limit of exposure, the share of a delivery's attempts that may draw one item.* Where each of 1,000 candidates draws 4 of 10 items, no limit can go below 40 per cent, and in 200 simulated deliveries the item drawn most reached 42.6 per cent on average without one. It would cost a count of every item, and each start would wait for the one before it. The one programme that speaks of exposure, IELTS, asks for a large bank and names no share, and a CAT engine controls the exposure of its items itself.

*Alternative: forms written by hand.* A form per examination multiplies the work of writing items, and still exposes each form whole.

*Alternative: a list, kept with each examination, of the items it shares on purpose, of which staff are not told.* It spares them a line for each such examination, and asks them for identifiers that no screen of theirs shows.

#### Attempt state is stored in three kinds of row

| Row | Holds | Written |
|---|---|---|
| Plan | One row per selected item, in order: its key, its reference with the number of its instance where a section selects with replacement, its pinned version, and its saved instance with its place and seed | At start; extended when an adaptive stage arrives |
| Attempt record | State, position as a plan index, timers, and the saved test-level session, which does not grow with the test | On every change |
| Item session | One instance's variables and state | When it is first presented and when it changes |

A request is routed by the identifier its token begins with, and opens its transaction, takes its role, and sets its tenant in one round trip. Every write to an attempt, by the candidate, a client, or a worker, then locks the attempt record first, so a save never interleaves with a termination. A request restores what it reads or changes: a save, a play, a file, or a comment its item and the current one; a move or a submission the items it leaves and reaches; one that can end a part, or a test whose outcomes are read before it ends (decision "Outcome processing runs where something reads the outcomes"), every item. An answer that lists the moves available, as that to a move and the item view do, reads the key of every plan row beside them. The save identifier is the sender's and is stored in the activity trail, so a repeat is applied once. The `candidate` view of an item version is cached in each instance, bounded by bytes, since a version never changes.

An attempt whose stored order of items or stored position its test cannot give is not repaired, since nothing says which of the two is wrong. It ends as of its last input, with the answers it holds, when a client terminates it and at its delivery's end (`specs/kernel/attempts` "Attempt that cannot continue").

*Alternative: one serialised session per attempt, rewritten at each save.* The bytes of a save would grow with the test.

*Alternative: go on from the order that the seed gives again.* A candidate would meet questions in the place of others they had answered.

*Alternative: plan rows, item sessions, and the activity trail each hash-partitioned by attempt.* Partitions help when the rows in heavy use sit in one of them, when a scan of one replaces a scan of the table, or when dropping one deletes in bulk (PostgreSQL 17 documentation, "Table Partitioning"). A hash of the attempt spreads the attempts in progress over all of them, and no tenant and no age has a partition to drop. With eight partitions of each table the database spent more CPU on every operation of a candidate, and on removing attempts and on vacuum. They were ahead in one case: 8 connections that stored starts without pause stored 2,450 a second, and 1,850 in plain tables, a rate that the starts budgeted for 25 instances reach.

#### The kernel computes the candidate view

For each item a candidate retrieves, the kernel sends the `candidate` view of `provatia-qti`, the content the runtime presents (shuffled order, resolved templates, visible feedback), and the catalog cards the PNP document selects. An item is a JSON document whose members `specs/kernel/candidate-session` "Item view format" lists, one of them the QTI XML; the player parses the markup and maps it to components. Scoring happens in the kernel alone. The model admits only the QTI HTML subset, so stored content holds no script, event handler, or scripting URL; portable custom interactions are the one case where content brings code, and run in a sandboxed frame.

*Alternative: run the runtime in the browser through WebAssembly.* Feedback would be immediate, and the answer key would be on the candidate's device.

#### The kernel measures time, and a disconnection does not pause it

The runtime computes durations from the timestamps it is given, and the kernel gives those of its own clock: the statement that locks an attempt for a request reads the time with it (decision "A service has one clock, that of its database"). A candidate who disconnects is treated as present; `specs/kernel/candidate-session` "Kernel-enforced time" lists the intervals the clock stops for. A response given before a limit and delivered after it is refused unless the test sets `allow-late-submission`, since a timestamp from the device would let a candidate extend their own time. A person grants time or suspends the attempt.

*Alternative: pause while the candidate is disconnected.* It helps a candidate on a poor network, and lets any candidate stop the clock by disconnecting.

#### The kernel revokes candidate session tokens

A candidate session token is a row of a digest and an expiry, which only the kernel can delete. A client may revoke an attempt's tokens, or ask that issuing one revoke the others in the transaction that inserts it, so no moment has two usable tokens (`specs/kernel/attempts` "Revoking candidate session tokens"). Every candidate request reads its token's row, so a revoked token costs no added read. A request already waiting when its token is revoked is answered when its wait ends, at most 55 seconds later (`specs/kernel/candidate-session` "Longest wait"), with a state its browser already showed, and its next request is refused; waking it would add a notification to every revocation for nothing the candidate has not seen.

*Alternative: suspend the attempt at a readmission.* The attempt would stop for the admitted browser too, and after the resumption the earlier token would work again.

#### A candidate session token lasts 12 hours, used or not

A token lasts 12 hours and does not end sooner for inactivity (`specs/kernel/access` "Candidate session token lifetime"). A candidate reads a long passage, or loses the connection, without sending a request, and would be shut out of an examination whose time runs on. What an unattended computer exposes is one attempt, which its own time limits and the delivery's end complete, and whose token an invigilator can have revoked. NIST SP 800-63B-4 asks for an overall limit of at most 24 hours at AAL2 and 12 hours at AAL3, which the 12 hours keep, and says that an inactivity limit of at most 1 hour "SHOULD" apply at AAL2, from which this departs for the reasons above (OWASP ASVS 5.0, requirements 7.1.1 and 7.3.1).

*Alternative: an inactivity limit that the player's own requests reset.* The player follows the attempt through a waiting request for as long as its page is open, so the limit would measure the connection and not the candidate.

#### The candidate follows the attempt through a waiting request

```mermaid
sequenceDiagram
  participant P as Attempt controller
  participant A as Instance A
  participant DB as PostgreSQL
  participant B as Instance B
  participant C as Client
  P->>A: Attempt state, with a wait
  Note over A: Holds the request, with no database connection
  C->>B: Suspend the attempt
  B->>DB: Commit, then NOTIFY with the commits of the same 5 ms
  DB-->>A: Notification on A's listening connection
  A->>DB: Read the attempt record
  A-->>P: State: suspended
```

The attempt controller keeps one such request open, so a suspension, an elapsed limit, or a stage reaches the candidate without an act of theirs. An open request holds no database connection (`specs/kernel/performance` "Waiting requests use no database connections"). Each instance gathers the notifications of its commits for 5 ms and sends them in one statement on a connection of its own, since PostgreSQL serialises the commits of notifying transactions; the 5 ms is chosen, and adds at most that to the answer time "Waiting requests are answered promptly" bounds. The tables stay the source of every answer: a notification lost delays a response until its wait ends and loses nothing. An instance listens before it serves, and wakes every waiting request once a lost connection is replaced. The assessment platform answers a candidate who waits for admission the same way, from `provatia-service`.

*Alternative: polling at an interval.* Changes would arrive late by up to the interval, and requests would flow when nothing changes.

#### A PNP document comes with each attempt

A client that knows a candidate's needs sends a PNP document when it starts the attempt. It applies to that attempt alone, and the kernel keeps it with the attempt, until the candidate is erased or the delivery deleted. The assessment platform keeps one with each candidate record and sends it with each start.

| Handled by | Supports | Stated in |
|---|---|---|
| Runtime | Additional testing time, for the attempt or for each timed unit | `specs/kernel/accommodations` "Additional testing time from the PNP document" and "Additional time for each timed unit" |
| Kernel | Catalog cards; the document sent to CAT engines | `specs/kernel/accommodations` "Supports reach the candidate"; `specs/kernel/adaptive-delivery` "Engine sessions during an attempt" |
| Kernel and player | Breaks | `specs/kernel/breaks`; `specs/player/shell` "Control for a break" |
| Player | The card supports of QTI 3, the display and speech supports, spell checking, note-taking, and the interface language | `specs/player/accessibility`; `specs/player/design-system` "Localisation" |
| Host page, through the tool interface | On-screen tools and companion materials | `specs/player/accessibility` "Tools are supplied by the host" |
| Nobody: returned with the attempt | Restrictions of read-aloud, keyword emphasis, item translation, encouragement, hazards, the physical environment, hardware, braille, tactile materials | `specs/kernel/accommodations` "Returning the PNP document" |

Other tools can be built on the player's tool interface, so by decision "The kernel boundary" they are, but notes and highlighting, which every host would build alike. A break is a suspension that the candidate starts and ends. The supports left to nobody need content written for them, or the people and things around the candidate. Read-aloud uses the browser's speech synthesis, which reads neither SSML nor pronunciation lexicons (`specs/player/accessibility` "Authored speech").

*Alternative: a record of each candidate's needs in the kernel.* The kernel would hold what may tell of a disability of candidates who take nothing, and need the identity management that clients have.

#### A break is a suspension that its candidate starts and ends

The kernel suspends the attempt with the reason `break` at a request with a candidate session token, and resumes it at another. A suspension already stops the time of every timed unit, keeps every response, moves the close of a scheduled test part, and leaves the delivery's `ends_at` where it is; the trail, the events, waiting requests, and the restart of a player work for a break as they do for it.

Its candidate ends a break, and no other suspension; a client ends either. One that suspends an attempt on a break takes the suspension over: the break ends there, which the trail records as that one suspension, and the candidate waits for the client.

The request for a break carries an identifier, `save`, as a move does, and the return names the break it ends by it. A browser that repeats a request whose answer was lost, or a copy that arrives late, then neither starts a second break nor ends one the candidate has taken since. The state gives the identifier of the break, so that another browser can end it.

*Alternative: a fourth state, `on_break`.* Every client that knows three states would have to learn it, to treat it as `suspended`.

#### The PNP document grants breaks, and the delivery limits their sum

AccessForAll PNP 3.0 gives `breaks` as a Boolean, with no number and no length, so whoever holds the examination states the limit. The kernel reads `breaks` where it reads additional testing time, so any client that sends a PNP document gets the feature; the LTI tool has none to send. A delivery may state `break_seconds`, the time of all breaks of one attempt together. Without it the attempt's end alone limits them, as the QTI 3 Conformance Certification Guide names no other limit for its feature A-11; where the delivery has no `ends_at` either, the attempt stays open until a client ends it, as one does whose candidate closed the browser in a test without a time limit.

When the time is used up the kernel resumes the attempt, and the time of the test runs, whether or not the candidate is back. The player says so a minute before.

Without a limit a candidate may be out of the invigilator's sight for as long as the attempt lasts. The form of the examination says so beside the field, so that whoever leaves it empty decides knowingly.

*Alternative: a number of breaks.* It forbids the third short break of a candidate who needs three, and leaves one of an hour.

*Alternative: keep the attempt suspended until an invigilator resumes it.* The limit would limit nothing where nobody invigilates.

#### A break does not move the end of the delivery

A break stops the time of the test, its parts, sections, and items, and moves the close of a scheduled part, as any suspension does (`specs/kernel/breaks` "Break and the clocks"); the delivery's `ends_at` runs on. The assessment platform tells staff, before a publication, how many candidates' breaks do not fit before the end, and they set a later one. It names none of them: an entry has no number before the publication, and a name would tell the need. A recording under way ends with what it holds, as the player says first (`specs/player/rendering` "Break during a recording").

The CAT engine learns nothing of a break: CAT 1.0 has no word for one, and INT-115 of the interpretation record keeps what an engine is told to what it needs. An engine that ends an idle session fails the next call, which `specs/kernel/adaptive-delivery` handles.

*Alternative: an end that moves for whoever took a break.* It would hold the room, the results, and the score board for all.

*Alternative: refuse a break during a recording.* The need may not wait.

#### A break is hidden, bounded, and recorded, and known to those who hold the examination

Time is part of what an examination measures, and the candidate has read the question; that a candidate may take breaks tells of a disability. So the questions leave the page during a break and the kernel gives none, the limit is on the sum of the breaks, the trail holds each with its item and whoever ended it, and no result, export, score board, or score report says that there was one. `docs/threat-model.md` "Breaks" lists each misuse, of a candidate and of staff, with what answers it. Two remain. A break taken before a recording gives its preparation anew, as a reload does (`specs/player/rendering` "Recording lost with the page"), and nothing keeps a candidate from thinking of a question during a break, which the limit bounds.

*Alternative: leave the question on the screen, as a pause of a video does.* A break without a limit would then be time without a limit.

#### The kernel is a CAT 1.0 client

On entering an adaptive section, or exhausting a stage, the test session reports that it awaits a stage and supplies the item results to send. The kernel makes the HTTP calls; the engine's answer, or the news that none will come, reaches the session as an input.

```mermaid
sequenceDiagram
  participant C as Client
  participant K as Kernel
  participant E as CAT engine
  C->>K: Create a delivery, with CAT engine credentials
  K->>E: Create Section, and Get Section to verify the item pool
  Note over K: An attempt enters the adaptive section
  K->>E: Create Session, with the attempt's PNP document
  E-->>K: First stage and sessionState
  K->>E: Submit Results, with the sessionState last returned
  E-->>K: Next stage, or no further items
  K->>E: End Session, unless the engine ended it
  Note over K: The delivery is closed and its last attempt completed, or it is deleted
  K->>E: End Section
```

Every call carries an access token of the OAuth 2.0 client credentials grant. The credentials are given when the delivery is created, and sealed with a key from configuration (`specs/kernel/adaptive-delivery` "CAT engine credentials at rest"). A change of the delivery gives them anew, once the engine's owner has replaced the secret or the operator has lost the key: the client holds them, and the kernel asks the token endpoint before it stores them. Calls are work of a queue, made at least once, and bounded as `specs/kernel/adaptive-delivery` "Bounded engine calls" and "Engine failures" state; "Engine calls repeated after a stop" says what a repeat carries. Where the CAT documents disagree, the client follows the REST binding, and the interpretation record states each case.

*Alternative: a CAT connector outside the kernel.* It would need an interface of Provatia's own for supplying stages, and the waiting time excluded from the attempt's would depend on a process the kernel cannot observe.

#### A result says which scores each item awaits

An outcome that a scorer sets holds a value before anyone has scored it, so the outcomes alone do not tell an essay nobody has marked from one that was given 0. The list of the outcomes still awaited stands beside each item's outcomes, and each revision keeps its own. A client that hands out what is to be marked then reads one answer for a paper of 36 essays, where asking for each item would bring 36 more, each with the item's content.

*Alternative: a status for each item.* It would not name which of an essay's outcomes, such as its content and its language, still awaits its score.

*Alternative: the list computed as a result is read.* The kernel would load the content of each item, which a result otherwise does without.

#### A revision stores what it changed

What a candidate did at an item, the responses above all, never changes once the attempt is completed. A mark, a correction, a rescoring, or an annulment changes the outcomes of the test, and what scoring gave of some items. The first revision of a result holds what the candidate did, and what scoring gave of every item; each later one holds the second alone, of the items it changed. The values of template variables count as given by scoring, since a corrected version may compute one otherwise. One statement reads a result as of a revision, from the rows up to that one: the last that names an item tells how it was scored.

20 essays of 2,000 characters, each marked in a request of its own, take 30 kB in the 21 revisions of their result. Revisions that each held the whole took 974 kB for the same 40 kB of answers, in the largest table of the kernel and in every backup of it.

*Alternative: what the candidate did in the row of the result.* Each change of the result would write that row anew, and a list without items would read past it.

*Alternative: what scoring gave of every item in each revision.* A result would be read from two rows, however often it was marked, but each mark of a test of 40 essays would write again what the other 39 were given.

*Alternative: the responses from the item sessions, which hold them too.* They hold them as a session needs them, so a result would be read with the content of each item.

#### Rescoring adds an override and re-evaluates

A rescoring is accepted only for a version that item processing accepts for re-evaluation, that declares the same externally scored outcomes, and that is not the one delivered, but in the place of an annulment. It records an override on the delivery, and a bulk job re-evaluates the item in each completed attempt after the last it visited, writes a result revision where another version then scores the item or it is left out, and records `delivery.rescored` when every attempt is visited.

An attempt that completes while the job runs is evaluated against the override at completion, under the same lock, and one the job reaches twice already reflects the latest rescoring, so each attempt gains at most one revision. Open attempts keep their plans; later attempts pin the replacement. A replacement declares the same externally scored outcomes, so a final result awaits a score again only where its processing stops, or its range does not hold the score. What anyone is shown of a rescored item is the markup and assets of the version delivered, with the re-evaluated outcomes. The delivery lists each rescoring it accepted, so a client whose request went unanswered learns whether it took effect (`specs/kernel/results` "Rescoring progress and replacements").

An answer is scored by what its candidate was shown. The replacement's template processing runs from the seed of the item session. Where a variable that it only draws comes out otherwise, as from a wider range or after one draw more, it runs again with the values the session holds in the place of those drawn, and computes the others from them. The first run comes first because only it gives again what a rule made of a variable's own draw, such as twice it, or decided by a draw.

A replacement that would still have shown the candidate something else is left out of the attempt's rescoring. The runtime tells by presenting the delivered version with both sets of values, so whatever a presentation can show is compared: printed text, MathML, object parameters, template blocks and inlines, and choices. The values given to a portable custom interaction all count, since what its module does with them cannot be told. Feedback does not count: it answers the candidate, and the answer it prints is what a rescoring corrects.

An external score outside the replacement's range is let go, and its outcome awaits another: only a scorer knows what 10 of 10 is worth of 8.

*Alternative: leave the item out, and keep the score.* It would count in a total whose maximum has been lowered: 22 of 20, and a pass for who had failed.

*Alternative: cut the score to the new maximum.* An essay given 10 of 10 and one given 8 would both have 8 of 8, which no scorer said.

What cannot be scored again keeps its score, and is named: the event of the end names each attempt skipped, whose stored state cannot be used (`specs/kernel/results` "Attempts that cannot be re-evaluated"), each result names the items left out of it, and staff are told of how many results that is so before they release them (`specs/platform/rescoring` "Results with a score a rescoring left").

*Alternative: a rescoring that ends at the first attempt it cannot score.* One attempt would keep a corrected key from every other candidate.

*Alternative: replace the pinned version in every plan.* Open attempts would see an item change under them, and a completed attempt's content could not be reproduced.

*Alternative: draw again, and leave out each attempt whose values differ.* One run instead of two; a corrected range would leave most attempts with the outcomes of the faulty version, although their sessions hold the values to score them by.

*Alternative: keep every value the session holds.* Nothing would be drawn or compared; a wrong sum that template processing computed, which a rescoring is asked for to correct, would be kept too.

#### A faulty item is annulled by a rescoring that names no version

A question found without a right answer gives everyone who was given it the points it gives at most (`specs/kernel/results` "Annulling an item"). The rescoring says `annulled` in the place of a version, and the kernel derives what scores by: the item in force, whose response processing gives each numeric outcome that it sets the `normal-maximum` of that outcome. The question itself gains no version, so the item bank holds none that gives points for nothing, and no later test takes one.

The points go to who was given the item, one never opened too. Outcome processing reads every item of the plan, so a version that gives points for any answer also gives them to whom a pre-condition or a branch rule led past it; the runtime alone knows who that is, and scores them by the item as it was. The rescoring keeps the version whose points it gave, so that one who still writes then has the same points in the end as one who had finished.

A person gives the score of an essay, and an item that sets an outcome without a `normal-maximum` does not say what it is worth. Neither can be annulled, and the refusal says what to do in its place: any number the kernel chose would be a guess.

Whom an annulment reaches is counted when it is asked for, from the attempts of one delivery. It is asked for once or twice in the life of an examination, and a count kept beside it would be written at every start.

*Alternative: a version of the item that gives its points to any answer.* No new kind of rescoring; but someone who knows QTI writes it, it reaches those led past the item, and the next test takes it.

*Alternative: a correction of the score in each result.* An item scored by its own rules takes no score from outside, and 640 results would need as many requests.

#### A corrected test gives its scoring, and the delivered one everything shown

A wrong conversion table, weight, or pass mark of a test is corrected as an item's key is: by a rescoring, with a version of the test whose scoring alone differs. The kernel puts the outcome declarations, the outcome processing, and the weights, variable mappings, and categories of the item references of that version into the documents of the version delivered, and gives an attempt that is scored with it the result as its content. A candidate is thus shown the delivered version whole, its title and files included.

What may differ is named, member by member of the model, and anything else is refused, so a member that QTI or the model gains is refused until someone decides about it, and the compiler asks for that decision, since the comparison names every member of the model. An outcome the version delivered declares is never gone from the corrected one, since a client may read, rank, or report by it.

A completed attempt keeps its items' outcomes, and runs the test's outcome processing over them again. An item's re-evaluation against the version it has, which the runtime also offers, would draw again what its response processing draws at random, and change a score the correction has nothing to do with.

A result names the version of the test and of each item that scored it, so an attempt whose score stays gains a revision too: "4 of 5" and "4 of 10" are the same points and another result, and an appeal is judged by the range the result names. It costs an attempt whose score stays what one whose score changes costs, three statements of the kernel, in the background; an attempt that never had the item gains none.

*Alternative: run the corrected test as it is.* A picture replaced under the same path would change for whoever starts later, and the root of the corrected version would have to join those a delivery serves.

*Alternative: name what may not differ, and take the rest.* A member that QTI or the model gains would pass unseen.

#### The kernel says what was corrected, and refuses an item without the test that counts its points

The kernel says what was corrected since a delivery in one request: each item whose latest version has another document than the one that scores the delivery, and the test where the scoring of its latest version differs from the one in force. An import gives each document of a package a new version, changed or not, so a list of the later versions would name every question of a package imported again for its table. An item is listed also when only its wording changed: to tell would read and parse both versions of each item, and a rescoring with it changes nothing.

Each item of which that version pins a later one with another document is replaced by it in the same rescoring, since an outcome of the test may count the points of its items: a test assembled here declares the sum of their greatest scores, and one out of 100 divides by it. An item whose greatest score changes is therefore refused alone where the test declares a greatest score of its own, and goes with a version of the test that pins it. The kernel refuses it, where it also says what was corrected, so that the list and the refusal are one comparison and every client has both.

*Alternative: refuse such an item in the assessment platform.* An LTI tool and a customer's own client rescore through the kernel, and would read "4 of 2".

*Alternative: compute the test's greatest score anew from its items.* The kernel would write a number that the test's author declared, and could not tell a sum from a scale that only happens to equal it.

*Alternative: the assessment platform makes the list.* It would ask the kernel for each item of the test, some hundreds of requests, and compare in a second place what the kernel compares before a rescoring.

#### What a tenant used is counted from its events

`attempt.started` is written once in the transaction of each start, and an erasure leaves it. The operator therefore reads a month's attempts from the event log, for as long as its events are kept, and the stored bytes from the rows of the files as they are at that moment.

*Alternative: a table of counts, raised at each start.* Every start of a tenant would wait for one row at the moment all its candidates press Start.

### Player

#### The player is layered packages, changeable at four depths

| Depth | Mechanism | Example |
|---|---|---|
| Restyle | Override tokens, or supply a theme | Brand colours and type |
| Rearrange | Slots and parts of `<provatia-player>` | A header of the host's |
| Replace | Register a component for a QTI element; assemble a shell from public components | Another choice interaction; the item renderer in a lesson |
| Rebuild | The attempt controller alone | An interface of the host's own, in any framework |

- The LTI tool, the candidate interface, and the staff's preview take `<provatia-player>` whole. Marking, the results, and the pages of a question and of a passage take the item renderer, with a component of their own for the marking guide.
- `<provatia-player>` is built from public components alone (`specs/player/composition` "Composed from public components"), so what it needs a host can use.
- The attempt controller has no DOM dependency, and the components call no endpoint of the kernel. The save queue, retries, timers, and the waiting request are in the controller; the queue is kept on the device, in IndexedDB in a browser.
- Each interaction's code is a chunk loaded when an item uses it, and so is each support that stands apart from the interactions, such as read-aloud or the line reader (`specs/player/performance` "Load only what the item needs").
- The renderer maps QTI elements to components through a registry. Components are `provatia-*` custom elements, since the registry is shared by the page and a host may load another library that registers `qti-*`.
- The gallery shows every component in every state, and is the source of the visual tests. `docs/interface-design.md` holds the visual direction.

*Alternative: one player with configuration options.* Each need its options did not foresee becomes a request for another option.

#### A candidate sees one question, and no promise that is not kept

`docs/interface-design.md` gives a candidate one question, the time, and "Saved". Each word of the player follows a fact of the attempt controller or of the kernel:

| The candidate is told | Known from | Because |
|---|---|---|
| Which questions are answered | `moves.answered` of the item view | A list the device kept would call every question open at a second computer |
| That the next press ends the test | `moves.next_ends_test` | WCAG 2.2 success criterion 3.3.4 asks that ending be confirmable |
| That a part ends, and not the test | `end_test_part`, offered only where a part follows | Two controls would do the same in a test of one part |
| One time | The `unit` of each remaining time, and `seconds_until_delivery_end` | The test's limit and the delivery's end both end the attempt, so the later never comes |
| That every answer is saved | The kernel's answer to the last one, which the completion event waits for | Text typed as the time ends may be refused |
| Whether their time has begun, and how they learn their result | `attempt_open` and `candidates_read` of the entry | An attempt may go on at another computer, and an examination may show its candidates nothing |

A move, a submission, and the end are sent again like a save until answered. A move and a submission carry an identifier as a save does, so that each is made once, wherever the candidate has gone since; the attempt ends once. Flags stay on the device.

*Alternative: flags in the kernel.* They would follow the candidate to a second computer; the kernel would hold data that nothing scores or reports, and that tells whoever reads an attempt where the candidate hesitated.

#### What is typed is saved once for a pause

A field that takes text gives it to the attempt controller once no key follows for 1 second, and every 5 seconds while keys follow. An essay typed at 4 characters a second thus makes one request every 5 seconds, where saving each key would make 20. 1,000 candidates typing at 3 keys a second would ask 3,000 saves a second of a kernel budgeted for 500 an instance (`specs/kernel/performance` "Kernel performance budget"). Both times are chosen; the second is the most a candidate types again after a fault of the device. The text is given at once before anything that could lose it (`specs/player/rendering` "What is typed is given before it can be lost"). The attempt controller holds each response it is given, so an interface of a host's own decides when it gives one. It sends the newest version of an answer first. Half an hour of typing without a connection leaves 360 versions on the device, 1.3 MB of a text that grows to 7 kB; the kernel keeps the last it takes, and the time may end while the others are on their way.

*Alternative: the attempt controller delays sending and holds each key on the device.* The device would write the whole text at each key, and a choice, which needs no pause, would wait for one.

*Alternative: hold the newest version alone.* Where the kernel refuses it, as for its length, the one before, which it would take, would be gone.

#### What QTI's vocabulary lacks is a `data-` attribute that another player ignores

QTI 3 admits `data-` attributes on its elements as a vendor's extension (QTI 3.0.1 XSD, "Schematron Extension Validation Rules"; `conformance/interpretations.md`). Four state what the programmes ask and the shared vocabulary cannot say:

| Attribute | Asks the player to | Another player |
|---|---|---|
| `data-counter-unit="words"` | Count words, as IELTS, TOEFL iBT, and PTE Academic do, where `qti-counter-up` and `qti-counter-down` count characters | Shows the count in characters, which still serves the candidate |
| `data-clipboard="interaction"` | Keep the text of an extended text interaction in its box, with its own cut, copy, paste, undo, and redo, as TOEIC Speaking and Writing and PTE Academic do (`specs/player/rendering` "Written answer kept in its box") | Lets the candidate paste |
| `data-length-hint="dashes"` | Draw a dash for each character that a text entry awaits, as "Complete the Words" of TOEFL iBT shows how many letters of a word are missing (`programmes/toefl-ibt/format.json`) | Sizes the field for them |
| `data-questions="10"` | Number and count the questions of an item, as a set of notes with ten gaps is ten questions of IELTS Listening (`programmes/ielts-academic/format.json`; entry INT-124 of the interpretation record) | Shows the item without its numbers |

The number of dashes is `expected-length`, "a hint to the candidate as to the expected overall length of the desired response" (QTI 3.0.1 information model, table 5.162.4). A dash stands for a character to type, a space or a hyphen included, since that is what `expected-length` counts. The dashes stay for those not typed yet, and a screen reader is given the number, which everyone reads where the dashes have no room.

The kernel numbers the questions of an attempt from `data-questions`. A page of instructions between two parts states `0`, as does the introduction of oneself before the questions of PTE Academic, and has its title in the place of a number.

*Alternative: a counter of Provatia's own, outside the vocabulary.* Another player would show nothing.

*Alternative: underscores in `placeholder-text`, which needs no code.* They vanish with the first letter typed, when a candidate still counts, and a screen reader is given underscores in the place of a number.

*Alternative: dashes for every `expected-length`.* Content states it for the width of a field, and a gap for a whole word would tell its length.

*Alternative: count the interactions of an item, or its responses.* One match interaction may ask six questions or be a single one, and an author alone knows which.

#### Scripts are shown in the fonts the system has

The design tokens name a font family for Japanese, one for Korean, and one for Arabic, each from the fonts that the systems `docs/player.md` supports install, and the player sets content of those languages in them, as it lays right-to-left content out right to left (`specs/player/design-system` "Fonts of Japanese, Korean, and Arabic"). So kanji take their Japanese forms, and a package states its text in its own language with nothing downloaded. Furigana over kanji, which the samples of JLPT print, are the HTML `ruby` that QTI 3 content holds and the player passes to the browser.

*Alternative: fonts of every script served with the player.* Every candidate would download fonts of scripts that few of them read, and the player would carry their licences.

#### The player draws the mathematics that browsers leave out

QTI 3 content holds MathML 3, of which browsers draw the part that MathML Core names. Left to them, one shows each `menclose` as a long division and another without its lines, and the numbers of a sum in columns run together into one. So the player draws the rest with what every browser has (`specs/player/rendering` "Mathematics that browsers do not draw"), and `docs/player.md` "Limits" lists what is still not drawn. A formula needs a font with mathematics tables, without which a root is drawn too small. On a device that has none, as one with Android, the player loads its own, cut to the characters of formulas, with the first formula ("Font of formulas").

*Alternative: a library that typesets formulas, such as MathJax.* It would draw by code of its own what every browser draws already, and bring that code and its fonts to every candidate whose test holds a formula.

#### Content runs in the direction of its language

An imported question may state that it is in Arabic and not that it runs from right to left: the default of `dir` is `auto`, by which QTI leaves the direction to the rendering system. The player takes it from the language, for a body and for each element that states a language of its own (`specs/player/rendering` "Direction of content that states none", INT-139), and the staff interface shows the fields of a question by the same function. What the assessment platform writes states `dir` all the same, for a player that infers nothing.

*Alternative: `auto` as HTML reads it.* The first letter that has a direction would decide, and turn an Arabic question that begins with "DNA".

*Alternative: the direction of the body alone, which what stands in it inherits.* Two Arabic words in an Indonesian sentence, each marked with its language alone, change places in every browser, and the rubric blocks and feedback of a test, which has no language, could state one for their paragraphs in vain.

#### Portable custom interactions run in a sandboxed frame

A portable custom interaction is third-party JavaScript carried in content. Its API assumes it shares a page with the player, where it could read the candidate session token and the host page.

```mermaid
flowchart LR
  player["Player"] -- "properties, variables, state, theme tokens, text appearance" --> frame["Frame: sandbox allow-scripts, opaque origin"]
  frame -- "ready, changed, response, state, validity, size" --> player
  frame -- "modules and assets" --> assets["The delivery's asset prefix on the kernel's origin"]
```

Each interaction has its own frame with `sandbox="allow-scripts"` and without `allow-same-origin`, so its origin is opaque. The player supplies the frame's document as `srcdoc`, with the bootstrap and RequireJS inline and the content security policy in a `meta` element. A `srcdoc` document keeps the policy of the page around it (HTML, "determine navigation params policy container"), so the inline scripts run only where both allow them: `@provatia/player-components` exports their SHA-256 hashes, computed from the bytes it inlines, and a host adds them and the kernel's asset route to its `script-src` (`specs/player/portable-custom-interactions` "Host page policy"); the LTI tool's player page and the assessment platform's pages do. The frame's policy limits scripts and requests to the delivery's asset prefix, so a module loads only from a file of its package (`specs/qti/content-packages` "Module locations are files of the package"). Two limits remain, which `docs/player.md` states. A frame can open a WebRTC connection to any host, carrying the item and the response it holds and nothing else, and on a host page without a `frame-src` it can navigate itself away with them, which the pages of the LTI tool and of the assessment platform prevent (`specs/player/portable-custom-interactions` "Frame kept on the page"). And read-aloud, answer masking, and the line reader do not reach inside it. The API follows section 3.7.12 and Appendix C of the QTI 3 Best Practices and Implementation Guide.

*Alternative: run the interaction in the player's document, as the API describes.* A faulty or hostile module could act as the candidate and read the host page.

#### A spoken answer is a file response of an interaction the player ships

QTI 3 has no interaction that records sound. A package states one as a portable custom interaction of the type identifier `urn:provatia:interaction:recording`, with a module that another QTI player may run, and the player runs it with a component of its own, loaded on demand from its assets. The module, one for the item bank and the reference simulations, records where such a player gives its content the microphone, so that the questions can work in a package that leaves (`specs/platform/questions` "Spoken question in another player"). It knows neither the candidate's additional time nor whether the item's media has been heard, so the candidate starts it. Its tests run it in a page that stands in for such a player, with a tone in place of the microphone: in Chromium and Firefox, and in WebKit on a Mac, since Playwright's WebKit for Linux, where CI runs, has no recorder. No other player has run it. A browser grants a microphone to no frame of an opaque origin (`docs/player.md` "Sources"), which a frame of the content has (`specs/player/portable-custom-interactions` "Isolation"). So the component asks for the microphone through a frame of the page's origin that holds no content and runs no script, to which the frame's `allow` delegates it; the content's frames keep their opaque origins, and no microphone. A host page whose permissions policy does not let it delegate the microphone gets an interaction that says it cannot record. It counts down the preparation and the response times the interaction states, stretched by the time multiplier of the candidate's additional testing time, records once, and gives a file response, which the kernel stores as any file and a marker plays in the marking screen.

A recording under way is in memory alone. A reload loses it, and the interaction starts again, saying so: a candidate may thus record a second time within the item's time, which the kernel still keeps. One that has ended is a response as any other, held on the device until the kernel has it (`specs/player/rendering` "Recording lost with the page"). At a time limit the interaction gives what it recorded, which the kernel keeps where the timed unit allows late submission; a reference simulation sets it on each timed unit that ends on a spoken answer.

*Alternative: write a recording to the device's storage as it is made.* It would forbid a second try, and leave on a shared computer the voice of a candidate who never opens the attempt there again, in a recording that is no answer yet.

*Alternative: an upload interaction for a recording made elsewhere.* A candidate would leave the test to record, and nothing would hold the times.

#### A shared stimulus keeps playing across the questions that share it

The player keeps a shared stimulus in place while the candidate moves between items that refer to it, so its recording plays on, as one recording of IELTS Listening does across its 40 questions in four parts, as the format sheet of IELTS Academic cites from the IELTS partners. When the candidate moves to an item that does not share it, the stimulus leaves and its recording stops, as any media does; when they return it is as they left it, and a recording that plays once goes on from where it stopped. A rubric block that is heard, such as directions, is kept alike.

*Alternative: the stimulus drawn anew at each return.* A recording that plays once would be heard as often as the candidate goes and comes back.

*Alternative: one item that holds forty questions.* The list could count them, by `data-questions`, and none could be flagged or reached by itself.

#### Highlights and notes belong to the attempt, in the candidate's browser

The player offers highlighting of the text of an item or a stimulus and a note on a highlight, kept with the attempt by the attempt controller beside the responses it holds. They are never sent to the kernel: they are not part of the response, and no one marks them. So they stay on the device: a device holds those of one attempt at a time, and drops them when the attempt ends or continues in another browser, so that the next candidate at a shared computer finds none; a candidate who moves to another computer leaves them behind, which the player says where notes are written.

Highlighting is open to every candidate (`specs/player/accessibility` "Supports not requested"). A note is a support of the PNP document, `note-taking-on-screen`, which the examination may offer to every candidate, so that a candidate who is not to take notes has none.

*Alternative: tools the host supplies, as it supplies a calculator (`specs/player/accessibility` "Tools are supplied by the host").* Every host would build the same two tools, and a candidate of the assessment platform would have none.

### LTI tool

#### The LTI tool is built on the public API

`provatia-lti` implements the protocol (OpenID Connect login, ID token validation, the client credentials grant, Deep Linking 2.0, the score service, key sets) with no knowledge of Provatia, on `jsonwebtoken`. `provatia-lti-tool` adds `provatia-kernel-client`, and stores registrations, nonces, and the mapping of resource links and users to deliveries, attempts, and line items.

The launch and the scores take the paths `docs/lti-tool.md` draws under "Launches" and "Scores". The score is published on the scale of the test's `SCORE` maximum, whatever maximum the line item has. A login's state reaches its launch through a cookie, or through the learning platform's postMessage storage when the login initiation offers it, since a learning platform such as Canvas frames the tool and a browser may refuse the cookies of a frame of another site (`specs/lti/messages` "Launch bound to its browser"). The picker is a page the tool renders, its fields and buttons HTML styled by the tokens. Publication claims the score it publishes and commits before it sends it, so no transaction spans a request to the learning platform. A delivery with adaptive sections needs CAT engine credentials an instructor lacks, so it is made through the API and chosen in the picker.

*Alternative: `openidconnect` for the message layer.* It validates an ID token. What LTI adds, its claims, Deep Linking, the score service, and the client assertion that asks for an access token, would still be written here, with `jsonwebtoken` to sign it.

#### A test that a person must mark cannot be chosen in the picker

Nobody can mark in the tool, so each score of a delivery created there of a test with an essay would wait for ever. The picker lists such a test, since the teacher who wrote it looks for it, and says why it cannot be chosen (`specs/lti/deep-linking` "Tests that a person must mark"). Whoever has a scorer of their own creates the delivery through the API and links it, and a machine that follows the event log can score what the picker creates. The kernel keeps beside each test who scores it, so that a page of the picker is one request.

*Alternative: a warning, and the choice left open.* Every use of it ends in a score that nobody can give.

*Alternative: the description of each test on the page.* Up to 100 requests, each of which reads the test and every item it pins.

#### A refused launch says who can mend it

What a page says follows the code with which the kernel refuses: a revoked credential and a suspended tenant concern the administrator, a closed or a deleted delivery the teacher, and only a kernel that does not answer is worth another launch (`specs/lti/launches` "Refusals say what to do next").

*Alternative: one sentence for every failure.* It would send a learner to the administrator over a kernel that restarts, or have them launch a closed assessment again and again.

#### A learner is asked before a further attempt

A learner opens a finished quiz to look at it. An attempt started by that look runs out empty, and its score replaces the one they earned. So a launch after a completed attempt starts none, and says what another would do (`specs/lti/launches` "Launch after a completed attempt" and "Score of a further attempt"). It answers with the page itself, whose two buttons post to one address, told apart by their names. The launch records the latest attempt before it asks, so that a second link's column of the gradebook receives its score whatever the learner chooses, and the choice names that attempt, whose row alone holds the subject claim: an erasure deletes both. The attempt that a choice started is kept with it, so a press repeated after that attempt has ended starts no other.

*Alternative: an attempt limit of 1 as the picker's default.* A teacher who allows three attempts would still have the second started by a look.

*Alternative: a redirect to the page of the choice, as the picker has one.* Its address would stand in the history of a shared computer, and show the answers to whoever opens it within the 10 minutes. As it is, a page loaded again refuses the launch, as that of the player does.

#### A learning platform that does not answer is held as a whole

Scores are published beside the reads of the event log, a bounded number at once, so a backlog keeps the tool from no event, and from no erasure. A failure every score would meet holds them all for one wait, kept in the tool's database so that its instances share it: no answer, no access token, and a refused API credential concern every score, while an answer of the score service may concern one line item, which is retried alone (`specs/lti/score-publication` "Learning platform held as a whole"). Scores published together read the delivery and the test once.

*Alternative: hold the scores together after any failure.* An assessment deleted in the learning platform, answered with 500, would stop every other score.

### Assessment platform

#### A request that changes both services asks the kernel first

The assessment platform holds what the kernel leaves to its clients: admission, personal data, and staff. Of what the kernel holds it keeps copies alone: of a test version, which never changes, the outline and the identifiers of its items; of an attempt, its times and breaks, and the title and number of each item to mark; of a result, the numeric test outcomes and those that await a score, so that a rank is computed without the kernel, and what a score report shows, so that a report stays as issued. Content, responses, and results are read from the kernel when needed. Whatever of the kernel an examination needs is reached through it, so an institution needs no second client (`specs/platform/organisations` "Built on the public API").

Some requests change both: a start starts an attempt, a publication creates a delivery, a release revokes tokens and may change a review policy, a mark or a correction supplies scores, an erasure removes a candidate. No transaction spans the two. Each asks the kernel first and commits its own change after the answer, and what it asks is something a repeat does not double:

| Request to the kernel | A repeat |
|---|---|
| Starting an attempt | Returns the open one (`specs/kernel/attempts` "Starting an attempt") |
| Creating a delivery | Carries an idempotency key derived from the examination and a digest, keyed by the sealing key, of what the delivery is made from, so a draft changed after a failed publication makes another delivery; the queue deletes the one no examination names once the kernel's idempotency window is over |
| Scores that marks and corrections give | Each request, of up to 100 outcomes, carries a key derived from the scores and from when the response was last marked or corrected, and sends only those the result does not hold |
| Any other that creates or acts | Carries a key derived from the idempotency key of the request served, or from the work it belongs to, such as an erasure or a preview |

An erasure, a close, a change of `ends_at`, the deletion of an examination, a mark, and a correction are stored with who asked before the kernel is asked, so the queue completes or drops one whose answer was lost (`specs/platform/api-conventions` "Kernel failures"). A score from elsewhere is stored first too, since the entry holds it whether or not there is a result yet (decision "A score from elsewhere is held with the entry"). The assessment platform follows each organisation's tenant's event log from a stored position, and applies a page of events in the transaction that advances it (`specs/platform/operations` "Following the kernel").

*Alternative: a kernel extension loaded as a module.* It could reach past the API.

#### Work that no request triggers is a queue of the organisation

Work that no request triggers, such as ending admission at `closes_at`, closing, removing previews, completing an erasure, or deleting expired records, is a row of `queued_work` for each organisation and kind, claimed with a lease, so two instances close an examination once. The transaction that creates work queues its kind, due when the work is, and the worker deletes the row when none is left; the row of expired records stays, due when the first record expires, so an organisation without work costs one run in 90 days, and an idle instance's statements do not grow with its organisations. A worker looks every 15 seconds, a time chosen, and takes two rows of any kind at once, and a third that is a close, a change of an end, an intervention, or a rank, so none of these four waits for long work such as cohort scores, whoever's it is (`specs/platform/examinations` "Closes beside long work"). Of one organisation it takes at most one of the four and one of the rest, so one organisation's thousands of erasures leave room for every other.

A run goes on past a resource on which the kernel refuses the work, or fails (`specs/platform/operations` "Work due on one resource"), and ends at a failure that every other would meet, such as a kernel that does not answer. One examination whose close is refused would otherwise keep the others of its organisation open.

*Alternative: a worker that scans every organisation at an interval.* Its work would grow with the organisations of an installation, busy or not.

*Alternative: a row for each resource.* The failure of one would hold up no other. An organisation's thousands of erasures would be as many rows, each claimed and deleted, beside the erasures themselves.

*Alternative: one of the two places kept for closes.* Cohort scores and score reports, each promised within 60 seconds, would then be made for one organisation at a time on an instance.

#### Events and audit records are two tables of rows that nothing changes

Both (`specs/platform/events`, `specs/platform/audit`) are append-only rows, written in the transaction of their change; a refused request's audit record is written in a transaction of its own. They are two tables because they answer two readers: an event tells a client that a state changed, and an audit record tells an administrator who asked for what, a refusal and a sign-in included. Neither holds a name or a secret. Both name people by identifier, which makes them personal data ([Data protection](../../../../docs/data-protection.md#what-is-kept)); an erasure leaves them, and leaves nothing that says whose identifier it was. A staff member's name and address stand in their own row alone, so removing both leaves every record as it was; the row stays, because signatures refer to it, and because an administrator still finds under it what the former staff member did. The signature of a report holds the name its signer had, because the report shows who vouched for the examination. A client reads events as often as it chooses; no read waits for the next one, since no screen needs it.

*Alternative: one table for events and audit records.* Every client with `events:read` would read who signed in and what was refused.

*Alternative: delete the row of a staff member who left.* The signatures that refer to it would go with it, and nobody could tell the identifier of a former staff member in a mark from a wrong one.

#### Staff sign in with a password and a time-based one-time password

What `specs/platform/sign-in` requires rests on these:

| Rule | Value | Source |
|---|---|---|
| Hashing | Argon2id, 19 MiB, 2 iterations, parallelism 1 | OWASP Password Storage Cheat Sheet, "Introduction" |
| Length | 15 to 128 code points, no composition rule | OWASP ASVS 5.0.0, 6.2.1, which strongly recommends 15. NIST SP 800-63B-4, section 3.1.1.2, asks 15 of a password used alone and 8 of one beside a second step |
| Blocklist | A committed list, and what is made of nothing but the names of the product, the organisation, and the staff member, or their email address | The same section, which names "the name of the service, the username, and derivatives thereof", and compares the entire password, not words it holds |
| One-time password | TOTP, HMAC-SHA-1, 6 digits, 30-second step, 160-bit secret; the current step and the one before; each code once | RFC 6238, sections 4.1 and 5.2; RFC 4226, section 4 |
| Failed sign-ins | Counted for each device cookie, and once for browsers without one; 15 minutes' refusal after 10 in a row, and until a reset after 100 | NIST SP 800-63B-4, section 3.2.2, bounds it at 100; 10 and 15 minutes are chosen. OWASP, "Slow Down Online Guessing Attacks with Device Cookies": nobody locks a staff member out of their own browser |
| Device cookie | Issued at each sign-in and at an invitation or reset link, valid 90 days; a browser holds those of the 10 staff members who signed in there last | The same page; both numbers are chosen |
| Staff session | Ends after 1 hour without a request and after 12 in all; the last request is written at most once a minute | NIST SP 800-63B-4, section 2, AAL2: at most 1 hour inactive and 24 in all; 12 is one working day |
| Confirmation | Password and code within the last 10 minutes, before a change of who signs in | OWASP ASVS 5.0.0, 7.5.1 and 7.5.2, which state no time, nor does NIST SP 800-63B-4; 10 minutes are chosen: long enough to add ten colleagues, shorter than the hour of an unattended session |
| Cookie | `__Host-`, `Secure`, `HttpOnly`, `SameSite=Strict`, `Path=/` | OWASP Session Management Cheat Sheet |
| Invitation and reset links | Once, for 72 and 24 hours | Chosen: a link issued on a Friday is used on the Monday |

A sign-in that is not accepted is answered alike for every reason, hashes a password for an unknown address too, and comes no sooner than half a second after the request, so neither its words nor its time show who is a staff member. A change under a staff session is refused unless its `Origin` is the assessment platform's own, which holds where a browser ignores `SameSite`.

The code that completes an enrolment signs in. The staff member has just set the password and given a code, which is all that a sign-in asks for, and each code is accepted once, so that a sign-in right after would refuse the one still shown and let them wait for the next. Whoever held the link could sign in before as well, with the password and the key they had set.

*Alternative: ask for a sign-in after each enrolment.* A staff session would begin in one way alone; the first thing that a new organisation meets would be a refusal.

*Alternative: sign-in through an institution's identity provider alone.* No password stored; an institution without one could not sign in.

*Alternative: email for invitations and resets.* An installation would need a mail server; an administrator hands a link on as the operator hands the first one to the administrator.

#### No name or reference starts as a formula does

Two files hold names beside generated values as comma-separated values: the results of an examination, and the invitation links of an import of staff members. OWASP's ["CSV Injection"](https://owasp.org/www-community/attacks/CSV_Injection) lists the leading characters a spreadsheet reads as a formula and states that no escaping is safe for every program. So those characters are refused at the start of a name, a reference, a group, or a room where they enter (`specs/platform/candidates` "Names and references are not formulas"), and a text outcome that starts with one is written in the JSON binding of QTI values (`specs/platform/results` "Exported outcomes are not formulas").

*Alternative: a quote before a formula's first character on export.* The prefix becomes data for a program that imports the file, and Excel can remove it on a save.

#### An import gives nobody another's name unasked

An organisation that numbers the candidates of each year from 001 imports this year's list over last year's. Were the names taken, last year's results would stand under this year's names, and every signed report would be withdrawn and issued again to somebody else. So a row that names another person is refused, as a row of the staff's list is, and a request that replaces names is answered with each name before, and with the reports it withdraws. The staff interface asks for that answer first, by a preview that is taken back, and shows both before its reader ticks that they are the same people.

*Alternative: the names taken, and told of afterwards.* What was withdrawn and issued to another person has been read by then.

#### A copy of a person's data is one file of one request

A candidate may ask the organisation for what it holds about them. In Indonesia it owes them the copy, with the trail of what was done to their data, within 3 × 24 hours of the request ([Law 27 of 2022](https://jdih.komdigi.go.id/produk_hukum/view/id/832/t/undang-undang-nomor-27-tahun-2022), articles 7 and 32). So the screen of the candidate saves it: an archive of what the API gives of that person part by part, and of the files they uploaded. The request needs every scope that reads a part, so it shows nobody more than they could read before, and the audit trail records it. Results that await their release are left out and named, since the copy would tell them before the examination does; where no release follows, the close ends the wait. Of the photo it says that one is held, since the organisation has the original.

*Alternative: a script in the guide that gathers the parts.* It needs a terminal and a credential with every scope, which whoever receives the request seldom has, and a kind of data added later is missing from it until somebody thinks of it.

### Questions and tests

#### The QTI document is the question

```mermaid
flowchart LR
  editor["Editor"] -- "question, as JSON" --> platform["Assessment platform"]
  platform -- "writes and reads QTI" --> model["provatia-qti"]
  platform -- "item, stimulus, asset" --> kernel["Kernel"]
  kernel --> version[("Immutable version")]
  editor -- "preview" --> platform
  version --> player["Player"]
```

An organisation that has no QTI content holds its first examination too: its teachers write questions in the staff interface. The assessment platform turns a question into a QTI document, stores it in the kernel, and reads the question back from the document. It keeps nothing beside it, so an exported, imported, or replaced item cannot disagree with its question. The texts of a question travel as the markup QTI admits, which the library validates; everything else is plain members.

"Question" is a word of this product's staff, so the question, its rules, and its conversion both ways are in `crates/provatia-authoring`, and `provatia-qti` holds no client's simplification of QTI. The editor is a screen of the item bank, in `packages/staff-interface/src/screens/item-bank/question/`, since no other package shows it.

*Alternative: a question stored beside the document, as the assembly of a test is.* An assembly holds what a test cannot say, such as which items follow their latest version. A question holds nothing its document does not, so the copy would be a second truth, and an imported item would have none.

*Alternative: the browser writes QTI.* The rules of the format would live in TypeScript as well as in Rust, and every other client of the API would need them.

#### A question leads to the examinations it was given in, and not to those of its tests

A test that takes a corrected question holds the correction from its next version on, while the examinations held with the version before still score by the old key. So the page of a question lists examinations by what each delivers: the kernel finds the deliveries whose test version pins the question, whichever test and version that is, with the version that scores each, and the assessment platform names their examinations. The tests and the sets stand apart, as what the next examination takes the question from.

A test takes from a question set what the set's latest version holds, so to change the test before the set gives it the wrong question again. The kernel says through which sections a test holds an item, and the interface offers the set first.

*Alternative: list the examinations of each test that holds the question now.* Whoever saves the corrected question in the test first, as the page asked, would then find no examination to rescore, and a question exchanged for another would name none it was given in.

*Alternative: let a change of a test reach into its sets.* A set is shared, so the change of one test would change what the next test takes.

#### Each question has a root of its own

A question is stored in a root made for it, and a question about a passage in the passage's, since a reference resolves within a root. The path of a question, a passage, and a file inserted begins with a generated identifier, and that of the module a spoken question loads is named by a digest of the module, so an export of many roots finds no two different files at one path, also once a release changes the module. Later versions and pictures go to the same root. The keys of the kernel's requests are derived from the author's, so a repeat finishes what a failure left. The root of a question given up after a picture was inserted holds no content, and the kernel's collection deletes it (`specs/kernel/content-repository` "Roots without content").

*Alternative: a package of one question for each save.* It copies every picture and sound at every save.

*Alternative: one root for the organisation.* Every question would share one name space of files, and none of them would be deleted while one question is left.

#### A save is a version, and there are no drafts on the server

What is unsent stays in the author's browser, as for an assembled test: a new question outlives the browser, and a change of a saved one is held by its page. The browser keeps one draft of a screen for all its tabs, which no tab but the one that wrote it overwrites or deletes, and asks before another tab that holds one is closed; the test of a template, whose sections are screens of their own, is one draft of all tabs (`specs/platform/staff-interface/actions` "Drafts of two tabs"). A saved question has passed every check and can be used. Two authors who change one question make two versions, and the second is told. The browser thus holds the right answer of an unsent question; it is deleted at the sign-out and at another's sign-in, and `docs/threat-model.md` says so.

*Alternative: drafts in the assessment platform, with the states "draft" and "ready".* They need a table, a lock or a merge, a rule for who sees them, and their removal, to save an author from one thing: continuing on another computer. The picker would have to hide what is not ready; here nothing unready is in it.

#### An item is changed here when nothing would be lost

An item is read as a question, written back, and the two models are compared. Where they are equal, the editor opens it, whoever wrote it. Where they differ, the assessment platform refuses and names what stands in the way, and the page of the item says so in plain words. Identifiers of options are part of the question as read, so a corrected question scores the responses given to an earlier version. `programmes/coverage-matrix.md` counts, with weights of item response theory left aside, the items of each reference simulation that are read so, and names what stands in the way of the others.

*Alternative: open what can be opened, and keep the rest aside.* An author would change a text whose style sheet or template rule they cannot see, and learn of it from a candidate.

*Alternative: change an item that holds weights of item response theory, and keep them.* They were measured for the item as candidates were given it. After a change of its words they would be false, and nobody would see it in the scores, so the refusal says that the item holds weights measured for it.

*Alternative: mark the items written here, and open those alone.* An organisation that arrives with a package of plain choice items could correct none of them.

#### Whoever writes questions uses them, and no second person approves

Whoever holds `content:write` writes and uses a question; there is no scope for reviewing. The audit trail names who wrote each version, and `docs/threat-model.md` "Content of the item bank" lists what a question could carry or give away, with what answers it.

*Alternative: a second person approves before a question can be used.* A school of one author could hold no examination, and no demand of a simulated programme asks for it. Its smallest form would be one fact on a version, "checked by", shown in the picker and warned of at the publication; nothing here stands in its way.

#### A question is accessible when it is saved

Of [ATAG 2.0](https://www.w3.org/TR/ATAG20/) the editor takes what makes an author's work accessible: descriptions are asked for where the picture or the sound is inserted (B.2.3), saving checks them (B.3.1), and the refusal says how to mend them (B.3.2). A picture that only decorates, a sound that tests listening, and a video in which nothing is said are the three ways past, and each is stated by the author. The editor itself meets WCAG 2.2 level AA as every screen does.

*Alternative: warn, and save.* The question would be in a test before anyone returned to it.

#### A new question asks three things

The author is a teacher with questions in a document, who has never heard of QTI.

| Asked | Has a default, shown | Behind its name, with its value | Never asked |
|---|---|---|---|
| Text, options, the right one | Kind: one right answer. Points: 1. Topic: none | Explanation: none. Instructions: none. Look: the usual. Wrong answers: cost nothing. Language: that of the last question saved while the page is open, at first the interface's | Title, identifier, version, whether a sound may be repeated until one is inserted |

The title is the first words of the text, which is also what an author looks for in a list. "Multiple choice, one answer" is the kind of most questions of the reference simulations (`programmes/coverage-matrix.md` "Written or imported"). The words of the format appear on no screen; the screens say "question" for an item and "passage" for a stimulus, which the glossary records.

*Alternative: a first screen that asks for the kind.* It puts a decision before the text, for the minority of questions that need it, and the kind can be changed on the page with nothing lost.

#### Six kinds of question come first, and the others stand behind one step

The six plain kinds are multiple choice with one answer, multiple choice with several, statements, a typed answer, an essay, and a spoken answer. Nearly all questions of the reference simulations are of these, as `programmes/coverage-matrix.md` "Written or imported" counts them.

```mermaid
flowchart LR
  kinds["Kind of question"] --> six["Six plain kinds"]
  kinds --> more["More kinds"]
  more --> pairs["Matching pairs"]
  more --> text["Places in a text"]
  more --> picture["Places on a picture"]
  more --> parts["Question in parts"]
  text --> gaps["Gaps in a text"]
  text --> words["Marking words"]
  text --> help["Help with words, of every kind"]
  picture --> places["Choosing a place on a picture"]
  picture --> labels["Placing labels on a picture"]
```

| Name on the screen | API | QTI |
|---|---|---|
| Matching pairs | `statements`, shown as pairs | match |
| Gaps in a text, each with a list, from one bank, or typed | `gaps` | inline choice, gap match, text entry |
| Marking words | `words` | hot text |
| Choosing a place on a picture | `places` | hotspot |
| Placing labels on a picture | `labels` | graphic gap match |
| A question in parts | `parts` | Several of the above |

*Alternative: twelve kinds in one list.* Few questions of the reference simulations are of those behind the step.

#### Gaps, marked words, and words with help are places in a text

An author selects words, presses one button, and the place is in a list below the text, where the kind asks what it needs. In the request the place is a `span` with an `id`, and its answers name that `id`; the assessment platform puts the interaction there.

Dashes for missing characters are one choice for all gaps of a question, since a text has many, and the editor counts them from the first right answer of each, until which changes it keeps the number that was saved. In the API each gap states its number, as `width`, so that a second accepted answer may be of another length. An imported item in which some gaps have dashes and others none is not changed here (decision "An item is changed here when nothing would be lost").

What helps with a word stands in its row below the text, closed at first: the explanation, the translations, and the video of a sign language. A sign language is chosen by its own name among those of the [IANA registry](https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry), whose code the question holds. The interface has the names itself, since browsers have none for nearly all of them.

*Alternative: brackets typed in the text, as "[[are]]".* Quick for whoever knows it, and a second syntax to teach, escape, and explain when it is wrong.

*Alternative: a choice of dashes in each gap.* An author would tick twenty for one text.

*Alternative: a screen of its own for each word with help.* The author would leave the text to write three words, and the unsent question would need a second address.

*Alternative: a sign language chosen by its country.* Canada, Belgium, and Switzerland have several, and the American one serves more than one country.

#### A place on a picture is drawn, or set with the keys and in numbers

A place is drawn, or added with a button in the middle of the picture. A focused place moves by 1% of the picture with the arrow keys and grows with Shift and them, and four fields hold its numbers, so nothing needs a drag ([WCAG 2.2, 2.5.7](https://www.w3.org/TR/WCAG22/#dragging-movements)). Its name is required, since it is all a candidate with a screen reader has. The editor draws rectangles and circles; an outline of an imported question is moved and named, and its corners stay.

*Alternative: a drawing library.* It brings layers, colours, and turning, of which a place has none.

#### The parts of a question are scored without a marker

In the editor each part gives points of its own at first, as in the API; that all are right together is a choice behind the row "Points are for".

*Alternative: essays as parts.* The item's score would be a sum of what is known at once and what a marker gives later, for which item processing does not run again; a passage with two questions says the same.

#### What has no button is kept

QTI's HTML subset and shared classes are far more than a teacher asks for. The editor has buttons for what `specs/platform/questions` "Texts of a question" names first. Anything else of the subset stands in the text as one piece, drawn as candidates see it, that can be moved or deleted and is saved as it came; the settings of the shared vocabulary that the look of a question does not name are kept in the same way. So the API writes all of it, an imported text survives a corrected word, and the toolbar stays small.

*Alternative: a button for each element and class.* The text editor of a word processor, for markup no programme uses.

*Alternative: the source of the text behind a button.* It would put QTI on the screen.

#### Many questions are pasted

Teachers have their questions in documents, nearly always numbered, with lettered options and an answer line, an established form ([Aiken](https://docs.moodle.org/en/Aiken_format)), or in a spreadsheet, whose cells arrive as rows of text. The page reads both in the browser, shows what it read, and saves each question by the operation for one, with a key of its own, so that an interruption repeats nothing (`specs/platform/staff-interface/questions` "Pasted questions" and those after it).

*Alternative: a template to fill and upload.* It moves the work into a file whose headings must not be changed, and shows errors by row number.

*Alternative: an operation for many questions.* It needs an answer for a part that succeeded, and saves requests that no one waits for.

What a reading gets wrong must show, since a wrong key reads as a right one, and a question that has lost its picture as whole:

| Choice | Not taken |
|---|---|
| The line of an answer begins with a word that names it | Any last line that ends in a letter: an option may end so, "vitamin C" |
| Letters that a comma or "and" joins are right together, `Answer: A, C`, as documents write a key of several answers | "A or C", "A/C", and "A C" too: either may count, or the line may come from an answer sheet, so the page asks |
| Keys at the end of a document are matched by the number of their question | By their order, which would serve questions without numbers: one question that was not read would give each after it the key of another, and nothing on the page would show it |
| The points of each option stand on the answer line, `A5 B4 C3 D2 E1` | In parentheses behind each option: such a number could be a part of its text |
| A question without options is an essay where it has a model answer or an explanation, and the model answer is its guide for markers | Every question without options: each heading, and each question whose options were not read, would be saved as something to write. The model answer as the explanation, which candidates read: what a teacher writes for whoever marks is not always meant for them |
| A picture is a mark with its number in the text, `[picture 1]`, which its author moves and deletes as a word | A field that shows the pictures: it would hold the lists of the document too, whose numbers and letters are no text in the HTML of every program, and the page reads questions by these |
| What was left out of a question stays in a list until its author has opened the question or put it aside | A notice as it is saved: only the author knows whether the question needs its picture |
| Each question is a row, which opens it as candidates will see it, drawn by the player's item renderer | A preview attempt for each: it would store an item for every question that is looked at. Every question open: the few that lack something would be lost among the others |

#### A question that will not work is imported, and its author is told

QTI lets a key name an option that the question does not have, and lets an item declare a calculator or a document that its candidates may use. On the first nobody scores. The player leaves the materials of the second to the page that hosts it, and the candidate interface shows none, so that a question asks to read a table no candidate has. No result shows either. The kernel reads both from the document when it stores a version and keeps them beside it, so that the answer of an import says them of each item, and its repeat says the same.

"Nobody can score" is said only where the document proves it: a standard template scores the item, and no option is worth a point, or the template asks for a correct response that the kernel refuses from a candidate, since it names no option, pairs two the wrong way round, or holds more answers than `max-choices` or `max-associations` allows. Any other wrong key is told as what it is, since a question of two gaps with one wrong key still gives points for the other. An entry of a mapping that takes points away for an option that is gone harms nobody, and is not told. Nor is a key of fewer answers than `min-choices`: a test decides whether that binds a candidate, by `validate-responses`. An item whose template asks for a correct response that it does not have at all is refused by the import ("Correct response of the match_correct template" of `specs/qti/content-model`).

*Alternative: refuse the package.* QTI calls such a document valid, the package may come whole from elsewhere, and the rest of it is wanted.

*Alternative: the platform asks for the description of each imported item.* It is a request for each of some hundreds, and again when the import is repeated.

*Alternative for the materials: a calculator and a viewer of documents in the candidate interface.* None of the testing programmes Provatia simulates asks for either.

#### Questions are found by words, by kind, by topic, and by use

| Need, at hundreds of questions | Decision |
|---|---|
| By words | The kernel's search of titles |
| By kind, newest first | The kernel states the interactions of the latest version of an item, computed when it is stored and kept with its title, by the names of their elements; a client would otherwise read every document to list one page |
| Where it is used | Read from the pins of tests, and from the paths that the latest versions of items and section documents name, which the kernel keeps in a table of its own |
| By subject | One topic on a question |

A topic is one text on the item, beside its versions, since it says where a question is filed and changes nothing a candidate sees. QTI has no place for it in an item; its packages do, in the metadata of a resource, where a classification of the purpose `discipline` names a topic. So the kernel holds it, and an exported question keeps it. The topics that items have are a table, so that listing them reads no item; the last item to lose a topic takes it out of the table.

QTI's metadata of a question is computed from the item when a package is written, as the kernel computes its description, and an author is asked for none: every element is true or false of the document.

*Alternative: topics in a table of the assessment platform.* No work for the kernel, and a topic that is lost with every export and cannot narrow the kernel's pages.

*Alternative: several keywords.* They find as well, and scores cannot be summed over them (decision "Scores by topic and the pass mark are outcomes of the test").

#### A preview is a preview attempt of the kernel

A preview creates a delivery, for an item a test of that one item in a root created with that version, starts a preview attempt, and hands the player a candidate session token, so an author sees exactly what a candidate will. A question that is not saved is stored as an item under a name of the preview, and removed with it. The assessment platform records what it created, and deletes it when the preview ends or by the queue within a day (`specs/platform/item-bank` "Previews are removed").

*Alternative: render an item in the browser from its XML, or a question as it is typed.* Nothing to remove; the runtime does not run in the browser, and a second renderer would show something else than the candidate's view.

#### An assembly offers what a test of one's own needs

An assembly holds the sections of a test of one's own, each with its time, selection, rules, and least score, and declares a score for each as the sum of its items, named by its identifier. Its form shows a title, a time, and questions, and the rest behind a row that says what holds. A test part is written for each run of sections that candidates move through together, so an author meets it as one question of a section: whether candidates can go back to the one before. Navigation and the moment of the explanations are the test's.

What only a testing programme asked for is not in an assembly, since its template brings it: tables from points to scores, the time of one question, and the least time of a part or a section. A test that needs one of them in another form is a package, since an assembly that wrote expressions would ask its author to know QTI. An assembly is kept beside the test it produced, so revising one returns what the author entered.

*Alternative: an editor of outcome processing.* Authors would write QTI's expressions, where sums and least scores serve a class test, and a template or a package the rest.

*Alternative: tables of scores in an assembly.* The programmes that convert points have their tables in their templates, and an author who shortens such a test would have to invent another.

#### A question set is a section that several tests hold

A question set is a section with a life of its own, which several tests hold and which is corrected once. The kernel places it in the root of an assembled test as it places an item.

*Alternative: every section of an assembled test as a document of its own.* Exports would hold section references, and nobody could use a section twice: the feature for the certificate and not for the author.

#### The rules for answering are QTI's item session control, in sentences

The rules for answering of a test part and a section are QTI's item session control, with QTI's defaults, in sentences. `rules` of a test part hold them all, and `rules` of a section what it states otherwise. The API takes all seven at both, since the certification guide counts "Only features fully supported" and describes S-1 by the seven (Appendix A); the form asks for the three that an author has a use for, by section (`specs/platform/staff-interface/tests` "Rules of a test in plain words"). A question set brings no rules, so those that candidates move through together have one answer, which their test part states. Explanations and solutions may be shown unless a rule says no, so that the examination decides.

Three of them hold nobody in a test part that submits its answers together, so they are refused there, with the reason. The QTI 3.0.1 information model says of such a part, in section 2.8.2, "By definition the candidate can take one and only one attempt at each item", and of `allow-skipping` and `validate-responses`, in sections 7.19.6 and 7.19.7, that the value "is only applicable when the item is in a" test part "with individual submission mode".

*Alternative: all seven in the form.* An author would read four more to leave each as it is.

#### A test is scored in points or out of 100

A school gives a score out of 100 and passes at a number such as 75, whatever the points of its questions come to. An assembly therefore states whether `SCORE` is the points or out of 100, and results, ranks, reports, and exports read it as any other. Outcome processing writes it as

```xml
<qti-max>
  <qti-base-value base-type="float">0</qti-base-value>
  <qti-round-to rounding-mode="decimalPlaces" figures="2">
    <qti-divide>
      <qti-product>
        <qti-base-value base-type="float">100</qti-base-value>
        <qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum>
      </qti-product>
      <qti-sum><qti-outcome-maximum outcome-identifier="SCORE"/></qti-sum>
    </qti-divide>
  </qti-round-to>
</qti-max>
```

The maximum is that of every question selected for the candidate, whether they reached it or not: `qti-outcome-maximum` counts the items selected, so 5 right answers of 35 are 14.29 when the time ends there, and a selection of unequal questions is fair to each candidate. An essay counts with its maximum and no points until it is marked, so the score before the mark is too low, and the result says that it may still change. The product comes before the division, which leaves one rounding, and the score is read as it is compared: 74.5 rounded to a whole number would pass at 75. Sections and topics stay points, since shares of unequal sections do not add up to the total.

In points, a selection of unequal questions ranks two candidates by what each was given. The author, and whoever publishes the examination, are therefore told from how many to how many points the papers are worth, and are offered the score out of 100 beside it. A test in points stays allowed, as the owners of testing programmes state their scores so.

*Alternative: a share in percent beside the points when a result is read.* The pass mark, the rank, the report, and the export would each have to choose between two numbers.

*Alternative: refuse a selection of unequal questions in a test in points.* It would refuse the practice test of a programme that scores in points, whose sections draw from a pool of questions, where the difference harms nobody.

#### Scores by topic and the pass mark are outcomes of the test

Where candidates read the scores by topic, each item reference of an assembled test names its topic by a QTI `category`, and outcome processing sums `testVariables` with `include-category`. Candidates read these outcomes as they read a section's. Items without a topic are summed in one more, by `exclude-category`, so that these scores add up to the total. The pass mark is a boolean test outcome `PASS`, as the reference simulation of SKD CPNS declares it, which candidates' pages show as "Yes" or "No".

Beside the total, candidates read the sections or the topics, by one choice of the author: both divide the same points, and each score has a name already, the title of its section or its topic. Of a test with a pass mark the author may show none of these scores, and only whether the candidate passed (`specs/platform/test-assembly` "Scores shown to candidates").

*Alternative: sums made by the assessment platform when a result is read.* A second place where scores are computed, which exports, reports, and rescoring would each have to call.

*Alternative: a pass mark as a setting of the examination.* It could change after candidates have read their results, and an exported test would have lost it.

#### A programme's form comes from a template

A template holds the QTI document of a reference simulation's test, or of those of its parts that candidates take together, without its questions and without sections that do not count, such as a survey. A test made from it is that document with the references of each section replaced; it keeps its parts, times, rules, and outcome processing (`specs/platform/test-templates`). It serves every programme, since in no template does the scoring name a single question: it sums `SCORE` by section. A section therefore asks for the points its document counts on, in any number of questions, and only where a reference carries a weight or a time of its own does it ask for one question to a place. The questions stand in a root of the test's own, as those of an assembled test do.

| Choice | Reason |
|---|---|
| A question set holds a section that is not yet full | It has versions, colleagues open it, and it exists. Decision "A save is a version, and there are no drafts on the server" refuses a draft on the server |
| A template is part of the release | Its scoring is checked with the programme's scripts; one that an organisation changed would have no such check |
| The page of instructions of a template is one item of the item bank, which nobody writes | All it says is fixed by the template. Its QTI identifier follows from its text, so that the next test finds it, and a release that words it otherwise stores another |
| A question has no time that rests on the recording of the reference simulation | It would close a longer recording of the author's before its end, and hold a candidate in a question after a shorter one |
| No sample is in a template | Two imports of one package become versions of one test, and a sample could reach a candidate |
| Other points are refused | The maxima, the tables, the pass marks, and the routes are written for these points |
| What one answer gives is compared by its worst and its best, not by each rule of scoring | One range says all three ways in which the programmes score: 0 to 5 for one right option, -1 to 4 where a wrong one costs, 1 to 5 where each option gives points of its own. The normal minimum of `SCORE` says none of it for certain: an unanswered question of TKP gives 0, and options that cost a point each may still never bring a question below 0 |
| A question whose rules do not show what an answer gives is taken, and the page says so | It may well score as the section does, and refusing it would keep out packages that are right |
| One score for an answer that the reference simulation scores by traits | A question written here has one score, and the rule that content or form of 0 leaves the other traits uncounted names each question in the package's scoring |
| A cohort score `standardised` in the place of an ability | A question written here has no parameters of item response theory |
| The platform gives an examination the cohort scores of its test's template | They name what the test holds, which a coordinator may not read, and without them the examination cannot be published |
| "Exchange questions" for an imported test | It is the same operation, for one place |

The item bank describes an imported test the same way, its parts and sections with their limits and counts, so that a staff member compares a package with the programme's format before publishing it.

*Alternative: an assembly that states everything the programmes need.* Ten things would join it, from routing and weights to levels and an earlier stage's score, and every author would meet them in the form of a class test.

#### The editor and the assembly write what the Advanced level requires

The [QTI 3 Conformance Certification Guide](https://www.imsglobal.org/spec/qti/v3p0/conf), Final Release 2.0 of 2023-06-01, names in section 3.1 and Appendix A what a product that authors has to create or change:

| Written by | Features |
|---|---|
| Question | Q-2, Q-5, Q-13, and Q-20; Q-6, Q-11, and Q-12 as places in a text; Q-8 and Q-10 as places on a picture; I-0, I-1, I-2, I-7, I-8, I-9a, I-9b, I-11, I-14, I-17, I-18, I-19, I-20, A-1, A-13b, and A-15 |
| Passage | I-4 and P-11 |
| Assembly | T-1, T-2, T-4, T-5, T-7, T-9, T-12, T-13, S-0, S-1, S-3, S-4, S-5, and S-7 |
| Question set | S-9 |
| Export | P-1, P-4, and P-7 |

Q-15, order, is elective: of the simulated programmes PTE Academic alone asks for it, in two questions, which are imported, and pairs whose matches are the places 1 to n ask the same. T-14, A-30a, and A-42a are of delivery alone. The row of section 3.1.5 that names "S-2 Item Session Control in Sections" is read as S-1, as interpretation INT-024 reads it. Section time limits, Appendix A's S-2, are written either way. A test of the assessment platform writes content through the API alone and holds the features that the kernel's inventory finds in it against this list.

The guide can be read in two ways. Its section 3.1.1 says that "Advanced systems need to support the required and optional elements and attributes for interactions", less templates, feedback, and shuffling. Its section 2.2 asks of a product that authors that it create or modify "content that aligns with QTI features, which could include any of the required features of the certification levels". The second is taken as the measure of the editor. A question does not state these attributes:

| Attribute | Of |
|---|---|
| `base`, `format`, `pattern-mask`, `placeholder-text`, `string-identifier` | Text entry and extended text |
| `expected-length`, `max-strings`, `min-strings` | Extended text |
| `min-associations` | Gap match and graphic gap match |
| `match-group`, `match-min` | A word or a picture put in a gap, a place on a picture, a statement, and a column; `match-group` of a gap too |
| `min-choices`, `required` | Inline choice; `required` of a gap too |
| `left`, `object-label`, `top` | A picture put in a gap |
| `orientation` | Choice, whose options a class of the shared vocabulary puts in columns |
| The classes and `data-` attributes of the shared vocabulary, such as `data-prompt` | A list and a field in a text |

An item in which one of them says something is imported, previewed, and delivered as it is, and is not opened as a question. An assessor who holds the editor to section 3.1.1 finds these missing.

*Alternative: a member for each of them.* Every author would meet it, and no demand of a testing programme needs one. The dashes that stand for the missing letters of a word are a setting of a question's gaps.

*Alternative: write what the simulated programmes use, and no more.* None of them uses a place on a picture; an author who needs one would have to learn QTI, and the certificate of the Advanced level could not be applied for.

### Examinations

#### An examination is one delivery

Publishing creates the delivery, so a test the kernel will not deliver is refused before any code is printed. The attempt limit, the entries, and the times that govern admission stay in the assessment platform. An examination states `closes_at`, which ends admission, and `ends_at`, the delivery's, which ends every attempt; time a PNP document adds or an invigilator grants runs past `closes_at`, so an accommodation is never cut by the window. The assessment platform never acts on `ends_at` by its own clock: it closes the examination when the kernel's log reports the delivery closed, and terminates no attempt then, so a clock ahead of the kernel's ends nothing early. A test with adaptive sections is published with its CAT engine credentials, which pass to the kernel and are kept nowhere else. The context that the examination gives its attempts stays changeable until the close, since each start reads it; that of an entry, with its additional time, until its attempt starts, after which a change would reach nobody. An author tries the values in a preview.

*Alternative: one time, `closes_at`, that ends every attempt.* A candidate given 15 more minutes would be stopped at the window's end with the time unused.

#### Subjects are test parts, chosen by the entry's context

A test of several subjects holds a test part for each, with a precondition on a context variable; an entry carries its own context values beside the examination's, so that a candidate who chose Physics and Biology meets those two parts under one access code. QTI expresses it, and the package stays portable. The staff interface shows such a part by its title, as a box to tick, where its precondition asks only whether the variable holds the part's identifier (`specs/qti/content-inspection` "Parts a candidate chooses"), as that of every reference simulation does. A context value of any other use is given through the API.

*Alternative: an examination for each subject.* A candidate would hold an access code per subject, and their results would be apart.

#### Admission is one gate, and the candidate starts the attempt

```mermaid
sequenceDiagram
  participant C as Candidate's browser
  participant P as Assessment platform
  participant I as Invigilator or proctoring service
  participant K as Kernel
  C->>P: Access code
  P-->>C: Entry token, and the entry waits
  C->>P: Entry state, with a wait
  I->>P: Admit the entry
  P-->>C: Admitted: the start page
  C->>P: Start, with the entry token
  P->>K: Start the attempt, with the PNP document
  P-->>C: The kernel's address, the attempt, the token
  C->>P: Candidate session token, after a reload
  P->>K: Issue one, revoking the others
  C->>K: The attempt, in the player
```

Admission lets a candidate in; the attempt and its time start when the candidate, shown their name, reference, and the examination, presses Start (`specs/platform/admission` "Starting the attempt").

The assessment platform never stores a candidate session token: each request of an admitted entry token has the kernel issue one that revokes the others, so a reload continues the attempt and a copied token is useless. A readmission ends the earlier entry token, and moves an attempt from one browser to another, so an invigilator admits it only by a request of its own; admitting every waiting entry leaves it waiting (`specs/platform/admission` "Admitting every waiting entry").

*Alternative: the attempt started at admission.* The time would run while a candidate reads the page that tells them it is about to start.

#### An examination admits by an invigilator, or automatically

An entry whose access code is entered within the window waits for an invigilator, or is admitted at once, as the examination says (`specs/platform/admission` "Admission by an invigilator or automatic"). Automatic admission is how a simulation is sold, a candidate taking it when they choose; admission by an invigilator is how a room is held.

Automatic admission gives up one defence: whoever enters a candidate's code takes the open attempt over at once, where an invigilator would have refused them (`docs/threat-model.md` "Limits"). The risk is accepted for simulations, whose code the candidate holds alone; an examination that needs the defence is admitted by an invigilator.

*Alternative: a client that admits each waiting entry with a platform credential.* No setting; every simulation would need a process beside it, and its candidates would wait for that process's next pass.

#### A new examination starts with the device check that fits its test

Of the twenty reference tests eleven play sounds, some of them once, and whoever overlooked the setting would let a candidate find a dead headset in the first recording. The kernel says of a test whether it plays a sound, since it alone reads every item and shared stimulus that the test pins; the assessment platform names the check that fits beside the title of the test; and the screen that creates an examination proposes it, for a person to change. A portable custom interaction may play what its document does not name, which is one reason why the check stays a setting.

*Alternative: the API sets the check of an examination whose request names none.* Every client would gain it. The same request would create different examinations as a test changes, and creating one would wait for the kernel.

#### A proctoring service is a client of the assessment platform

The gate fits the [1EdTech Proctoring Services Specification 1.0](https://www.imsglobal.org/spec/proctoring/v1p0), so an adapter of it is a client with `examinations:read`, `admission:write`, `invigilation:read`, and `invigilation:write`:

| Proctoring Services | Assessment platform |
|---|---|
| The candidate goes to the proctoring tool first, and `LtiStartAssessment` returns them (sections 3 and 4.3) | An accepted access code makes the entry wait, and the adapter admits it |
| `attempt_number` (section 4.2.1.6); `session_data` (sections 4.2.1.10 and 4.3.1.4) | The attempts an entry made; the entry token of the browser that waits |
| `pause`, `resume`, `terminate`, `update` with `extra_time` (section 5.1.4) | Suspending, resuming, terminating, granting time |
| `flag` with its time, severity, code, and message (sections 5.1.4 to 5.1.10) | An incident |

*Alternative: that specification in the assessment platform itself.* It would join the services that are launched through LTI, and those alone; the four scopes join any.

#### Access codes are 60 bits, with no limit by address

An access code is 12 symbols of an alphabet of 32, 60 bits. With 10,000 entries published at once and 1,000 guesses a second for the 4 hours of a window, 1.44 × 10^7 guesses meet 10^4 codes among 1.15 × 10^18, a probability of about 1.2 × 10^-7 of finding any entry. The entry endpoint therefore has no limit on failures by address, and must not have one, since a room of candidates reaches it from one address. A refused code writes nothing. Where an invigilator admits, a code found admits nobody: it makes the entry wait, under the name the invigilator sees; decision "An examination admits by an invigilator, or automatically" says what automatic admission gives up.

*Alternative: 6 symbols, with a limit by address.* Easier to type; a mistyping room would lock itself out, and 30 bits against 10,000 entries leaves about one guess in 100,000 that finds one.

#### Identity is checked by people, from a photo the organisation chooses to hold

An organisation holds its candidates' photos only once an administrator turns them on, for a retention it sets, each as a small copy without the file's metadata (`specs/platform/candidates` "Photos held by choice" and those after it). A photo is returned to who may admit its entry from 24 hours before the opening, so that slips are printed the day before with the photo that a login card of TKA bears, until the close ("When a photo is shown"). An entry that waits says whether its record holds one, so that none is asked for in vain, and one that does not load is not taken for one that is not held ("Whether an entry has a photo").

*Alternative: recognition of faces.* It holds biometric data, which a platform of examinations does not need to prove who sits when an invigilator looks.

#### Access needs are stated in a form, and kept as the PNP document

Staff state a candidate's needs in a form of the staff interface, and offer supports to every candidate of an examination by the same fields. The module `access_needs` of the assessment platform alone converts between them and the PNP document, which stays what is stored and sent; it offers what the kernel or the player acts on, and keeps and names the rest.

*Alternative: access needs stated once for a group.* A candidate in two groups would have two answers, and one who leaves a group would lose their time without anyone deciding it.

#### Staff of a room act on that room alone

An administrator assigns each invigilator and coordinator to an examination or to one room of it. In an examination that has rooms they act on and read only the entries their assignments cover (`specs/platform/assignments` "Operations within the assignments", "Operations on an examination within the assignments", and "Lists within the assignments"). What reaches every room, as closing the examination, asks for an assignment to the whole of it ("Operations on the whole of an examination"). A national programme thus stays one organisation, and one room's staff neither read nor act on another's candidates. An examination without rooms binds no one, so that an organisation that sells simulations, where one invigilator creates the tryout and prints its slips, needs no assignment. Whoever creates an examination is assigned to the whole of it by that ("Assignment of who creates an examination"): they would otherwise wait for an administrator between their draft and its first room. An administrator who wants them in one room alone takes it back. A staff member gives an entry only a room they are assigned to, so that no one gives themselves another's candidate, and enters no candidate record that their assignments keep from them, which an examination of their own would otherwise show them (`specs/platform/assignments` "Entering candidates within the assignments").

*Alternative: whoever gives an examination its first room is assigned to the whole of it.* An invigilator could then take an examination that is not theirs from everyone else, by typing a room.

*Alternative: an organisation for each school.* Each school's staff would read only its candidates, but one programme's examinations, items, and results would be split across hundreds of organisations.

#### A session is a room with hours of its own

An examination that several places hold, some of them twice a day, stays one: one delivery, cohort, rank, cut, score board, and release. What differs from place to place and from morning to afternoon belongs to the room: from when its candidates enter, after when none of them starts (`specs/platform/admission` "Hours of a room"), and who watches over it. A session is therefore a room by its name, such as "Bandung, session 1", and needs no term, table, or screen of its own. The hours are held with the examination, as the schedule of its test parts is, and lie within its window, so that its close, its results, and its solutions wait for the last room without knowing of any. Whoever may change the examination sets them: an invigilator pauses a room or gives it time, and moves no session. A room that is over has a report of its own (`specs/platform/invigilation` "Report of a room"), and a signature is of that room alone: its staff go home once they have signed, and what they signed must not change with what happens in a room they never saw.

*Alternative: an examination for each session of each place.* Each would have its own window, report, and start code without anything new. But a rank and a score made comparable would then compare within one session alone, and a candidate who changes session would need another entry and another access code.

*Alternative: a delivery for each session within one examination.* The kernel would hold the hours, but the cohort and the results would each have to be gathered over the deliveries.

#### A signature vouches for the report its signer read

Who signs the report of an examination or of a room names it as they read it, by its `ETag`, so that one that changed before the press is left unsigned. The signature keeps the digest of what was signed and stays for good, and the report says of each whether what was signed still stands (`specs/platform/invigilation` "Signature of what was read" and "Signatures of the report").

*Alternative: a change of the report takes its signatures away.* An incident recorded in the evening would undo the signatures of staff who have gone home, and nobody could tell what they had vouched for.

#### A start code announced in the room opens the examination

An examination may state a start code, which a coordinator releases, the invigilator announces, and the candidate types beside Start, so that an access code alone does not start an attempt before the examination or outside the room (`specs/platform/admission` "Releasing a start code" and "Start with a start code"). The coordinator is a role of its own, the invigilator's scopes and `coordination:write`, because the owner of TKA separates who releases the code from who watches the room (Keputusan Kepala BKPDM Nomor 017/F/AN/2026, pp. 36 and 37, as the journey sheet of TKA cites); the glossary keeps "proctor" for the person of a proctoring service.

*Alternative: a changing code for each entry.* An invigilator announces one code to a room, and could not hand forty to their desks as they change.

#### A locked browser is Safe Exam Browser, checked by the assessment platform and by the kernel

An examination may require Safe Exam Browser where an invigilator admits its entries, since an invigilator resumes what the check suspends. The assessment platform writes its configuration, whose filter allows only the candidate interface and the kernel, and which allows the microphone where the examination asks for spoken answers or a check of the microphone, and never the camera. Only the browser for macOS reads those settings, and gives what they allow to every page; the browser for Windows reads none, and gives both to every page (`SafeExamBrowser.Browser/BrowserApplication.cs` of `SafeExamBrowser/seb-win-refactoring` v3.10.3).

So the candidate pages' permissions policy bounds both: the microphone to their own origin, which the player delegates to the recording interaction's frame alone, and the camera to none. The pages are the same files for every examination, so the policy cannot narrow the microphone to the examinations that use it.

The examination lists, by its publication, at least one Browser Exam Key of the versions its candidates run, since a Config Key alone is computed by anyone who reads the configuration. A Browser Exam Key is computed by the browser from its own code and the configuration, whose salt is the examination's, so that one examination's keys open no other; staff who change the examination download its configuration from the draft on, open it on a reference computer of each version, and list the key it computes. Each candidate request of the attempt is checked by the hashes the browser sends in its headers, or by its JavaScript API where it sends none: by the assessment platform for the access code and the entry token, and by the kernel for the candidate session token, since the player calls the kernel directly (`specs/kernel/safe-exam-browser`). The hashes are fixed for each address, so they keep out an ordinary browser and not a person who records the browser's requests and replays them.

Other staff download the configuration from 30 minutes before the opening, to open Safe Exam Browser with it on each computer before candidates come; an access code entered in another browser is refused with a link that opens Safe Exam Browser with the configuration, served at an address that the refusal gives and that answers for 10 minutes. The configuration holds nothing of a candidate, and its Config Key alone admits no one, so it needs no more protection than this.

A request with the entry token or the candidate session token of an open attempt from another browser suspends it, with the responses saved before, until an invigilator resumes it, since a person in the room has to see what happened; an access code never suspends, so that a code read on a neighbour's desk cannot stop their attempt (`specs/platform/safe-exam-browser`). The end page links to the configuration's quit address, which ends the browser at once, and no page of the attempt links outside the candidate interface. The tests show all of this up to what the browser itself does with the configuration, which a run in it shows ([Checks by hand](../../../../docs/testing.md#checks-by-hand)).

*Alternative: a browser of Provatia's own.* It would be built for every system a school runs; Safe Exam Browser is open, and already installed where examinations are held.

*Alternative: the check at the assessment platform alone.* A candidate session token copied out of Safe Exam Browser would still save responses from any browser.

#### Before the end, the locked browser quits for a password of the examination

Before the end, the browser quits only for the examination's quit password, which an invigilator types for a candidate taken ill. A configuration that names none lets whoever confirms one question quit, and opens a session that was broken off without a word; with one, the browser also locks such a session until the password is typed (`IntegrityResponsibility.cs` of `SafeExamBrowser/seb-win-refactoring` v3.10.3, `Classes/SEBController.m` of `SafeExamBrowser/seb-mac` 3.7.2). Anyone who is given the configuration has the password's SHA-256 and may guess at it for as long as they like, so it is drawn at random with 60 bits. It is one for the examination, as the configuration is, and stays the same from the draft on, since another would make another Config Key and other Browser Exam Keys. Each read is recorded.

Nothing the browser sends says that a candidate left it and came back: its hashes are the same in every run. What staff see is the return itself. The entry token stays in the page's session storage, so a candidate in a browser opened again enters the access code again, waits, and is admitted again, and the [record of the entry](../../../../docs/platform-api/invigilation.md#record-of-an-entry) lists both; whether they had quit, the computer had failed, or they had changed computers is for the invigilator to ask.

*Alternative: a quit password derived from the installation's key and the examination's identifier.* It would need no row, but `replace-key` would change it while the published configuration, and the keys listed for it, kept the SHA-256 of the one before. Sealed, it is one more row the command seals again.

*Alternative: no way to quit before the end, and no password.* An invigilator could not free the computer of a candidate taken ill, and a session broken off would open again unlocked.

#### The absent are entered in another examination, and stay absent from the first

A candidate who never came gets an entry of their own in the make-up examination, with a new access code, as anybody entered in it does (`specs/platform/staff-interface/examinations` "Make-up examination for the absent"). The first examination keeps theirs, so its report still says who was absent. The staff interface puts the two together: the API lists the absent of one, and adds candidate records to the other, each with what its entry in the first states.

*Alternative: a move after the close, as of a candidate taken ill before it.* One request would do both, and withdraw the entry, after which nothing says who was absent.

#### What an entry states of its own goes along to another examination

Additional time, a value such as the subjects a candidate chose, and a score from an earlier stage are the candidate's, whichever day they sit the test on. A move and an entry in a make-up examination therefore copy them (`specs/platform/entries` "What is taken along"), and what the test there has no place for is left out: time for a unit that it does not hold would keep the draft from being published, or the attempt from starting. The kernel's description of a test says what it takes, so it is read before the change, and only where the two tests differ. A coordinator learns what is left out before anybody goes, from a preview of the addition, which asks the same questions as the change does and enters nobody.

*Alternative: refuse a move that would leave something out.* A candidate taken ill would wait while somebody clears a value that means nothing in the other test.

*Alternative: say afterwards what was left out.* The candidate's code for the other examination would be in their hands by then, and a published one may have begun.

#### A move names the attempt it was asked for

A move withdraws the entry with its attempt, and with it a result that the candidate may have finished after the invigilator opened the page. The request therefore names the attempt and whether it was open, as they were read, and is refused once either has changed (`specs/platform/entries` "Move of an entry as it was read"). A finished attempt is still moved, by whoever has read that it is finished.

*Alternative: `If-Match` with the entity tag of the entry.* The tag covers what a change of the entry states, and stays the same while its candidate begins and ends the test (`specs/services/api-conventions` "What an entity tag covers").

*Alternative: read the entry again just before the request.* The candidate may still end the test between the two.

#### A room that cannot go on is moved by one press, and a request for each candidate

After a power cut, a coordinator moves those of a room at once (`specs/platform/staff-interface/examinations` "Several candidates moved at once"). The staff interface sends the move of each in turn, as for one candidate: an answer lost on the way leaves one of them in doubt, whose request is sent again under its idempotency key, and the new codes of the others stand. Each names the attempt as the page listed it ("A move names the attempt it was asked for"), so that whoever has ended the test meanwhile keeps the result. The page says who is paused and not why, which the platform cannot know.

*Alternative: a request that moves a list of entries.* The answer alone discloses the new codes, so losing it would lose those of the whole room, and one candidate refused would hold up the rest, or need an answer for each all the same.

#### Closed examinations are deleted after a retention the organisation sets

An administrator may give closed examinations a retention, after which they are deleted (`specs/platform/examinations` "Retention of closed examinations"). The deletions are work of the queue: each close and each change of the retention queue them, due when that of the first examination passes, so an organisation costs nothing until then, and a run reads only the examinations closed first. A close reads the retention under a shared lock of the organisation's row, so that of a close and a change at one moment the later sees the earlier. The retention is 30 days at least, a month in which a result is marked, released, and asked about, and ten years at most, beyond which a number is a slip. Seven days pass after every change, one that lengthens it included, so that whoever reads the name of the first examination on the screen can still take the retention away. The deletion goes the way of a request's, a stored row of what is asked of the kernel included, under a name of its own, `expiry`, because a deletion a request failed to make is dropped, and one the retention began is made as long as it still has passed.

*Alternative: a daily look for examinations whose retention has passed.* It needs no row at the close and no lock, and every organisation costs a run each day for good.

*Alternative: a retention for each examination, or a hold on one.* Staff would look after each examination for years; who needs one for longer lengthens the retention, or exports it first.

### Marking and results

#### Marking is blind, by item, with one or two marks

`docs/platform-api/marking.md` draws the states of a response.

- A marker asks for the next response of an item and receives one chosen at random among those that await their mark, so the order tells nothing of the candidates. It carries an identifier of its own, `rsp_…`, and nothing that names the candidate, the entry, or the attempt.
- A taken response is reserved for 30 minutes, a time chosen, so two markers never hold one, and an abandoned one returns to the queue.
- Marks stay in the assessment platform until they give the scores of a response; the kernel then receives one score per outcome, with the response's identifier as the scorer identifier, and its result stays `pending_external_scoring` meanwhile, which is true for every other client. From then until the kernel holds the scores the response is `settling`, and takes no other mark and no correction. A mark whose scores the kernel refuses, as when a rescoring has narrowed their range, is kept with the reason and counts no more (`specs/platform/marking` "Scores that wait for the kernel" and "Scores that a rescoring lets go").
- An examination asks for one mark or two, as a programme does whose owner has essays marked twice: of IELTS, "A minimum of two examiners will mark your Writing test, and sometimes even up to three or four" ([IDP](https://ielts.idp.com/thailand/results/how-ielts-is-marked)). With two, the tolerance and the resolution of `specs/platform/marking` "Resolution of two marks" settle what they can; a mean an integer outcome cannot hold goes to adjudication, since the kernel refuses a value of another base type. Any marker who gave neither mark adjudicates.
- What is left is counted for the marker who asks: a response they have marked awaits another. So the list of a marker with nothing to do is empty, and a program that marks until its list is empty ends.
- Whether a candidate reads the last comment of the marks that made their score is the examination's choice, off at first, and may change at any time. Of two markers who agree, the second often writes nothing, and the comment of the first is then the one read; beside an adjudicator's score, the comments of the marks it replaced would mislead, so none of them is. The response keeps what its marker was told as they took it, and the mark keeps it after them, so a comment written before the choice never comes with a result, whatever the examination states later.
- A mark that a rescoring lets go is kept with the version of the item that refused it, and counts again once another version allows it, unless the response has been marked since. A maximum mistyped, 5 for 50, so costs no marker their work: the rescoring that corrects it brings the marks back. A correction that is let go takes the marks it replaced with it, since they were found wrong. One that the kernel refuses while the score it was to replace stands never gave a score, and no version brings it back: whoever corrects decides again.

*Alternative: every difference goes to adjudication.* On a scale of 0 to 10, marks a point apart would send much of an examination to a third marker.

*Alternative: a mark is refused while the kernel does not answer.* Its marker would give it again, without knowing which of the two holds.

*Alternative: the counts of the organisation alone.* Whoever had given the first mark of every response would be told that all of them are left, and be refused the next.

*Alternative: comments shown by the examination's choice alone.* It could then be made only before the first mark, and a shop that begins to offer comments would have to open another examination.

#### Results are held back by the review policy and by revocation

The kernel's review policy belongs to the delivery, and a release may name some entries. Two rules hold back the rest: every candidate session token is revoked at completion (`specs/platform/admission` "Completion"), and one is issued again only for a released entry; at the first release the delivery takes the policy the examination names. The score a candidate reads is the kernel's at that moment, so a correction needs no second release. Results are read with `results:read`, which the administrator and the results role hold; the invigilator reads no score. A wrong answer key is corrected by the kernel's rescoring, which keeps each mark that the replacement's range holds, since a replacement keeps the externally scored outcomes; `examination.rescored` is recorded when the kernel's rescoring ends. An access code is printed and seen by every invigilator, so after the release it is a weak secret for a result: what a candidate reads with it is a setting of the examination, `nothing` unless stated.

*Alternative: a second code for the result, issued at the release.* A secret the invigilators never saw; it needs a path to each candidate the assessment platform lacks without email, and a client with `results:read` can deliver results over one.

#### Releasing results and changing them are two scopes

Who releases results need not be who can change them. So releasing them, with what candidates are shown without a release in any examination but a practice one (`specs/platform/examinations` "Practice examination"), is one scope, `results:release`, and correcting a score, giving an outcome, rescoring, and computing cohort scores again another, `results:write`. The results role holds the first and not the second, and is bound by no assignment, since results are of the whole examination (`specs/platform/access` "Roles" and `specs/platform/assignments` "Staff bound by no assignment").

*Alternative: one scope for both, and a role that holds it.* Whoever sends out the results of a school could change them, and only the audit trail would tell.

#### A score is replaced on what was read

Two administrators answer the same appeal, or put the same score right, and neither knows of the other. Each decides on a score they read, so a correction, an outcome a CAT engine left out, and a score from elsewhere are conditional, as a `PATCH` is (`specs/platform/results` "Scores replaced as they were read"): the second is refused, and reads who gave the first and why before they decide again. The condition is on what holds the score, which is the marks of the response, the result, or the entry; the tag of a result is of the outcomes that staff give, so that a mark refuses nobody. The assessment platform sends the kernel the tag of the reading on which it compared the condition (`specs/kernel/results` "Scores supplied on what was read"), so that one reading decides. Where the kernel has another revision by then, the platform reads the result and compares again, since what came between may be a mark. A program whose register is right whatever an entry holds sends `If-Match: *`.

A list of candidates and a photo stay without a condition: the list comes from the register, and its answer gives each entry it changed as it was before, and a photo is nobody's decision.

*Alternative: the last score stands, and the audit trail tells.* The first administrator would have answered the candidate with a score that no longer stands, and an audit record holds no score (`specs/platform/audit` "Audit records hold no secret and no name").

*Alternative: a condition on every score the kernel takes.* A scoring service gives the first score of an essay on nothing it has read, and would read the result for its tag alone.

*Alternative: a score from elsewhere without a condition.* Staff type one by hand too, from a letter that two of them may read differently, and `*` asks no second request of a program.

#### A candidate reads the outcomes the test declares for candidates

A candidate reads the test outcomes whose QTI `view` names `candidate`, in the order of their declaration, each labelled by its `interpretation`; a test that names none for candidates gives `SCORE` alone (`specs/platform/results-release` "Outcomes candidates read", entry INT-102 of the interpretation record). The candidate's result, the board, and the reports list them in that order. A final result and its report leave out those without a value, and hold 20 at most: a test may declare the score of every subject to choose from, of which each candidate takes a few, and a report is one page, which holds 20 lines of the longest labels. QTI states the audience and the meaning of an outcome, so the package states them, and an examination has no setting for them: a practice test that shows every part and an examination that shows only a pass are two versions of the test. Staff who assemble a test choose the label of its score, and whether candidates read after it the score of each section or of each topic, by its name, which the assembly writes as those declarations (`specs/platform/test-assembly` "Scores shown to candidates"); an imported package keeps what it declares.

*Alternative: the examination names them, with labels of its own.* A setting for what the package already states, and two places to change when a label changes.

*Alternative: a bound on the outcomes a test declares for candidates.* TKA has 23 subjects, of which a candidate takes 5. A bound that admits them all is one the page of a report cannot hold, and one the page holds hides subjects that candidates took.

*Alternative: every outcome the test declares.* QTI treats an outcome without a view as relevant to every view, and a test declares working variables, such as a raw count before its lookup, that mean nothing to a candidate.

#### What stands beside a score is read from the version that gave it

A label, a maximum, and a pass mark come from the version of the test that scored the result, which each result names (`specs/platform/rescoring` "Results while a rescoring goes on"). A rescoring with a corrected test revises the results of an examination one after the other, and skips those it cannot score, so for a while, and of those skipped for good, some have the scores of the version before. The columns of the export and of the board, which hold every result, are named as the version in force names them, and the board gives a maximum only where all it shows have the same (`specs/platform/score-board` "Maximum of an outcome on the board"). The numbering of the questions, the settings of Safe Exam Browser, the entries, and the publication stay with the version delivered, which is what the candidates took.

*Alternative: one version for every result at once, the corrected one from the end of the rescoring on.* A candidate would read 4 of 2 until then, and one whose attempt was skipped 2 of 4 for good.

#### A result may be released when the attempt ends

An examination states when its results are released: at a release by staff, or as each attempt ends. In the second case the assessment platform releases an entry as soon as it applies the attempt's completion, and the end page, which follows the attempt, shows the result in place of "how it ended". A rank, which depends on attempts not yet ended, is shown with it as the rank so far, and for good after the close. Solutions are shown after the close, unless the examination shows them as each result is released (`specs/platform/results-release` "Review policy at the release", "Solutions after the close", and "Solutions at completion").

A release at completion changes the kernel first and records the release last: it has the kernel revoke the candidate session tokens, set the delivery's review policy, and give the attempt its own policy where solutions are shown at completion, and only then records the entry released. Each kernel call has the effect of one when repeated, so a failure between them leaves the entry unreleased, and the next pass over the completions repeats the calls and records the release; no candidate reads a result that is not recorded as released.

*Alternative: the score in the test's feedback at its end.* QTI allows it, through a printed variable, but feedback is content: the assessment platform could not hold it back, rank it, or show it again later.

#### Solutions may be shown as each result is released

Solutions as each result is released serve a practice test, whose candidates want the explanations as soon as they finish. Sellers of such tests promise three things together: explanations at once, several attempts, and a rank among everybody. So nothing refuses them together. What rewards having read the solutions is taken away instead: the first attempt alone decides the rank and the row of the board (`specs/platform/ranks` "Rank by the first attempt"). That whoever has finished can tell the others the answers no setting prevents, and the settings say so beside the choice, since an examination that counts must not be given it unawares (`specs/platform/staff-interface/results` "Solutions with the result"). The kernel holds a review policy for each attempt, so that a candidate who finishes on the first day of a window open for a month reads the explanations that day, and one still answering reads none (`specs/kernel/review` "Review policy of an attempt").

An explanation is item feedback, which QTI shows after the end of an item's last attempt only where `show-feedback` is true (information model, section 7.19.2; `specs/kernel/review` "Explanation of each question"). In a test part with individual submission the last attempt ends as the item is submitted, so `show-feedback="true"` would give the answer during the attempt. In a part with simultaneous submission nothing is shown until the attempt is completed (`specs/kernel/review` "No feedback of a part that submits simultaneously"). So a test that keeps its explanations for the review submits its parts simultaneously with `show-feedback="true"`, as the reference simulations do.

They declare `show-solution="true"` as well, also where the programme's owner shows no answers after its own examination: a tenant sits them as practice tests, and the examination, not its test, says whether and from when candidates read the solutions. A candidate who ran out of time reads no explanation of the questions never reached, and the review names them.

*Alternative: refuse a second attempt, a rank, and a board beside such solutions.* It would keep every rank clean of answers passed on, and leave no practice test of the kind that is sold.

*Alternative: show feedback in the review whatever `show-feedback`, and set it false in the tests.* It would let a part submit item by item, but would depart from section 7.19.2, which hides feedback where `show-feedback` is false "even if the candidate has access to the review state", and Provatia keeps to the standard.

#### Scores over a cohort are written as external scores

Cohort scoring runs once an examination is closed, the end of every attempt is known, and none awaits a mark, and before its results are released. An ability needs no other attempt, so where results are released as each attempt ends, as UKBI Adaptif shows its score, it is computed as the attempt is completed, and the entry is released with it (`specs/platform/cohort-scoring` "Abilities at completion"). A standardised score, which needs the cohort, keeps the release by staff.

It reads, for each attempt, the outcomes it is told of, and writes its results through the kernel's external scoring (`specs/kernel/results` "External scoring"), so that a result, its release, its review, and its export treat them as any outcome. It computes either a standardised score, the mean and standard deviation of which the examination states, or the ability that a two-parameter logistic model estimates from the item parameters the items carry as default values of two outcome variables, transformed to the stated scale.

It writes the scores of an attempt in one request, which the kernel takes all or none, as one revision (`specs/kernel/results` "Scores taken together"). TKA states 23: a request for each would make 23,000 for 1,000 candidates, and 24 revisions of each result.

It writes to a test outcome declared `externalMachine`, which QTI 3.0.1 allows, since a test declares its outcomes with the same `qti-outcome-declaration`, `external-scored` included (information model, section 4.5.10; the QTI 3.0.1 XSD). An item's outcome would need an item every attempt presents, which a candidate would meet as an empty page. QTI resets the test's outcomes to their defaults before each outcome processing (section 2.9), and says nothing of one scored outside it; the library resets such an outcome to its external score, so that the rules read it and none overwrites it (`specs/qti/test-processing` "Externally scored test outcomes"), a reading `conformance/interpretations.md` records.

An attempt outside the part or section a score names is written NULL, so that its result does not wait for a score it will never get. A standardised score is computed over the last completed attempt of each entry, so that a candidate counts once, and writes the scale's mean where every candidate has the same source, so that a tryout taken by one candidate can still be released. Neither owner publishes its method in full; the format sheets of UTBK SNBT and TKA mark the method each reference simulation uses as a placeholder (`specs/programmes/coverage` "Placeholder values").

A question that an attempt was given and that has no answer counts as not correct in an ability, whether or not its candidate opened it. Estimated from the questions opened alone, TKA's score of a candidate who opened one of 30, and answered it rightly, was 510.83, where the same answer with the other 29 opened gave 235.55. The kernel alone knows which items it gave and which a rule passed over, so its result holds the outcomes of those never opened (`specs/kernel/results` "Items never opened"), and with them their parameters.

*Alternative: leave out of an ability what the candidate never opened, as one leaves out what an adaptive section never chose.* The section chooses for every candidate by the same rule; here the candidate would choose, and the best choice would be to open no question they cannot answer.

*Alternative: fit the item parameters from the cohort.* It needs a cohort far larger than a simulation has, and the owners do not publish how they fit theirs.

#### A result says how it came about from the kernel's revisions

Whoever defends a result reads each thing that made it: the end of the attempt, the marks and their corrections, a score from outside the test and each change of it, a computation of the cohort scores, a rescoring, and the release (`specs/platform/results` "What a revision changed"). The kernel gives a result as of each of its revisions, and with a score from outside it who gave it and why (`specs/kernel/results` "Scores taken together"). So the assessment platform stores nothing of its own for the history of a result: it reads the earlier revisions and tells the values before and after by comparing them, and a change it did not make, such as a cohort score, is told of alike. The audit trail names the outcome that was changed and neither value, since it is read by staff who may read no result.

An annulment is the one change it tells from its own tables: one request changes every result of an examination, so who asked and why stand once, with the rescoring that the assessment platform stores before it asks the kernel, and each result that has the question's points reads them there (`specs/platform/rescoring` "Annulling a question").

A result has as many revisions as it had marks, corrections, and changes, and each is a request to the kernel: an examination with 40 essays gives 41. They are read as one result is opened, 8 at a time, and by no list.

*Alternative: a table of the changes in the assessment platform.* It would say the same thing twice, and be empty for what another client of the kernel changed.

#### What a rescoring changed is compared once, as it ends

Whoever corrects a key owes each candidate it touched an answer: those whose score changed, and those who kept their score and lost a place to another (`specs/platform/rescoring` "What a rescoring changed"). The history of a result tells its own change alone, and no rank before, since the assessment platform writes each rank over the last.

It therefore copies the score and the rank of each result in the transaction that stores the request, before the kernel is asked, and compares them in the transaction that takes in the end and has computed the ranks. A row stays for each result whose score or rank differs, in the order of the list, and the copy goes. So a page of the list reads as many rows as it shows, and a mark corrected a week later is not taken for a change of the rescoring. The rows of the rescoring before go too: what it did to a result, the result's history still tells.

Where the examination has cohort scores, each corrected key moves everybody's. The queue computes them after the end, so that computation makes the comparison: it keeps what the results hold once it has written its scores, computes the ranks, and compares in the transaction that ends it. One that is refused, or awaits a mark, compares as well, so that no rescoring stays without its end. Whoever corrects two keys one after the other may ask for the second before that computation: the comparison then waits for the end of both.

The copy is taken with the request, not once the kernel has accepted it, since an answer that was lost is settled up to 2 minutes later, when the first results may have changed. The kernel announces one end for rescorings of which one began before another had ended, so these are compared as one, with what stood before the first. A mark corrected while a rescoring runs is among its changes: to tell the two apart would take the revisions of every result.

*Alternative: compare the revisions the kernel keeps.* It would store nothing, but a list of 500 results would take 500 requests, and would miss whoever lost a place alone.

#### A wrong key is found before the release by what candidates chose

A key that names the wrong option gives every candidate a wrong score, and once the results are released a candidate finds it. The answers show it before: few chose the right option, and most the same wrong one. So the count of a release states the three questions answered right least often, with what was chosen (`specs/platform/results-release` "Questions least often answered right"). A hard question stands there too, and a person who reads it tells the two apart. No discrimination and no other statistic stands beside them, and from fewer than 30 candidates nothing does ("Usage data is not exported").

An answer is right that has the greatest score which the version that scored it declares, as for the kernel. So after a rescoring with the corrected key the question is counted by the new one, and an annulled question, whose points everyone gets, leaves the list. An option goes by its letter only where that letter stood before it for every candidate.

The queue counts, after the close and after each rescoring, from the results the kernel lists, for 10 seconds at a time, and the assessment platform keeps the three with their counts, which name no candidate. Whoever closes an examination opens its results next, so these say while the answers are counted, and show the three as soon as they are. The follower reads each result as its attempt completes, and a count there would spare the second reading. But each cancelled result, further attempt, and withdrawal would have to be read again to be taken out, and after a rescoring every result is read again in any case.

*Alternative: a request of the kernel that counts.* It would read every stored response of the examination within one request, minutes at 100,000 results, for what its public API gives already.

#### Who releases results reads the questions of a result once the examination is closed

A candidate who doubts a score asks whoever released it, who needs the question, the answer, and the right one to reply. So `results:release` reads them in the result of one attempt (`specs/platform/results` "Answers of a result"), from the close on, when no candidate can meet a question any more; it reads nothing of the item bank, and the audit trail names the version of the test whose key it read. The result lists every item the attempt was given, one never opened too, with its greatest score, so that the points add up to the score.

The kernel gives the answers of an attempt in one request (`specs/kernel/results` "Answers of an attempt"): it alone holds the order in which a candidate saw the questions and the choices, and the items that a selection gave them and they never opened.

*Alternative: `content:read` for the role Results.* It would read the questions of examinations still to come.

*Alternative: the questions as the item bank holds them.* A shuffled choice has another letter there, and a question drawn from a template other numbers, than the candidate answered.

#### A score from elsewhere is held with the entry

SKB CPNS weighs the score of SKD, which its candidates took months before. QTI has a place for a score that is made outside: the test declares a test outcome `external-scored="externalMachine"`, with its label and its range. The examination can then name what it needs of each candidate, and a result without the score waits and is not released, so that no final score is signed without it. The entry holds the score, since it belongs to the person in the examination and may be there before the attempt or come after it. The assessment platform gives it to the kernel as each attempt is completed, before the entry is released, and again when it changes. A mistyped score is put right after the release, with its reason, in the place where it was entered.

*Alternative: a context value of the entry.* An attempt reads its context as it starts, so a score that came late or was wrong could not be put right, a candidate without one would count as having 0, and nothing would tell the staff that the test needs it.

#### One list enters candidates with what the test needs of each

Whoever admits those who passed an earlier stage holds one file of them, with a number, a name, a room, and a score in each row. One request of the API takes such a list: it registers who is missing, enters them, and gives each entry what its row states, in one transaction. A list with a fault enters nobody, and the same list, corrected, can be given again until the results are right: what it repeats changes nothing, and what it would change is shown before it is taken. A row whose name is not that of the candidate record is a fault, since one of the two numbers is then somebody else's, and a score would reach the wrong person. Correcting a name stays a change of the candidate record.

*Alternative: an import of candidate records, an entry of their group, and a request for each score.* It would need no endpoint of its own, but 500 candidates would take 500 requests that can stop half-way, and people would be registered before a fault in their row was found.

#### A candidate may cancel a result, once, after seeing it

Where an examination offers it, the end page shows the outcomes, and the candidate keeps or cancels the result; a result not chosen by the close is kept. TOEFL iBT shows its unofficial Reading and Listening scores at the end and then asks the candidate to report or cancel them (ETS, TOEFL iBT Bulletin, p. 11, as the journey sheet of TOEFL iBT cites), so the choice follows the outcomes. The choice is final: a candidate who could undo a cancel would keep it open until the close, and a result kept and published on a board could not be taken back. A cancelled result keeps its outcomes for staff with the status `cancelled`, and leaves the rank, the board, and the cohort scores. Setting it needs `results:release`, since it shows outcomes before any release.

*Alternative: choosing before seeing the outcomes.* It would disclose nothing before a release, but it is not the order of the programme the demand comes from, and a candidate would cancel blind.

#### A rank is computed by the assessment platform, apart from the events that change it

A rank orders an examination's entries, each by its last completed attempt that is not cancelled, or by its first where candidates read the solutions with each result, by the outcomes the examination names, in order, each later one breaking the ties of those before; equal entries share a rank. An entry whose last attempt was terminated for misconduct has no rank and no row of the board, as it has no report, whether or not the result is cancelled, and no earlier attempt takes its place (`specs/platform/ranks` "No rank of a terminated attempt"). Staff see the rank in the results, and candidates where the examination says so: with a result released as they end it is the rank so far, and says until when it may change, since a practice test is open for months.

One result can move every rank, so a computation reads every attempt of the examination and writes each rank that moved: 0.2 seconds in the database at 10,000 entries and 1.4 to 2.2 at 100,000, measured with 100 new results before each. A change therefore queues it, at most once every 15 seconds for an examination, a time chosen, and a rank is up to 30 seconds old while results change. The close, a change of the rank, a release, the end of a rescoring, and an export compute at once what is due, since a rank published or handed on from before a change would mislead (`specs/platform/ranks` "Ranks computed at once"). While a rescoring goes on nobody is shown a rank, since some scores are of the corrected version and others not yet ("No rank while a rescoring goes on").

A score comes from the kernel as it is now, and a rank from the last computation, so for those 30 seconds a corrected score of 100 of 100 would stand beside "3 of 4, outside the cut", which a candidate believes. Each rank is therefore kept with the values it was computed from, and is returned only beside a result that still holds them (`specs/platform/ranks` "Rank beside its result"). Another entry's rank may be a place off for as long, which nothing beside it contradicts.

A rank may state a cut, as the programmes that pass a multiple of their places to the next stage do. Every entry tied at the cut passes, as Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13, rules for Seleksi Kedinasan (`specs/platform/ranks` "Cut by rank"). A candidate reads it beside their rank with its label and the words that it applies the programme's rule and is no decision of its owner, since a simulation passes nobody to a stage.

*Alternative: a rank dropped as its result's event is read.* It needs no kept values, but the score is read from the kernel before the event is, so the two would still disagree for as long as the assessment platform is behind.

*Alternative: ranks computed with every page of events.* The results of 100,000 entries come in 1,000 pages, each of which would wait for a computation of all the entries before it, and the organisation's other events with it.

#### The score board shows entry numbers and released results alone

The score board is off by default and shows entry numbers, never names: a simulation sells on candidates comparing themselves, and their names are not needed for that. Only a staff member who may release results turns it on, since the board publishes them, and only before the publication, so that every candidate's start page has said, before Start, that their number and released scores appear on it (`specs/platform/score-board` "Score board setting" and "Score board turned on before the publication"; `specs/platform/score-board` "What the board shows"). The entry numbers are drawn at random for each examination, so that the order of a class list does not tell who holds which row.

The board shows no value of an attempt in progress because a candidate could read it. BKN's board shows each answer as it is given, which works where candidates sit in a supervised room without another device; a simulation is taken at home, where a candidate who changes an answer and sees their row move in a second tab learns whether the answer is right, before the review policy allows it (`CONTRIBUTING.md` "Principles"). The demand `live-score-board` is met with this exception, which the coverage matrix shows (`specs/programmes/coverage` "Demands met with an exception").

*Alternative: values of attempts in progress where an invigilator admits the entries.* It would keep BKN's behaviour for a supervised room, but would rest the safety of correct responses on a room the assessment platform cannot see, and would need the kernel to compute outcomes of attempts in progress for a client.

*Alternative: a board that shows names, as BKN's does.* It would publish people's data that a simulation does not need; the entry's number lets a candidate find their row.

#### A score report is signed, numbered, and verified by its number

A released result may be issued as a report: a random number of 16 symbols, the outcomes its candidates read, a signature under the organisation's report key, rotated as the LTI tool's key is, and a QR code that holds the address of a public page showing what the report shows, with the signature in its fragment, which a reader verifies against the organisation's published keys without that page. The signed statement holds the number, the examination's identifier and title, the name, the entry number, the dates, and each outcome's label, value, and maximum, so that a real report cannot be reprinted under another title or maximum; a statement too long for a QR code at the error correction level M leaves the code with the page's address alone (`specs/platform/score-reports` "Report whose statement a QR code cannot hold"). The public page shows no reference, which an organisation may draw from an identity number; the candidate's own document shows it. A report is issued once its result is final and its candidate can no longer cancel it, withdrawn and issued again under a new number when a value it shows changes, the name and the title included, withdrawn with its entry, erased with its candidate record, and never issued for an attempt an invigilator terminated (`specs/platform/score-reports`).

Termination is the measure for misconduct: a candidate taken ill is moved to a make-up examination, which completes their attempt without terminating it, and the attempt they take there is reported (`specs/platform/entries` "Moving an entry whose attempt is open"). An operator revokes a key whose private part leaked: every report it signed is signed again under the current key and keeps its number, and only a QR code printed before fails offline.

*Alternative: a PDF alone.* Anyone could edit it, and no one could tell.

#### The reports of an examination are one document, sent page by page

A school hands its candidates' reports out on paper, so staff download those of an examination, or of a room, as one PDF document in the order of the entry numbers. Its first pages list who has no report, with the reason, so that nobody compares the pile with a list. `krilla` writes a document once every page is drawn, which for 300 reports held 16.5 MiB and sent nothing for 2.2 seconds. The assessment platform therefore has it write each page as a document of its own, and joins these as it sends them: it gives the objects of each other numbers, and ends with a page tree and a structure tree over all, for which it holds 20 bytes an object until a section of the table is written. That took 6 of 2,260 milliseconds, held under 1 MiB, and made 8.3 MB of the 5.9 that one document takes, since each page has its own fonts. A page is drawn in a turn of its own, so that a candidate's download waits for one page of a school's hundreds.

*Alternative: an archive of a document for each candidate.* It is sent as it is written with no code of its own, but a person who prints 300 files opens each.

*Alternative: one document that `krilla` writes, for at most 1,000 reports.* A larger examination would be refused or cut, and each such document would hold some 55 MiB.

#### Results leave as QTI documents

A system of the institution reads a result without knowing Provatia as an `assessmentResult` of QTI Results Reporting 3.0, which `provatia-qti` writes from the stored result, whose scores a marker or a rescoring may have changed since the attempt ended (`specs/platform/results-documents`).

| Question | Decision | Why |
|---|---|---|
| Who asks | A system, with a platform credential, and an administrator who hands a file to one | Staff read results on the screen, or as a table |
| For what | One attempt as XML; an examination as a ZIP archive of the same documents | The format holds one candidate in one document |
| Which scopes | `results:read` for the test's outcomes, and `content:read` as well for items and responses | The rule the result itself has; a document of a test alone is valid |
| What of the candidate | The identifiers of the record and of the attempt | A name in each of 300 files is a leak in waiting; the table joins them by the attempt where a person has to |
| Left out | Names, reference numbers, access needs, comments, and right answers | The first four are about a person, and the last would give away questions in use. All are optional in the XSD |
| Files of an answer | Their path, not their bytes | The format's value is a line of text |

The format reads a value with its line breaks as spaces, so a receiver that validates may show an essay in one paragraph. A receiver for which that matters reads the response by the API, as the API guide tells it.

*Alternative: LTI or OneRoster for scores.* LTI passes grades back; neither carries responses.

*Alternative: importing results too.* A result of another system has no attempt, no pinned version, and nobody here who could rescore or defend it.

#### Usage data is not exported

QTI Usage Data 3.0 carries statistics of items, such as the share of right answers, from one system to another.

| Question | Finding |
|---|---|
| Who would read the file | A CAT engine or a psychometrician's program that was told what our names mean: the XSD leaves the name of a statistic free, so a file is agreed on by two parties or read by none |
| From how many candidates | At 30, a share of right answers of 50% is known to ±18 points, at 100 to ±10; a discrimination of 0.3 at 30 to ±0.33, which is nothing, at 100 to ±0.18, and at 400 to ±0.09 |
| Who has them | A tryout of a province or a ministry. A school's class of 30 never does in one examination |
| Without it | The table of results and the QTI documents give a psychometrician every response, from which their program computes its own |

The limits are the 95% intervals 1.96·√(p(1−p)/n) and 1.96·(1−r²)/√(n−1).

*Alternative: the same numbers on the page of a question.* It is what an author would use, from 30 candidates for the share right and from 100 for the discrimination. It waits until an institution has held its second examination with the same questions. What a release needs of them, it shows ("A wrong key is found before the release by what candidates chose").

#### Reading many results takes turns

Of all requests, only the reading of many results is shared out between organisations. 2,000 exports of 1,000 results at once took more than an instance's 256 MiB within 2 seconds, while 2,000 of any list but that of results were all answered within 123 MiB. An instance therefore answers 4 lists and exports of results at once, and 2 of one organisation (`specs/platform/results` "Turns of reading results"). Both numbers come from readings without a pause beside 500 saves a second of another organisation, whose 99th percentile is budgeted at 30 ms, within the limits of the reference environment on a machine of GitHub's. Of two numbers, the first is of 1,000 attempts without an answer, and the second of 200 with 100 answers each:

| At once | Answered in a minute | 99th percentile of the saves |
|---|---|---|
| None | | 5.6 ms |
| 2, half of them exports | 5,752 | 14.2 ms |
| 4, half of them exports | 7,487 | 22.9 ms |
| 6, half of them exports | 7,526 | 25.7 ms |
| 8, half of them exports | 7,308 | 36.8 ms |
| 1 export | 642, 3,081 | 19.5 ms, 17.7 ms |
| 2 exports | 975, 4,067 | 21.3 ms, 28.8 ms |
| 4 lists | 8,805, 9,461 | 62.5 ms, 52.5 ms |

More than 4 are answered no faster, and 8 take the saves beyond their 30 ms. An organisation has two turns, since one export at a time answers a quarter to a third fewer; and lists take turns as exports do, since 4 of them alone take the saves beyond 30 ms. Two organisations that both list results without a pause can still take the saves of others beyond 30 ms.

A request waits for a turn of its organisation first, and then for one of the instance's, so at most two of any organisation stand in the instance's line. It takes its turn before it reads a row, so that what waits holds no result. None of a candidate's requests, of those that conduct an examination, or of those that change something takes one. An export keeps its turn to its last byte, since the proxy takes it in as fast as it is written ([In front of the services](../../../../docs/installing.md#in-front-of-the-services)).

*Alternative: a pool of connections for each organisation.* Connections to PostgreSQL would grow with the organisations of an installation.

### Interfaces

#### The staff interface is React, the candidate interface Lit, both on the tokens

The staff interface is a single-page application of React components that calls the API through `@provatia/platform-client` and holds no rule the API does not enforce. Lit makes the player elements any host takes; the staff interface is embedded by nobody, and its screens hold state that many parts read, such as an assembly of 1,000 items with the refusal of each, which React draws again from one tree. Its controls in `src/components` are React components over native elements, which give their keys, focus, and role, styled by the tokens alone, each in a gallery. A date and a time are asked for by a text field for each part, since a native field writes them as the browser's language does, which ESLint holds. The candidate interface is pages of Lit components on native form elements, which load Lit, the player once an access code is accepted, and the QR code's drawing as a score report opens, and nothing else. The assessment platform serves both bundles from files of its image, each page under a content security policy that allows its origin and what the player needs from the organisation's kernel. It keeps its entry token in the tab's session storage, which a reload keeps and a new tab or a restarted browser does not, so a shared computer shows the next candidate nothing.

*Alternative: the staff interface in Lit.* One rendering model; state that many parts read would be handed on as properties and events, for a reuse in any framework that nothing asks of it.

*Alternative: a library of controls, such as React Aria Components.* The native elements already give keys, focus, and roles; a library would add bytes to the first load and strings of its own beside the interface's.

#### An act asks first only where the API cannot take it back

Everything of an examination is reached from its page (`docs/interface-design.md` "Where things are"). What the API can take back is done at once, with an offer to undo it. What it cannot is asked once, or is named on its button where it recurs a hundred times or someone waits for it (`docs/interface-design.md` "Patterns"). Withdrawing or reinstating a candidate after the close can be taken back, but not what was read meanwhile, so it has a screen of its own, which names what follows and asks why.

*Alternative: a question before each act.* An invigilator who suspends ten candidates would answer ten, and answer the one that matters as quickly.

#### An interface loads a part of itself when the part is first shown, and asks only for what is seen

With the page come the sign-in screen, the shell, React, the controls, and the strings of one language. An area comes when a link to a screen of it is pointed at or focused, the player while a candidate waits to be admitted, and an editor, a formula, or a rarer kind of question when it is first opened.

A part is a dynamic `import()`, which the build gives a file of its own. Each first load has a budget, held as the player's is (`specs/platform/staff-interface/loading` "First load of the staff interface", `specs/platform/candidate-interface` "First load of the candidate interface"). A file's name derives from its content, so a page that misses a part after a release says so, and loading it again gives the new release.

A request on a timer is due only while its page is shown, and at once when it is shown again, through one function of `@provatia/platform-client`; the candidate's waiting request stays open in a hidden page, since an admission answers it. A table renders a row again only when the row or its columns change, and shows 100 entries at a time, but the list of those who wait, which stays whole so that nobody is missed. The names of those who act are read once a staff session. The end page of a terminated attempt waits for the close with the waiting request for its entry, which the close answers as an admission does: it wakes the requests of the entries it changes and of those whose attempt is completed.

*Alternative: a router library, such as React Router, for the addresses of the screens.* It would add to the first load, and the focus on the heading, the list as it was left, and the parts still to come would have to be written all the same.

*Alternative: raise the limit of the first load for the editor.* An invigilator on a phone would pay for the editor of an author.

*Alternative: load every area while the browser is idle.* Each visit would download what a staff member who opens one or two areas never uses.

#### The browser makes and reads the workbooks of a list

A school's list of candidates is an Excel file, and Excel in Indonesian writes CSV with semicolons, so a page that asked for the API's own comma-separated values would refuse most lists. The staff interface gives an empty workbook with the headings of its language, and reads back a workbook (ECMA-376) or separated values, by the headings of either language. It sends the API what any program sends, so each import has one form, and a refusal by row and column is shown at the place the spreadsheet gives it, in the reader's language.

Two modules of the staff interface do this, on the `CompressionStream`, the `DecompressionStream`, and the `DOMParser` of the browser. A list inflates to 64 MiB at most, in the tab of whoever opened it, and no file of a person's is unpacked on a server. In Chromium on a MacBook, on 2026-12-25:

| List | Written | Read |
|---|---|---|
| 500 rows of 8 columns | 12 ms | 14 ms |
| 5,000 rows of 200 columns | 0.9 s, 4.4 MB | 2.1 s |

The access codes and the results of an examination are saved so too, made of what the API gives programs, so that the interface alone knows its headings in two languages and the clock of whoever reads them. The API names the outcomes by their labels on request, since the role Results may read no test.

*Alternative: on the server, with `rust_xlsxwriter` 0.107.0 and `calamine` 0.41.0.* The larger list takes 0.6 s and 0.2 s there; reading it takes 71 MB, for each file at once, of an instance's 256 MiB, and each list would have an endpoint for people beside that for programs.

*Alternative: `write-excel-file` 4.1.23 with `read-excel-file` 9.3.32 in the browser.* They bring six packages, for the archive and the XML that the browser reads by itself.

#### ProseMirror for texts, MathLive for formulas

ProseMirror states in a schema what a text may hold, so nothing else can be typed, pasted, or saved. With the extensions for the markup of `specs/platform/questions` "Texts of a question" it is 67 kB, bundled and minified by esbuild and compressed with Brotli on 2026-12-22, as the sizes below are.

*Alternative: Quill 2.0.3, 54 kB.* Its tables hold `td` alone (`table.ts` of `slab/quill` v2.0.3), and those of a question have header cells.

*Alternative: Tiptap 3.35.3, 124 kB.* It is ProseMirror with a layer on top that this editor would not use.

*Alternative: Lexical 0.54.0, 130 kB.* It has twice the size, no stable version yet, and no schema.

*Alternative: CKEditor 5, 224 kB, or TinyMCE, 361 kB.* They are under GPL-2.0-or-later or a commercial licence, neither of which is on the list of `deny.toml`.

*Alternative: `contenteditable` alone.* Each browser writes markup and handles input methods in its own way, which is most of what ProseMirror is.

ProseMirror's own guide says nothing of accessibility, and of right-to-left text only that placing the cursor in it is hard, so the toolbar, the names, and the state read out are the staff interface's own. Tests in Chromium compose Japanese and Korean, write Arabic, and undo (`specs/platform/staff-interface/questions` "Writing in any script"). The drivers of Firefox and WebKit have no input method: there a script made its events by hand, and the same held in both. A real input method is not tried.

A teacher writes a formula in MathLive (186 kB) without knowing LaTeX, and Temml (42 kB) turns what was written into MathML, which the player shows. MathLive converts too, but gives `\frac{l}{g}` an `mfrac` of three children, which is not valid, and leaves `\overline{AB}` empty; Temml converted each of the 35 formulas tried. The MathML holds the LaTeX in an annotation, by which the formula is opened again.

What is written of a formula is in the value of its text at each letter, and in ProseMirror's document once its author goes on there. So nothing that saves or keeps the value misses it, and one undo takes it away whole. LaTeX that Temml cannot read is kept in an `merror`, which the forms look for before they send anything, since the API takes it as the valid MathML it is.

*Alternative: the formula put in the text as its field is left.* What stands below the field moves at that moment, and the press on "Save" by which it was left misses the button.

*Alternative: a dialog, behind which nothing can be saved.* Each formula takes one step more, and a page that is closed still loses it.

#### Arabic letters give their language away

A teacher who quotes a verse in an Indonesian question does not think of its language, and without one a screen reader speaks the words as Indonesian, and the full stop stands at the wrong end. So the editor takes words in Arabic letters for Arabic as they come: it is the one language in those letters that a programme of `programmes/` examines, and the author corrects a wrong guess in the field that gives words any other language. Words in Latin letters could be of each of many, and Japanese and Korean ones stand in the right order without a mark.

- A sentence quoted whole often holds a name or a number, and an Indonesian one often begins with an Arabic word. A paragraph is therefore Arabic as a whole where it begins and ends in such letters and no other word in it begins with a small letter, as a name never does.
- Such a paragraph has the language itself, since its direction decides where its lines begin and its full stop stands, which a mark on all its words does not.
- What stood in a text before is never marked, so that a question opened and saved unchanged is the same.

*Alternative: the author gives each word its language.* A teacher of Arabic would take the four steps of an English word for each.

### Testing programmes

#### The unit is the demand

A testing programme is described as the demands it makes, and Provatia is measured demand by demand. Programmes share most of them: a time limit for each part serves TOEFL ITP, UTBK SNBT, and TOEFL iBT alike. A further programme then mostly names demands that already have a verdict.

The spec of the part that changes states the behaviour that meets a demand, and `specs/programmes/coverage` states only how demands are measured.

*Alternative: one test for each testing programme, passed or failed whole.* It would say that IELTS Academic fails, and not which of its demands, nor which other programmes fail for the same reason.

*Alternative: a spec of simulations that states every behaviour they need.* The behaviour of a result page would then live in two specs, and the next reader of `platform/results` would not find it.

#### What a simulation needs, a real examination needs too, and more

A demand of a format sheet or a journey sheet holds for the real examination as for its simulation, so Provatia meets it once. A real examination adds demands of delivery, drawn from what the owners publish of running it: a locked browser, the check of who sits, forms that keep items from being learned, and a report others can verify. Provatia meets those that a platform can meet without holding what it should not; the owner's licence decides who may run a programme's real examination.

*Alternative: simulations only.* A university that tenders the delivery of its entrance test could not use Provatia.

#### The same behaviour, not the same look

A journey sheet states what a candidate can do and what happens, and never how a screen looks. Where the owner's behaviour would shut out someone who uses a keyboard or a screen reader, or take time or an answer from a candidate, the demand is met with an exception: `programmes/demands.json` states what holds instead and why, and the coverage matrix lists them under "Exceptions". So is one whose behaviour would tell a candidate whether an answer is right, or publish a name, as a score board that moves with each answer does (decision "The score board shows entry numbers and released results alone").

*Alternative: screens that copy the owner's.* They would take the owner's design and marks, and bind Provatia's interface to one a third party changes at will.

*Alternative: a setting that holds the end while a question is flagged.* The flags would become part of the attempt, saved, restored, and shown to staff, through the kernel, the assessment platform, and the player, for one programme.

#### What Provatia leaves out, and why

Each of these is recorded `outside` in `programmes/demands.json`, which names its row here:

| Left out | Because |
|---|---|
| Delivery without a connection to the installation | The answer key and the clock would sit on a machine in the room, where whoever takes or watches the examination can read and change them |
| Fingerprints, faces, and a birth date typed at the start | An invigilator checks who sits against the photo the organisation holds |
| Recordings of the candidate's camera or screen | A programme that proctors at home links a proctoring service of its own |
| A practical test or an interview that a person holds, in a room or by video | Its score enters as a score from elsewhere (decision "A score from elsewhere is held with the entry"). The simulations of IELTS hold no Speaking, which is such an interview; an answer spoken to a prompt, as in TOEFL iBT, is recorded |
| A clock that stands still until the candidate's browser has opened a question | Whoever holds the browser could hold the time. An invigilator gives more time to a candidate whose connection failed |
| Registration, booking, payment, documents, and who may register again | They stay in the owner's portal, from which candidates are imported |

*Alternative: leave them out of `demands.json`.* The coverage matrix would show a programme whole while its owner asks for more.

#### The owner's publications are the sources, and the practice demands are named apart

A value cites what the owner publishes, on one of the owner's hosts, a host below one of them, such as `data-jdih.menpan.go.id`, included. `programmes/README.md` names the owners of each testing programme, and its format sheet their hosts.

A demand of running a real examination cites the owner's rules of conduct, such as the technical guide of TKA, or the developers of Safe Exam Browser. A journey sheet cites the owner's free practice material, tutorial, or handbook. Material behind an account is read only after the owner of the repository agrees, as `AGENTS.md` "Deciding" asks of an account, and what could not be read is listed in `programmes/README.md`.

Four demands are of practice tests, and no owner makes them: a candidate starts without an invigilator, reads the correct answer and an explanation of each question afterwards, and sees their rank. They stand in `demands.json` with the source `practice`, and a programme's sheets do not name them; the matrix shows them in a column of their own.

*Alternative: news reports and tutoring sites.* They disagree with one another, and none says which edition it describes. A fact found only there is recorded as unconfirmed in `programmes/README.md`, and is no value of a sheet and makes no demand (`specs/programmes/coverage` "Placeholder values").

#### A sheet states one edition

A format sheet states the edition it describes, such as the regulation or the day from which the owner's format holds, and is replaced when the owner changes the format. Where two documents of the owner disagree, the sheet follows the later and records the other.

*Alternative: a directory for each year.* No one has asked to simulate a format that is no longer set.

#### A testing programme is named, and no work of its owner enters

A directory, a sheet, and the matrix name a testing programme by the name its owner gives it, since a citation of the owner's document names it anyway. The titles of parts and sections and the labels of scores are the original's. No logo, question, passage, recording, or screen of an owner enters the repository (`specs/programmes/coverage` "Reference simulation holds nothing of the owner"). The lawyer whom `docs/releasing.md` "Licences" names reads this use of the names before the first release.

A template stands in a product that is sold, so it is named by what its test is for, such as "Korean for working in Korea", in `programmes/templates.json`, which also lists the marks that no name of a template holds. The author titles the test. Whether a template may one day show the name of its programme is a question for that lawyer.

*Alternative: neutral names of the directories, such as `english-proficiency-a`.* A reader could not tell which format a sheet describes without opening its citations.

#### Sheets are data, and the matrix is generated

A sheet is a JSON file. `tools/provatia-programmes` reads the citations and the demands from it, and writes the reference simulation, the test template, and the matrix, which shows the verdicts and placeholders of each programme.

The types into which the tool reads a sheet are the one statement of its members, for a reader too, and refuse a member they do not know, a value they do not take, and a value without a citation or a reason, each with its file, its JSON Pointer, and what may stand there. The two sheets of a programme cite the same documents, so the format sheet lists them once, by a key, and the journey sheet cites those keys.

The sheets and the runs of a programme change together, so they sit together in a directory of the programme's own.

*Alternative: JSON Schemas beside the types.* An editor could judge a sheet while it is written, but each member would be stated twice, in its schema and in its type, and the tool could still read less than the schema allows, or more.

*Alternative: sheets as Markdown tables.* A check could not tell a value from its citation, and the matrix would be a second copy that someone keeps by hand.

#### A reference simulation is written from its format sheet when it is taken

The repository holds the sheets alone, and whatever takes a reference simulation has a command write it first: for each kind of question the sheet names, one item written for this repository, repeated to the sheet's count with its number in the title, and a tone or a drawn image where the programme plays a recording or shows a figure. Each item is a file of its own, and its best option moves from A on, so that a run knows the best answer to each without the package telling the candidate. The format sheet and the writer hold what the programmes need, such as weights for each option or a lookup table, each shown by a script of a programme or by a test of the writer. Where an owner keeps a table to itself, such as the scaled scores of TOEFL ITP or the routing cut of TOEFL iBT, the package carries a placeholder that the format sheet marks as one, with its reason (`specs/programmes/coverage` "Placeholder values"). Whoever has the table replaces it in the package before the import, since an imported test has no assembly to change (`specs/platform/test-assembly` "Imported test").

*Alternative: the reference simulations in the repository.* They are 3,000 files that nobody edits, to write again whenever a sheet or the writer changes, and one left behind would be older than its sheet.

*Alternative: questions written one by one.* They would take most of the work and measure nothing more, since a demand concerns the form of a question and not what it asks.

#### Two kinds of run

| A demand about | Is shown by | Because |
|---|---|---|
| Structure, time, moves, and scores | A script in the format of a runtime fixture without citations, in which a step may answer whole sections by letters: `provatia-programmes` writes these out, and the library `provatia-conformance` runs it through the runtime adapter of `conformance/README.md` | The script states the time of each input, so a part of 55 minutes ends in a test of milliseconds |
| What a candidate sees and does, entry and results included | A suite of `tools/end-to-end`, through the assessment platform | Only a browser shows that a recording starts by itself, or that a question list marks what is answered |
| What several candidates' answers do to one score or rank | The same suite, with several candidates | A script holds one candidate's session |

*Alternative: every demand through the player.* No test waits for a fixed time (`CONTRIBUTING.md` "Tests"), and UTBK SNBT lasts 195 minutes (Panitia SNPMB, "Informasi SNPMB 2027", p. 23).

#### A verdict is recorded, and the check holds it both ways

`verdicts.json` gives each demand `met` or `unmet`, and for `unmet` what was observed. Every run is run, and fails the check when it disagrees with its verdict, so the change that meets a demand records it as met in the same commit. The two halves run where their needs are met. `pnpm check`, which needs neither a database, a browser, nor a running kernel (`scripts/check.sh`), reads the sheets and the list of demands, and checks their citations, that each reference simulation can be written from its format sheet, and that the committed matrix is the one generated from the committed verdicts. The suite `simulations` of `tools/end-to-end`, which CI runs with the kernel, the assessment platform, and Chromium, runs every run of both kinds and fails on a disagreement.

The suite records the result of each run in a browser and gives them to `provatia-programmes run`, which judges every verdict in one place, and fails on a run that did not run. The check fails on a demand that a sheet names, or a practice demand, without a verdict, so that no programme leaves the matrix unseen. A run of an unmet demand looks for what the spec that meets it states, and fails once its expectation has waited in vain; the commit that meets the demand changes the run where the spec's words differ.

*Alternative: leave the failing runs red, or skip them.* A red check hides the next failure, and a skipped run is never looked at again.

### Verification

#### Each unit has an independent check

| Unit | Check |
|---|---|
| `provatia-qti` | The writer's output against the XSDs with `xmllint`; `provatia-conformance check`, which holds the model to the elements and attributes of the XSD; the MathML and SSML declarations against `xmllint`; the round trip over the pinned `qti-examples` corpus, less the documents `conformance/corpus-exclusions.tsv` lists with a reason |
| `provatia-qti-runtime` | Conformance fixtures; property tests of determinism and restore; a committed corpus of serialised sessions every later build restores unchanged |
| `provatia-qti-package` | Export then import equality; hostile archives built by its tests |
| The three services | A test per spec scenario, which acts, asserts, and arranges through the public surface (`CONTRIBUTING.md`, "Tests"); every response validated against the generated description; every endpoint called with another tenant's or organisation's identifiers; a staff endpoint's test makes the request that its screen makes; tests that count statements and requests at two sizes of what they serve (`CONTRIBUTING.md`, "Efficiency") |
| The CAT client | `provatia-test-cat-engine`, which implements the binding, with delays, errors, and invalid answers |
| The LTI tool | `provatia-test-learning-platform`, built from `provatia-lti`; a run against saLTIre ([Checks by hand](../../../../docs/testing.md#lti-tool-against-saltire)) |
| The attempt controller | Tests against a scripted kernel and a real one, with and without a DOM, offline, refused, and with the tab closed |
| Components and interfaces | Rendering fixtures in a browser against a kernel; visual tests over each gallery; checks that styles use tokens alone and each gallery shows every state; axe-core, a keyboard-only run, and a screen reader run; for each screen, the screen check of `docs/testing.md` "What shows that a part is done" |
| The whole | `tools/end-to-end`: a launch through the LTI tool; attempts that a client starts through the API and a candidate takes in the player; an examination through both interfaces, from a package to a released result; and each reference simulation, as its candidates take it, and by the keyboard alone and by touch |
| Budgets | The checks of `performance/` |

`scripts/check-scenario-coverage.ts` fails on a scenario of a spec that no file outside `openspec/` names as `<spec>#<title>`.

*Alternative: rely on code review.* With one maintainer, review is the scarcest resource.

#### Budgets are chosen before they are measured, and measured from the first item on

The budgets are requirements: `specs/kernel/performance`, `specs/platform/performance`, and `specs/player/performance` state the numbers. A budget missed is a cause to find; it is never raised to what was measured. A budget is a ceiling, and the work is made as small below it as it can be. What a test counts, statements, rows, bytes, and code, is then held at the count measured, with a margin stated beside it, so that growth fails CI; a smaller count lowers it, and only a change of the spec raises it. A timing budget stays as chosen: it is measured by hand on whichever machine reproduces the reference environment, and a margin over one machine's time would fail on a slower one.

| Budget | Source |
|---|---|
| Kernel latencies | The 100 ms in which a person perceives a response as immediate (Jakob Nielsen, *Usability Engineering*, 1993, chapter 5), but starting and completing, which happen once an attempt and do the most work |
| Kernel rates | The proportion in which an attempt makes each request: retrieving and saving at every item, moving and submitting less often, starting and completing once |
| A waiting read of the event log, 1 second | The limit within which a person's flow of thought is not interrupted (Nielsen, as above) |
| The import of a package's largest documents, 10 seconds | The time that another import waits for its turn before it is refused (`specs/kernel/content-repository` "Waiting for content's turn") |
| Access codes accepted, 75 a second for 60 seconds | The rate at which an instance starts attempts, so entry is not the narrower step; the 99th percentile of 50 ms is a navigation's, a request of like work |
| 1,000 entries admitted, each shown the start page within 15 seconds, and their starts, made within 10 seconds, each answered within 5 | Two kernel instances start 150 attempts a second, more than 1,000 starts within 10 seconds ask; 15 and 5 seconds are chosen |
| The same room finished together, by `ends_at` or a close, each end page and each entry within 60 seconds | The 60 seconds in which `specs/kernel/performance` "Simultaneous end" completes the attempts, so the assessment platform, which learns each completion from the kernel's log, adds no wait a person would notice |
| The player's reference device | Lighthouse's fourfold slowdown of a mid-tier mobile device, calibrated by measurement on a faster host (`specs/player/performance` "Calibration rate"; Lighthouse, `throttling.md`) |
| First item shown in 2.5 s; next paint within 200 ms | What Core Web Vitals rates good for Largest Contentful Paint and Interaction to Next Paint |
| Code loaded first, and each later part | Chosen at 60 kB and 20 kB, 0.3 s and 0.1 s at the device's 1.6 Mbit/s, leaving most of 2.5 s to round trips and the slowed processor; held at the size measured and 1 %, rounded up to 100 bytes, which a change of a file's hash may shift and no component fits in |

A latency or a rate of the reference environment is asserted by a measurement, run by hand with `node performance/measure.ts`, and a deadline that a spec gives an act by its test; what a count can show, statements, rows, and bytes, is a test that CI runs.

*Alternative: measure after the features are complete.* A storage design that fails its budget would be found after everything was built on it.

#### The reference environment is container limits

Each container of the reference environment (`specs/kernel/performance` "Reference environment" and `specs/platform/performance` "Reference environment of the assessment platform") has what its budgets are met with:

| Container | CPUs | Memory | Set by |
|---|---|---|---|
| Kernel instance | 0.5 | 640 MiB | 10,000 waiting candidates, and four imports of 120 MB at once |
| The kernel's PostgreSQL | 1.5 | 1 GiB | Saves at the budgeted rate of two instances, below half of its CPUs |
| Assessment platform instance | 0.5 | 256 MiB | 1,000 waiting candidates, and the 19 MiB of each password hashed |
| The assessment platform's PostgreSQL | 0.5 | 512 MiB | 4,500 entries in a minute |

Two instances of each service and both databases are pinned to the cores of a machine of 4 CPUs of one core type, which k6 and nginx share (`performance/README.md`), so a development machine reproduces it; on cores of mixed types a run cannot be repeated. PostgreSQL's write-ahead log is kept in memory, since the disk of a development machine's virtual machine can stall a flush for up to 1.44 s (`performance/environment/compose.yaml`); `docs/installing.md` says how an operator measures the flush of their storage. An operator gives a kernel instance more, as `docs/kernel.md` "Capacity" adds up.

*Alternative: a machine of a cloud provider, named by its type.* Whoever repeats a measurement would need an account with that provider, and pay for each run.

## Risks / Trade-offs

What threatens an examination or a person's data stands in `docs/threat-model.md`, with what remains of it under "Limits".

| Risk | Mitigation |
|---|---|
| The scope is large for one maintainer | Each unit has a check that does not depend on reading its code, and what needs a person each day, such as advisories, is watched by a workflow |
| The player and the staff interface are large and hard to check automatically, and there is no designer | Each interaction is built against its rendering fixture; each control in a gallery before a screen uses it; `docs/interface-design.md` decides the look once |
| Capacity above what the test hardware runs is calculated | From the measurements `docs/kernel.md` "Capacity" cites |
| QTI is ambiguous in places | Fixtures cite their passage, and the interpretation record states each reading |
| CAT 1.0 or PNP 3.0 is revised | CAT is confined to the runtime's stage inputs and the client, PNP to one model type |
| Admission is a client's | The kernel keeps one open attempt per candidate per delivery, and refuses a tenant a second client that starts attempts (`specs/kernel/access` "One client that starts attempts") |
| A second public API to keep compatible | Both follow `specs/services/api-conventions`, share `provatia-api`, and are generated and checked alike |
| The two databases restored to different moments | `docs/operating.md` backs up and restores every database of an installation as of one moment, and its object store after them |
| The sealing key of a service is lost | A command of each records another; `docs/operating.md` says how each secret is replaced, and that the quit password of a published examination is not |
| A sheet cannot record how taking a programme feels | Accepted: a statement cites the owner, and nothing from a person who has taken a programme is recorded yet. What one finds in its simulation is looked for in the owner's documents, and is unconfirmed in `programmes/README.md` where they do not show it |
| Two demands that hold alone fail together, such as a recording inside an adaptive stage | TOEFL iBT, which combines them, is simulated |
| A browser refuses the microphone, or records in a format another cannot play | The interaction says so before the preparation starts; the marking screen plays the formats of the browsers that `docs/player.md` supports |
| The Conformance Certification Guide changes | The list of features is read from the pinned guide, so a new one fails the check that holds them |
