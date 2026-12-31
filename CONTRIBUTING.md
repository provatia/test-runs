# Contributing

How to change Provatia, and the standard every change meets. [README](README.md) says what Provatia is and how to run it, and the [glossary](docs/glossary.md) what its terms mean.

## Where the truth is

| Question | Answered by |
|---|---|
| What the product does | The specs under `openspec/`, with the scenarios its tests name |
| Why it is built so | The decisions in the `design.md` of each change under `openspec/changes/archive/` |
| How a change is made, and how good it is | This document |
| What an operation of an API takes, answers, and refuses, and what each value means | The OpenAPI description of its service, generated from the code, in `docs/kernel-api/` and `docs/platform-api/` |
| How to operate or use a part | Its guide in `docs/`, or its README. That of an API tells what no single operation shows |

Two of them that disagree are a defect. A fact is written in one of them, and the others link to it.

## The standard

When two of these pull apart, the earlier wins:

| | A change is | Which means |
|---|---|---|
| 1 | Correct | It does what the spec says, also when a request is repeated, a service fails, or two people act at once |
| 2 | Safe | No correct response, personal data, secret, or other tenant's data reaches anyone the spec does not name |
| 3 | Usable | Everyone can finish the task, with a keyboard, a screen reader, a slow network, or a small screen |
| 4 | Small | Nothing can be removed without losing something a spec requires |
| 5 | Efficient | It uses the least time, memory, and traffic that the first four allow |
| 6 | Consistent | It reads as if one person wrote the repository, at home in each of its languages |

It is done when every check passes, the documents it makes false are corrected, and a reader who looks for a way to break it finds none.

It follows the standards of its area:

