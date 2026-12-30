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
- An audit of the whole goes as [Auditing](docs/auditing.md) says.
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
