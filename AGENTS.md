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
- Tick a task of `tasks.md` when its check has passed. A part that only a later task can check moves to that task.
- As many agents work at once as there are parts of the code that do not meet, each on a branch and in a worktree of its own, both removed once the branch has joined `main`. Who changes what is written down before they begin. What two of them share, such as an endpoint, a table, or a name, the specs state before either writes it, and whoever must change another's part tells that agent first.
- What is left to do stands in `tasks.md` alone, or it is lost with the agent that knew it.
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

An audit compares every tracked file with `CONTRIBUTING.md` and the specs, and leaves the repository better and smaller. It goes in four waves, each on the joined state of the one before:

| Wave | Reader | Reads |
|---|---|---|
| 1 | Product, and architecture | Passes 0 and 5 over every package and directory, since they move what the others read |
| 2 | One for each row of [Finding your way](#finding-your-way), and one for what no row holds, such as the documents of the root, `scripts`, and `.github` | Every file of the row, whole, in every pass. The scoring of QTI, attempts, and access each have two, who do not know of one another |
| 3 | One for each craft: the OpenSpec documents as one change, assessment and the testing programmes, Rust, TypeScript with React and Lit, CSS and HTML, SQL, interfaces, security and privacy, performance, tests, operation and CI, writing | The whole repository by that craft, with its official guide open |
| 4 | Some who have mended nothing | What the others call clean, to refute it |

| Pass | Ask | Proof of a finding |
|---|---|---|
| 0. Product | What does a role still lack to finish its work, from the first day of an organisation to its last? Does each feature, concept, setting, and option trace to a demand of a testing programme, a standard of CONTRIBUTING, or a decision of a design? Could the content, a default, or an existing feature serve it instead? | The step at which the work stops, the trace that is missing, or the removal with every demand still met |
| 1. Truth | Does each statement of a spec, a guide, and a comment hold in the code, and each value of a testing programme in its owner's document as it stands today? Does each requirement have a test that would fail without it, and each behaviour a requirement? | The statement beside the code or the source, or the test that passes with the code broken |
| 2. Behaviour | What happens twice, at once, in the wrong order, half-way, at the limit, and when a service is gone? Is a released score computed again, from what is stored, to the same number? | A failing test |
| 3. Safety | Who can reach this, as what, and what could they read or change? | A request that shows it |
| 4. Size | What can be deleted, merged, or replaced by the language, the database, or a dependency? Does each check, option, and abstraction pay for itself? What must a person remember that a type, a check, or a generator could hold? | The removal, with every check passing |
| 5. Place and names | Is this where a reader would look for it first, and does its name say what it is or does? Does each package, directory, file, section, and function hold one thing, and does what changes together sit together? Is what recurs done in one way? | Where you looked, or what you took the name for, before you opened it |
| 6. Efficiency | What grows, and with what? What does each action, and an idle hour, cost that it need not? | A count at two sizes, or of what one action sends, reads, and writes |
| 7. Use | Can a person finish the task with a keyboard, a screen reader, and a small screen, in either language, and do they learn what went wrong? | The steps that show it |
| 8. Reading | Does a newcomer understand this in one reading, and would an expert of the language have written it so? | The sentence, and a shorter one; or the passage of the language's guide |
| 9. Development | How long does the smallest change take, from a clean clone to seeing it work, and to a green CI? Does CI fail for each thing that a change can break, and what does it run for nothing? | The steps with their times; a break that CI let pass |
| 10. Operation | When a part fails, do the health, the log, the metrics, and the guide say what is wrong and what to do? Does a backup bring everything back, and can a customer take out what is theirs? | The fault, brought about, with what each of them said |

- Keep a ledger outside the repository, and give its path to each agent: every tracked file with the passes that have read it, what was tried, and each finding with its commit, or with the reason why it does not hold. Whoever comes next goes on from it, and asks nobody.
- A finding names the file and line, the rule it breaks, of CONTRIBUTING or a standard it names, what it costs a user or a reader, and the fix. Without a rule or a cost it is a preference, and is left out. Confirm it before fixing it.
- A part is clean when its reader names what they tried against it. That they saw nothing is no answer.
- Before opening a module, write down from its spec how you would build it today. Rewrite it when that leaves less to read than mending it. The specs and their tests say what it must still do: they pass before the rewrite, and after it unchanged. A test that knows how the old code worked is rewritten first, to ask only what it does. What scores, times, or admits is compared with the old code over random input before that goes.
- Delete before improving. What stays is worth the work, and what goes needs none.
- Fix the cause everywhere it occurs, in one commit for each cause, and add the check that would have caught it when one is cheap.
- A finding is harmful when it gives a wrong result, leaks, loses work, keeps a person from finishing, or states what a reader would act on and is false. Harmful ones are fixed first, then waste, then style.
- An audit that mended a harmful finding is followed by another, of what it changed and what depends on that. The last is the one that finds none, with every file read in some pass and every check passing. State what was not covered.
