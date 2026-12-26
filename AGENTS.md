# Working as an agent

What an AI agent needs in this repository beyond [CONTRIBUTING.md](CONTRIBUTING.md), which holds the standard, and the [glossary](docs/glossary.md), which holds the terms. Read both first.

## Finding your way

| To change | Code | Behaviour | Guide |
|---|---|---|---|
| QTI reading, scoring, or packages | `crates/provatia-qti*` | `specs/qti/` | The README of the crate, `conformance/README.md` |
| What every service does as a process, and what both APIs promise | `crates/provatia-service`, `crates/provatia-api` | `specs/services/` | The README of the crate |
| The kernel, and its clients in Rust and in TypeScript | `crates/provatia-kernel`, `crates/provatia-kernel-client`, `packages/kernel-client` | `specs/kernel/` | `docs/kernel.md`, `docs/kernel-api/` |
| What a candidate sees and answers | `packages/player-components`, `packages/attempt-controller`, `packages/player` | `specs/player/` | `docs/player.md` |
| How every interface looks | `packages/tokens` | `specs/player/design-system` | `docs/interface-design.md` |
| The LTI tool | `crates/provatia-lti*` | `specs/lti/` | `docs/lti-tool.md` |
| The assessment platform and its interfaces | `crates/provatia-platform`, `crates/provatia-authoring`, `packages/platform-client`, `packages/staff-interface`, `packages/candidate-interface` | The specs of `platform/` | `docs/platform.md`, `docs/platform-api/` |
| What an operator installs, configures, and does | `crates/provatia-service`, `installation/`, `Dockerfile` | `specs/services/` | `docs/installing.md`, `docs/operating.md` |
| Speed, memory, and capacity | `performance/` | The `performance` spec of each part | `performance/README.md` |
| Which testing programmes Provatia simulates | `programmes/`, `tools/provatia-programmes` | `specs/programmes/` | `programmes/README.md` |

A feature that starts with an author and ends with a candidate crosses several rows, from the bottom of the layers up: the QTI libraries, the kernel, the player, the assessment platform, its interfaces. What Provatia leaves out on purpose stands in the [proposal](openspec/changes/archive/2026-12-25-provatia/proposal.md) under "Not in this change", and in the [design decision](openspec/changes/archive/2026-12-25-provatia/design.md) "What Provatia leaves out, and why".

Before writing, read the spec, for a screen the [design](docs/interface-design.md) of the interfaces, then the code around the change, then one finished example of the same kind, and follow its form where it keeps CONTRIBUTING. Where it does not, CONTRIBUTING wins, even when every neighbour does otherwise.

## Working