| Area | Standards |
|---|---|
| Content and integration | QTI 3.0.1, AccessForAll PNP 3.0, and CAT 1.0, as [Conformance](conformance/README.md) reads them, and LTI 1.3, as the [LTI tool](docs/lti-tool.md#standards) takes it |
| Assessment | The Standards for Educational and Psychological Testing (AERA, APA, NCME, 2014), and the ITC guidelines on technology-based assessment 1.1, quality control 1.2, and test security 1.0, in what they ask of software that gives, scores, and reports a test. Equating and the search for alike answers are left to clients of the API, and validity, norms, and pass marks to the organisation |
| HTTP APIs | RFC 9110, problem details of RFC 9457, and the [conventions](docs/platform-api/conventions.md) that `pnpm check-api-conventions` holds |
| Rust and TypeScript | The Rust API Guidelines, and the lints and the strict compiler settings of the repository. No crate is published, so C-DEREF, C-EXAMPLE, C-METADATA, C-NO-OUT, C-QUESTION-MARK, and C-STRUCT-PRIVATE are not asked of them |
| Security | The [threat model](docs/threat-model.md), and OWASP ASVS 5.0.0 level 2 but for its [departures](docs/threat-model.md#departures-from-asvs) |
| Interfaces | WCAG 2.2 level AA, Nielsen's ten usability heuristics, plain language as ISO 24495-1 describes it in each locale, and the [design](docs/interface-design.md) of the interfaces |
| Operation | The Twelve-Factor App: configuration in the environment, logs as event streams, stateless processes |

## Principles

1. **The kernel holds only what cannot be built on its public API.** The player, the LTI tool, and the assessment platform use that API and nothing else.
2. **QTI is implemented here**, from its model to its rendering. Every other need takes an existing solution first.
3. **Only public sources.** Provatia is not a 1EdTech member. A fact about a standard comes from a public document, which is cited, and never from memory or from members-only material.
4. **The kernel decides content, scoring, and time.** The browser receives no correct response before the review policy allows it, and runs no part of the QTI runtime. A released score can be explained afterwards: what the candidate was shown, the answer, the key, each mark and correction, and the score they give.
5. **No dependency on one vendor.** Storage, telemetry, and sign-in go through open protocols.
6. **The repository is public.** No secret and no reference to a private service enters it.
7. **A change is quick to try and quick to judge.** One command starts the system, and one runs every check. CI runs all that a change can alter, and nothing else. What fails says what is wrong, where, and what to do.

## Making a change

```mermaid
flowchart LR
  spec["Revise the specs<br/>when behaviour changes"] --> fixture["Write the test<br/>or the fixture"]
  fixture --> code["Write the least code<br/>that passes it"]
  code --> remove["Remove what<br/>it made unnecessary"]
  remove --> check["Run the checks"]
  check --> review["Review the diff<br/>against this document"]
```

- **Plan.** A change of behaviour starts in the specs, by the rules of `openspec/config.yaml`. It opens an [OpenSpec](https://github.com/Fission-AI/OpenSpec) change under `openspec/changes/`, which is archived once `main` does what it says: its requirements move to `openspec/specs/`, its proposal and its design stay, and its tasks and its copy of the specs go. A correction that the specs already require needs none.
- **Branch.** A branch starts from `main`, never from another branch, and joins `main` within a day: a larger change is parted, each part whole by itself. Before it joins, it takes the latest `main`, and every test that it can alter passes on that state.
- **Check.** `pnpm check`, and the tests of what changed ([Testing](docs/testing.md)). CI runs what the change can alter.
- **Commit.** One piece of work, with its tests and documents. The subject is imperative and at most 72 characters; the body says why, and what the check showed.
- **Propose.** A pull request holds one change and passes CI. The review asks what breaks this document, and a finding names the rule.
- **Agree.** The author of a contribution from outside the team signs an agreement before it is merged. Its text is [still to be written](docs/releasing.md#licences), and until it stands, none is merged.
- **Report a vulnerability** as [SECURITY.md](SECURITY.md) describes, never in an issue.

## Less code

Code is a cost: each line is read, tested, and kept. Before writing some, take the first of these that serves:

1. Leave it out. No requirement needs it.
2. Let the content say it. What QTI can state is stated in the package, and what a PNP document can state in the candidate's, not in a setting.
3. Use what the repository has, and extend it when the need is the same.
4. Use the language, the database, or the browser.
5. Use a dependency, when it meets the [criteria](docs/dependencies.md#taking-one).
6. Write the least that works.

| Rule | Because |
|---|---|
| Each piece of knowledge is written once | Two copies drift. Code that looks alike and changes for different reasons is not a copy, and stays apart |
| An abstraction, an option, or a parameter arrives with its second user | Before that, its shape is a guess |
| What nothing uses is deleted, with its tests and its documents | Version control keeps it |
| A defect is fixed where it arises, never worked around where it shows, and its cause is sought in the rest of the repository in the same change | The next reader finds one cause and not two behaviours, and what went wrong once was often written twice |
| Nothing is kept for compatibility beyond [Releasing](docs/releasing.md#compatibility) | Before the first release there is nobody to break |
| A custom check or tool replaces no existing one, and catches something that happened | A check is code to maintain too |

## Code

**Boundaries**

- Input from outside is validated once, where it enters, with a bound on its size, depth, and number of entries. Inside, its type says it is valid.
- A value from a fixed set is an enum or a union, and an identifier has a type of its own.
- A request to another service, the database included, has a connect timeout and a total one. No transaction or lock is held across it.
- A value in a standard's syntax is read and written as the standard defines it.

**Failures and repeats**

- An error is handled once: returned with its context, or logged with its causes. One that is dropped has a comment saying why nothing is lost.
- What an operator must act on shows in the health, a metric, or the log, and the guide of the service says what it means and what to do.
- A rejected request leaves the state as it was.
- A fact that changes reaches whatever was computed, shown, signed, or sent from it before, such as a score, a rank, a report, or another service's copy: each is made again, or says that it is old. The design of the change names them.
- A repeated request has the effect of one. When a service commits after another has acted, its design says what happens if it fails in between, and a test makes it fail there.
- Every asynchronous operation is awaited, cancelled, or owned by something that cancels it.
- What is restored from storage is checked against the content it belongs to before it is used.

**Security**

- A log, a metric, a trace, or an error message holds no secret, no access code, and no name of a person.
- Content runs no script and opens no browsing context outside a sandbox.
- Every table of a tenant's data forces row-level security.
- A change that adds a way in, a secret, or a kind of personal data revises the [threat model](docs/threat-model.md).

**Interfaces**

- A screen meets WCAG 2.2 level AA, works by keyboard alone and at 320 CSS pixels, also with text at 200%, and is tested so.
- Text comes from the strings of a locale, and style from the design tokens.
- A choice that one value serves for everyone is a default, not a setting.
- A component has a gallery entry that shows each of its states.

## Efficiency

The work of a request does not grow with data it does not return. Each guide's Growth section says what does grow, and with what.

| Of | Rule |
|---|---|
| A request, and a page of a list | It sends the same number of statements, and of requests to other services, for one element as for a full page |
| A page of a list | It carries only the members its screens show |
| A query | It reads the rows it returns, through an index. Every index serves a query or a foreign key, and every foreign key to rows that are deleted has one |
| An idle instance | Its work does not grow with the number of tenants or organisations |
| Memory | A file or a long list is streamed, paged, or read a part at a time, and a cache is bounded by bytes |
| A page | It first loads only what its first screen runs. A hidden page asks for nothing |
| Typing, drawing, and timers | They send, store, and draw only what changed |

Tests count statements, requests, and bytes, so they run on any machine. Time is measured on the reference environment alone, as [Performance](performance/README.md#measuring) describes. An exception is stated in the guide with its reason.

## Tests

- A scenario of a spec has a test that names it, in a comment `<spec path>#<scenario title>`.
- One behaviour is proven once, at the lowest layer that can prove it. A higher layer shows that the parts meet.
- Every kind of fault is caught, and by one check: the cheapest that can see it, of a type, a constraint of the database, a lint, a script, a test, a picture, and a job of CI. Each stays for a fault that it alone catches. So a component's look is compared in its gallery, and the picture of a screen shows where the parts stand.
- A scenario states what Provatia does, which an automated test shows. What only a person, or a device that CI lacks, can show is a [check by hand](docs/testing.md#checks-by-hand), which no task waits for.
- A test's name is a sentence that states the behaviour, and its assertion is the exact outcome. One of a limit also shows that there was something to count, since nothing is within every limit.
- It fails when the code it covers is broken, which its author has seen.
- It waits for an event and never for a fixed time, retries nothing, and depends on no other test.
- It acts and asserts through the public surface, and arranges through it too, unless that takes longer than a test may, as an examination closed by its time, or needs a service that its suite runs without; a comment then says which. A stand-in for another service checks what it receives.
- A fixture for a standard comes before the code, cites the passage it is drawn from, and is recorded in `conformance/`.

## Names and layout

- One thing has one name, the one in the [glossary](docs/glossary.md), in the specs, the schema, the code, and the logs. Identifiers are in American English, as those of QTI and HTTP beside them are, and prose in British.
- A name says what the thing is or does, in those words: never the step of a plan that made it, a word that fits anything, such as `core`, `common`, or `utils`, nor an abbreviation the glossary lacks and no standard defines.
- The directory of a crate or an npm package has its name, without the scope `@provatia/`.
- A directory holds one kind of thing, and a file one responsibility. Files that change together sit together.
- Dependencies point one way: but for the tests of a crate, no crate or package needs one that needs it. What several subjects share imports none of them, and the QTI libraries know neither HTTP, SQL, nor a screen.
- A file opens with what it is for, unless its name and the comment of its first item say so. It goes from its public items to the private ones that serve them; in TypeScript a definition comes before its use.
- An item is no more visible than its users need.

| Name | Form |
|---|---|
| Executable, crate, npm package | `provatia-<what it is>`, `@provatia/<what it is>` |
| Crate or package of tests | `provatia-test-<x>` stands in for x, and `<x>-testing` holds helpers for tests of x |
| Environment variable | `PROVATIA_` for the kernel, `PROVATIA_LTI_` and `PROVATIA_PLATFORM_` for its two clients |
| Migration | `NNNN_<subject>.sql` |
| Event type, scope | `<resource>.<participle>`, `<resource>:<action>` |
| Error code of an API | `snake_case` |
| Custom element, token | `provatia-*`, `--provatia-<tier>-<name>` |
| Error | `<Subject>Error`, an enum of its causes by `thiserror`. Where a value stands beside every cause, such as a database's name, a struct of the value and the cause, whose enum is `<Subject>Failure` |
| Quantity | Its unit in the name: `timeout_milliseconds` |
| Bound | `MAX_` or `MIN_` |
| Storage function | `insert`, `load`, `load_by_<key>`, `lock`, `list`, `update`, `delete`, on the tables its module owns |
| DOM event | A past participle for what happened, `provatia-position-changed`; an imperative for a request, `provatia-navigate` |
| npm script | A verb, or a verb and its object: `check-types` |

The formatters, linters, and scripts that CI runs hold the remaining conventions, and say what is wrong and where.

## Writing

This holds for documents, comments, commit messages, and specs.

- Write for a reader in a hurry: the answer first, then the reason. Short sentences and common words.
- Show before you tell. Take the first of these that fits: a diagram for a flow, a structure, or a state; a table for items that share attributes; a list for separate points; prose for a reason.
- A comment says what the code cannot: a reason, an invariant, or a source.
- A design decision is cited by its title, in quotation marks, which CI looks up.
- State what is true now. History belongs to version control, and plans to `openspec/`.
- A number has its unit and its source. A cause has the measurement that showed it.
- A command or an example runs as written, and CI runs it where a machine of CI can. What none can is [checked by hand](docs/testing.md#checks-by-hand).
- Delete a sentence that a reader would not miss.
