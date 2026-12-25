# Testing

How to run the checks and the tests, what they need, and which committed files are generated. CI runs the same commands (`.github/workflows/ci.yml`), of each those [whose outcome a change can alter](#in-ci). The advisories of the dependencies are read when these change, and once a day besides (`.github/workflows/dependencies.yml`); GitHub ends the daily runs of a public repository in which nothing has happened for 60 days, and tells whoever last changed their time when one fails ([Events that trigger workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule)). `act push --job <job>` runs a job locally. A job whose browser tests failed on GitHub keeps their pictures and traces, and the logs of the services, as an artifact for 7 days.

## Commands

| Command | Runs | Needs |
|---|---|---|
| `pnpm check` | Every check that needs no service: formats, lints, types, documentation, the specs, the licences and the layers of the crates, the conventions of `scripts/check-*.ts`, and the [testing programmes](../programmes/README.md#commands) | `pnpm install` and cargo-deny |
| `cargo test --workspace` | The Rust tests, but those against a running kernel | The [local services](../local-services/README.md), the two variables of [Configuration](#configuration), `xmllint`, the sources that `conformance/fetch-sources.sh` downloads, and the fonts that `crates/provatia-platform/fonts/fetch-fonts.sh` downloads, in which the assessment platform's tests draw score reports |
| `pnpm -r test` | The npm packages' tests, but those against a running kernel | `pnpm build`, and Chromium, with Firefox and WebKit for the font of formulas, which `pnpm exec playwright install chromium firefox webkit` installs. On macOS, Chromium asks the system for a microphone even for its fake one, which the tests of the recording interaction use: the terminal they run from needs access to the microphone (System Settings, Privacy & Security, Microphone), or they wait for it to the end of their time. On macOS they also play the recordings of the staff interface's tests in WebKit |
| `pnpm test-with-kernel` | Every suite [against a kernel](#suites-against-a-kernel), which it builds and serves; or those named after it, such as `pnpm test-with-kernel packages/player tools/end-to-end/launch`; or a command, such as `pnpm test-with-kernel pnpm --filter @provatia/player test-screen-reader` | What `cargo test --workspace` needs but the two variables, `pnpm build`, Chromium and WebKit, which `pnpm exec playwright install chromium webkit` installs, curl, jq, and zip. On macOS, the access to the microphone that `pnpm -r test` needs, for the device check of the candidate pages |
| `pnpm test-public-api` | The same suites, or those named after it, against the kernel's release image, whose database no address of the host reaches | As above, and Docker with host networking |
| `pnpm test-installation` | The three services installed from their release images, a learner's launch, the first sign-in of an administrator, the bounds of the proxy, and an upgrade and the loss of a database server while candidates answer ([Installation](kernel.md#installation), [Losing a machine](kernel.md#losing-a-machine)) | Docker with host networking, `pnpm build`, cargo, curl, jq, zip, and OpenSSL |
| `pnpm test-local-start` | `pnpm serve-local` from a clean checkout, and what it prints, used in a browser ([Local start](kernel.md#local-start)) | Docker, Chromium, curl, jq, and zip |
| `scripts/test-gallery.sh packages/player-components` | The [visual tests](../packages/player-components/README.md#tests) of a gallery, in the container image that took its screenshots, which `scripts/gallery-image` builds; also of `packages/staff-interface`, and of the [candidate pages](../packages/candidate-interface/README.md#tests), `packages/candidate-interface` | Docker, `build-gallery` of the package, `pnpm build` for the candidate pages and the [staff screens](../packages/staff-interface/README.md#tests), and, for the first build of the image, a connection to Ubuntu's archive |
| `git ls-files -z '*.sh' \| xargs -0 shellcheck` | The shell scripts, which `pnpm check` leaves to CI | ShellCheck |
| `cargo deny check`, `pnpm audit`, `pnpm audit deprecations`, `gitleaks git .` | Advisories, licences, and layers of the crates; advisories of the npm packages; those marked deprecated; secrets in the history | cargo-deny, a connection to the npm registry, and gitleaks |

The commands of the [conformance suite](../conformance/README.md#commands) and of [performance](../performance/README.md#measuring) are with them.

## What shows that a part is done

A task names these checks by their names:

| Check | Of | Shows |
|---|---|---|
| Input | An interaction | Its [rendering fixtures](../conformance/README.md#rendering-fixtures) pass by pointer, by touch, by keyboard, and through its equivalent without dragging where it has one |
| Component | A component | Its gallery entry shows each state that `specs/player/design-system` "Component gallery" lists, or says why it has none; its visual test passes in the light, dark, and high-contrast themes; axe-core finds no violation; and `pnpm check-component-styles` and `pnpm check-gallery` pass |
| Screen | A screen | Playwright performs each of its operations by keyboard alone; axe-core finds no violation of WCAG 2.2 level A or AA in the three themes; nothing scrolls sideways at 320 CSS pixels; every string shows in English and in Indonesian; and every request is one the API description names |
| Growth | An operation | On collections of two sizes, the larger sends no more statements and no more requests to another service; and an element of a list takes no more than its texts and 512 bytes |
| API | An operation of the assessment platform | Every response its tests receive validates against the API description, and its page of `docs/platform-api/` shows it with a request and a response that run in CI |
| Record | An operation of the assessment platform | An accepted request leaves its audit record and, where it has an event type, its event; a refused one leaves neither |
| Repeat | A request that changes the kernel | With the assessment platform made to fail between the kernel's answer and its own commit, the request sent again has the effect of one, in both services |

The screenshots of a visual test are taken in the container alone, since each system draws text its own way. Where the container cannot run, the other parts of the check are run, the task stays unticked, and the hand-over names the screenshots to take.

## Configuration

| Variable | Value |
|---|---|
| `PROVATIA_TEST_DATABASE_URL` | A PostgreSQL server for the tests, with a superuser: `postgres://provatia:provatia@127.0.0.1:5433/postgres` of the local services. Each test creates a database of its own there and removes it. One test of each service migrates and uses it as an owner who is no superuser |
| `PROVATIA_TEST_S3_ENDPOINT` | An S3-compatible service without authentication: `http://127.0.0.1:8334` of the local services |
| `PROVATIA_TEST_OBJECT_STORE` | Where the kernel's tests keep objects when a test does not say: `filesystem`, the default, or `s3`. CI runs both when the kernel itself changes |
| `PROVATIA_TEST_DATABASE_CLOCK_SHIFT` | How far the clock of each test's database, and of each of a run against a kernel, stands from this computer's, such as `60 s` or `-60 s`: the services read both clocks, which differ where the database runs on another computer. No shift when not set |
| `PROPTEST_CASES` | How many cases each property test runs: 256 when not set; 60 of the kernel's sequences of requests, each checked against a [model of an attempt](../crates/provatia-kernel/tests/kernel/attempt_model.rs); and 2 of its `adaptive_sequences`, whose CAT engines fail, and `rescoring_sequences`, each case up to 16 attempts or 12 deliveries at once. A longer search names one of them, as in `PROPTEST_CASES=40 cargo test --package provatia-kernel --test kernel adaptive_sequences`, which takes some minutes |
| `PROVATIA_TEST_SEQUENCES` | How many sequences of steps the [attempt controller's test over an unreliable network](../packages/attempt-controller/test/unreliable-network.test.ts) draws: 500 when not set |

`pnpm test-with-kernel` needs none of these, and sets the variables its suites read, which `scripts/test-with-kernel.sh` holds.

Runs against a kernel go on at once, each with a kernel, databases whose owners are no superusers, as in an installation, and a [test CAT engine](../tools/provatia-test-cat-engine/README.md) of its own, on ports the system assigns. The adaptive content names the engine at its default address, and the suites import it with the base URL of their run's engine, `PROVATIA_TEST_CAT_ENGINE_URL`, in its place. The kernel's log is in a temporary directory of the run, removed when the run ends; a run that fails prints the log's last 50 lines first. A run that is killed leaves its databases and their owners, whose names begin with `provatia_test_` or `provatia_run_`, and the next run of the same kind removes them: each run holds an advisory lock on its name while it goes on, so a run whose lock is free has ended. The local services let the server take 1,000 connections: a kernel test holds 45 at most, and as many tests run at once as the computer has processors.

## In CI

`scripts/changed-parts.ts` names what each job runs, from the files that changed. What needs a crate or an npm package is read from the manifests, and what else a job reads stands in the script. A file that nothing there holds, such as `Cargo.lock`, runs everything.

| Change | Runs |
|---|---|
| Any | The checks of the documents and the specs, and the secret scan |
| Code | `pnpm check`, with the lints of the crates when one of them is concerned |
| A crate | Its tests, those of each crate that needs it, and the suites, the installation, and the local start that run one of these |
| The kernel | Its tests, on an S3 store too, and everything that runs a kernel |
| An npm package | The same as of a crate, and the galleries that show it |
| Tests alone, or their screenshots | These tests |
| A document that a test reads, such as an API guide | That test |

The suites against a kernel are shared among as few machines as keep each under about 30 minutes, by the minutes that `scripts/lib/suites.sh` gives each: correct these when a suite grows. Those of the LTI tool and the assessment platform run against the release image, since they are what shows that a service reaches the kernel through its API alone.

On a laptop, `act push --job <job> --container-options --volume=/tmp:/tmp` runs one job. The installation's job gives certificates that it wrote in `/tmp` to a container beside its own, which finds them only when both see the same `/tmp`. act takes that option on the command line, and ignores it in `.actrc`.

## Suites against a kernel

`scripts/lib/suites.sh` lists them, each by its path.

| Suite | Checks |
|---|---|
| `scripts/test-kernel-api-guide.ts`, `scripts/test-platform-api-guide.ts` | Every shell block of the two API guides, in order, each printing the output its page shows after it |
| `test-kernel` of the [npm packages](../packages/) | The client, the attempt controller, the components, the player, and the pages of both interfaces, in a browser whose page has another origin than the kernel |
| [`tools/end-to-end`](../tools/end-to-end/README.md) | A launch through the LTI tool, answered and scored; attempts through the API alone, with templates, adaptive sections, interventions, rescoring, and erasure; an examination held through both interfaces, from its content to its released results; and each reference simulation of `programmes/` taken as its candidates take it, with every verdict judged against its runs |
| `against_kernel` of `provatia-kernel-client`, `provatia-lti-tool`, and `provatia-platform` | What each does with a real kernel, and that it sends only requests the API description documents |

## Promises of an API

Every answer a test of the kernel or the assessment platform gets is checked against the API description: its status, its header fields, its body, and its problem code. An answer that the description leaves out fails the test, as does a required member or a header field that the answer leaves out. What no test asks for is found by recording the exchanges, at an absolute path to which each run adds:

```sh
export PROVATIA_RECORDED_EXCHANGES=/tmp/kernel.jsonl
cargo test --package provatia-kernel --test kernel
node scripts/report-api-coverage.ts docs/kernel-api/openapi.json "$PROVATIA_RECORDED_EXCHANGES"
```

Each line of the report is a promise: a status, a problem code, a header field, or a member of an operation, `met` or `missing`, and the tests that asked for it. `met` says that a test got such an answer, and the test itself what it must hold.

## Screen reader run

The run checks what VoiceOver says of the player, for `specs/player/accessibility` "Keyboard and screen reader operation" and "Content alternatives exposed", and of the interfaces of the assessment platform, for `specs/platform/candidate-interface` "Accessibility of the candidate pages" and `specs/platform/staff-interface` "Keyboard and screen reader operation". Guidepup drives VoiceOver and Playwright the browser, from `test/screen-reader/` of [`@provatia/player`](../packages/player/README.md#tests), [`@provatia/candidate-interface`](../packages/candidate-interface/README.md#tests), and [`@provatia/staff-interface`](../packages/staff-interface/README.md#tests), and from the suite [`screen-reader`](../tools/end-to-end/README.md#screen-reader) of the end-to-end tests:

| Test | Checks |
|---|---|
| Each interaction of the sample test | In the complete player, against a kernel, the keys a candidate presses to reach each interaction's controls and give a response, and what VoiceOver says after each: the name, role, and state of the control reached, a choice's place in its set, and, once the control is reached again after the response, its new state |
| The image and the choice of the rendering fixture `alternative-text/image-and-choice-label` | The item renderer alone shows the fixture's item, and VoiceOver, moving through it, names the image by its alternative text and the choice by its `aria-label` |
| A break | In the complete player, against a kernel, a candidate takes a break and returns with the keyboard, and VoiceOver says the control, that the attempt is on a break and its time stands still, that the last minute of the break has begun, and the question once they are back, for `specs/player/shell` "Break by keyboard and screen reader" and "Last minute of a break" |
| Entry to an examination | On the candidate pages, a candidate enters their access code with the keyboard, and VoiceOver says their name and that they are waiting, and, once they are admitted, that their examination is there |
| What the reference simulations add | On the candidate pages, a test for each behaviour a [reference simulation adds](../tools/end-to-end/README.md#screen-reader) |
| Text of a question | In the staff interface's gallery, VoiceOver says the name of each button of the text editor as the arrow keys reach it, and the name of the text |
| Admission | On the invigilation screen, VoiceOver says the reference and the name of a waiting candidate as the arrow keys reach them, and the button that admits them, which the invigilator presses with the Space key |

VoiceOver runs only on macOS, speaks aloud, and reads the window in front, so the run is never part of CI. The player's part took 5.6 minutes on macOS 27, and that of each interface under 1 minute. It runs one test at a time in a browser window that must stay in front, and the keyboard and pointer are left alone while it runs. No other browser test runs on the machine meanwhile: VoiceOver can turn to its page, also when that browser has no window, and the run then fails with phrases of that page. Guidepup starts VoiceOver with the portable preferences of its disk image and turns it off when each test ends, failed or not. It gives macOS 5 seconds to take the request to start VoiceOver: a test that fails with "VoiceOver cannot be started" is run again. VoiceOver also reads the notifications macOS shows, which a failure then prints among the phrases, so a Focus of macOS that silences them is on while the run lasts. The phrases the run expects are those VoiceOver speaks on macOS 27 with those preferences, each matched on its name, role, state, and place; another version of macOS or of the disk image may word them otherwise, and the expected phrases are then revised from those the failure prints.

Once per machine, from `packages/player`, with the terminal or editor the run starts from:

```sh
pnpm exec guidepup setup --macos-ignore-tcc-db
pnpm exec guidepup install voiceover
```

The first writes VoiceOver's preferences, and opens VoiceOver Utility to ask for "Allow VoiceOver to be controlled with AppleScript" when it is off; with `--macos-ignore-tcc-db` it leaves macOS's privacy database as it is. The second downloads the preferences disk image of the installed `@guidepup/guidepup` for the machine's macOS version. The app the run starts from needs, in System Settings, Privacy & Security, Accessibility, and Automation of System Events and of VoiceOver; macOS asks for each on first use. Then, one after another:

```sh
pnpm build
pnpm test-with-kernel pnpm --filter @provatia/player test-screen-reader
pnpm test-with-kernel pnpm --filter @provatia/candidate-interface test-screen-reader
pnpm --filter @provatia/staff-interface build-gallery
pnpm test-with-kernel pnpm --filter @provatia/staff-interface test-screen-reader
pnpm test-with-kernel pnpm --filter @provatia/end-to-end test-screen-reader
```

## Checks by hand

The tests check everything Provatia controls. What only a person, or a device CI lacks, can show is checked by hand when a release or a new version of that device calls for it; no task waits for it.

### Safe Exam Browser

The tests check the configuration, its Config Key against the example of Safe Exam Browser's developer page "Config Key", the keys of each request, and the links of each page. A run in the browser itself shows that it sends keys the platform accepts, gives the device check the microphone, closes at the quit link, and before that only with the quit password. It has not been made yet: what the platform writes was compared with the sources of Safe Exam Browser 3.7.2 for macOS and 3.10.3 for Windows. It needs the platform [served locally](platform.md#commands) and [Safe Exam Browser](https://safeexambrowser.org/download_en.html) installed.

An examination taken in [Safe Exam Browser](platform-api/examinations.md#safe-exam-browser) opens on the computer that serves them, whose browser reaches both services at `127.0.0.1`: the configuration allows the addresses of `PROVATIA_PLATFORM_PUBLIC_URL` and `PROVATIA_PLATFORM_KERNEL_URL` alone, so another computer needs both variables at addresses it reaches.

1. In the staff interface, create an examination taken in Safe Exam Browser, admitted by an invigilator, and save its configuration, `examination.seb`.
2. In Safe Exam Browser's preferences, Open settings… loads the file ("Config File" of the [macOS User Manual](https://safeexambrowser.org/macosx/mac_usermanual_en.html)). Copy the Browser Exam Key its Exam pane shows into the examination, and publish it.
3. Enter a candidate's access code in another browser: its page links to the configuration as `seb://127.0.0.1:8082/…`, which opens Safe Exam Browser. Or open `examination.seb` itself.
4. Admit the candidate, then start, answer, and end. The end page's link "Leave Safe Exam Browser" quits the browser at once, with no question.
5. Enter another candidate, and quit the browser in the middle of the attempt: it asks for the quit password, refuses a wrong one, and takes the one the invigilation screen shows. Kill its process in the middle of another attempt, and open the configuration again: it is locked until the same password is typed. A person who tries this alone keeps the password at hand, since nothing else leaves the browser.

### LTI tool against saLTIre

A run against [saLTIre's emulator](https://saltire.lti.app/platform) shows the LTI tool with a learning platform that Provatia did not write. It needs the tool and the kernel served at public HTTPS addresses, with the planets test "Planets" of `content/planets`, three items out of 3. The last run, with saLTIre 3.3.2 on 2026-12-09, saw each flow complete:

| Flow | Done | Observed |
|---|---|---|
| Registration | The tool's message, login, and key set URLs entered in saLTIre's Security Model; `platform register` with saLTIre's Platform Details | Each side accepted the other |
| Deep linking | A user with the role `membership#Instructor` linked the open delivery, with 2 attempts | saLTIre verified the RS256 signature of the `LtiDeepLinkingResponse`: an `ltiResourceLink` with `scoreMaximum` 3 and the custom parameter `provatia_deep_link` |
| Launch | A user with the role `membership#Learner`, the custom parameter, and a line item. saLTIre does not launch the link it was given, so its parameter was entered by hand | The link was bound, and the player showed "Item 1 of 3" |
| Attempt | The three items answered, and the test ended | `result.finalized` with `SCORE` 3 |
| Score | | saLTIre's gradebook: 1 as a ratio, `Completed`, `FullyGraded`, with the event's time to the millisecond |

## Breaking the code

That a test fails without the code it covers is seen by breaking the code. For Rust, [cargo-mutants](https://mutants.rs) breaks each changed line in turn, and names what no test noticed:

```sh
git diff main > /tmp/changes.diff
cargo mutants --in-diff /tmp/changes.diff --package provatia-qti-runtime
```

A change that survives gets a test, or shows code that nothing needs. One that changes nothing a caller can see is left, and the commit says why. TypeScript is broken by hand.

## Tests that name what they cover

| A test of | Names it | Checked by |
|---|---|---|
| A scenario of a spec | `<spec path>#<scenario title>`, at the end of a line of a comment, or as a test's name | `pnpm check-scenario-coverage`, which asks for no scenario that only unticked tasks of its change quote |
| A reading of the standard ([interpretations](../conformance/interpretations.md)) | The identifier of the interpretation in a comment, such as `/// The test of interpretation INT-001 of the conformance suite.`, or in the `interpretations` of a fixture | `cargo run --package provatia-conformance -- check` |

## Generated files

A test or a check compares each with what its command writes:

| File | Command |
|---|---|
| `crates/provatia-platform/src/content/test_templates/written/` | `cargo run --package provatia-programmes -- write <programme>`, such as `skd-cpns` |
| `docs/kernel-api/openapi.json` | `cargo run --package provatia-kernel -- openapi > docs/kernel-api/openapi.json` |
| `docs/platform-api/openapi.json` | `cargo run --package provatia-platform -- openapi > docs/platform-api/openapi.json` |
| `packages/kernel-client/src/openapi.ts`, `packages/platform-client/src/openapi.ts` | `pnpm -r generate-types`, after the two above |
| `conformance/reports/` | [Conformance report](../conformance/README.md#conformance-report) |
| `crates/provatia-qti-runtime/tests/qti_runtime/corpus/` | `PROVATIA_WRITE_CORPUS=<fixture> cargo test --package provatia-qti-runtime corpus`, such as `submission/individual` |
| The screenshots of a gallery, `packages/*/test/gallery/screenshots/` | `scripts/test-gallery.sh packages/<package> --update-snapshots`, after looking at what changed |
| The screenshots of the staff interface's screens, `packages/staff-interface/test/pictures/screenshots/` | `scripts/test-gallery.sh packages/staff-interface --config test/pictures --update-snapshots`, after looking at what changed |
| `content/planets/images/`, `content/sample/`, and the media of the fixtures | `pnpm generate-planet-images`, `pnpm generate-sample-items`, and `pnpm generate-media` |