- Run what you claim. Report a check as passed only with its output in front of you, and name what was not run.
- Show that a new test fails without the code it covers, then restore the code.
- State nothing from memory. Read the standard, the dependency's source, or its release page.
- Call a cause a cause once a measurement shows it. Before that it is a guess, and is written as one.
- Tick a task of a change when its check has passed.
- As many agents work at once as there are parts of the code that do not meet, each on a branch and in a worktree of its own, both removed once the branch has joined `main`. Who changes what is written down before they begin. What two of them share, such as an endpoint, a table, or a name, the specs state before either writes it, and whoever must change another's part tells that agent first.
- What is left to do stands in the `tasks.md` of its change, and what waits for a release in [Releasing](docs/releasing.md#release-state), or it is lost with the agent that knew it.
- Start, stop, and delete only what is yours. Ask before a push, a release, a message to a person or a service, or anything that cannot be undone.
- A commit has no trailer, `Co-Authored-By:` and `Signed-off-by:` included, even when a tool asks for one. No file and no commit message says that an assistant, a session, or a named person wrote or decided something: the repository reads as one team's work.

## Deciding

| When | Do |
|---|---|
| The documents leave a choice open, and no stated behaviour changes | Choose, and record it where the next reader looks |
| Two documents disagree, and one reading is clearly better | Correct the other in the same commit, and quote both in its body |
| Two documents disagree, and each reading gives up something a user would notice | Stop on that part, and ask with both passages and your recommendation |
| A check cannot pass, or a budget is missed | Keep the work on a branch, and report what fails |
| The code does less than a spec states | Mend the code. Narrow the spec only after asking, with the requirement and the code that falls short |
| It concerns a licence, money, an account, a secret, or people's data | Ask |

These wait for the owner of the repository:

| Decision | Until then |
|---|---|
| The review by a lawyer that [Releasing](docs/releasing.md#licences) names | Nothing is released |

## Before handing over

Read the whole diff as someone who wants to reject it:

1. Does a spec ask for it, and does a test fail without it?
2. What happens when it runs twice, at once, or half-way?
3. Does its work grow with data it does not return?
4. Is something like it already here, and is everything it replaces gone?
5. Is each file and line where a reader would look first?
6. Which document, comment, or diagram did it make false?
7. Did every check pass on this very state?

A rule that a change broke unseen gets a check in the same commit, when one is cheap. A rule that nobody can follow from these documents alone is a defect of the documents.

## Writing

Generated text has habits that a reader notices. Remove them:

- a sentence that announces, sums up, or praises what stands beside it;
- "not X but Y", three items where two are true, and the same pattern in every row;
- a comment that repeats the code, and a doc comment that repeats the name;
- an explanation of how the text was written, or of what it replaced;
- a rule, a case, or an option that nobody asked for.

## Auditing

An audit holds every tracked file against `CONTRIBUTING.md` and the specs, and leaves the repository better and smaller. Finding, mending, and refuting are the work of different readers, since whoever made a thing sees few of its holes:

| Step | Who | Does |
|---|---|---|
| 1. Machines | The lead | Runs every check and suite, and tools beyond them for dead code, doubles, and breaks that no test notices. What a machine finds is no reader's work |
| 2. Reading | One for each row of [Finding your way](#finding-your-way), one for what no row holds, and one for each craft, with its official guide open: product, assessment, Rust, TypeScript, CSS and HTML, SQL, interfaces, security and privacy, performance, tests, operation, writing | Reads whole files and uses the product, changes nothing, and writes down each finding |
| 3. Mending | One owner for each file | Groups the findings by cause and mends each where it is born, harms first |
| 4. Reading again | Somebody who built nothing of the branch | Reads it whole before it joins, and mends what is wrong in it |
| 5. Refuting | Somebody who did none of it | Takes statements called true and changed lines by chance, and tries to break each |

Every part is asked:

| Ask | Proof of a finding |
|---|---|
| What does a role still lack to finish its work, from the first day of an organisation to its last? | The step at which the work stops |
| Does each feature, setting, and decision still serve a demand of a testing programme, a standard, or the task of a role, and could the content, a default, or an existing feature serve it instead? | The trace that is missing, or the removal with every demand still met |
| Does each statement of a spec, a guide, and a comment hold, and each value of a testing programme in its owner's document as it stands today? | The statement beside the code or the source |
| What happens at the smallest, the largest, and the oddest value; twice, at once, taken back, half-way, and in each state of what it acts on? What is accepted, and cannot be finished later? | A failing test |
| Is a released score computed again, from what is stored, to the same number, and can it be explained to whoever contests it? | An answer whose score comes out otherwise |
| Who else holds the fact that changed, and who can reach, read, or change it? | The place that keeps the old fact, or a request that shows it |
| What does a person read when it loads late, fails, or a service is gone, with a keyboard, a screen reader, and a small screen, in either language? | The steps that show it |
| When a part fails, do the health, the log, the metrics, and the guide say what is wrong and what to do? Does a backup bring everything back? | The fault, brought about, with what each of them said |
| What grows, and with what? What does each action cost that it need not? | A count at two sizes |
| What can be deleted, merged, or left to the language, the database, or a dependency? Would you build it so today? | The removal, with every check passing |
| Is it where a reader would look first, does its name say what it is, and is what recurs done in one way? | Where you looked before you opened it |
| Which break does no test notice, and what does CI run for nothing? | The break that passed |
| How long does the smallest change take a newcomer, from a clean clone to seeing it work and to a green CI? | The steps with their times |

- A finding names the file and line, the rule it breaks or what it costs a user or a reader, and the mend. Without either it is a preference, and is left out.
- A finding is harmful when it gives a wrong result, leaks, loses work, keeps a person from finishing, or states what a reader would act on and is false.
- A part is clean when its reader names what they tried against it. That they saw nothing is no answer.
- Fix a cause everywhere it occurs, in one commit, with the check that would have caught it when one is cheap. Then list every place that states or reads what the mend changed: mends make new harms.
- Rewrite a module when that leaves less to read than mending it. Its specs and their tests pass before and after, unchanged. What scores, times, or admits is compared with the old code over random input before that goes.
- Keep a ledger outside the repository: the files read and by whom, what was tried, and each finding with its commit or the reason why it does not hold.
- An audit that mended a harmful finding is followed by another, of what it changed and what depends on that. The last is the one that finds none, with every file read and every check passing. State what was not covered.
