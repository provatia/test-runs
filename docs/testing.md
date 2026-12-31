# Testing

How to set a checkout up for the checks and the tests, what each command runs, what shows that a part is done, and which committed files are generated.

## Setting up

A checkout needs what [the local start](../README.md#run-the-whole-system-locally) needs, [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), `xmllint` of libxml2, and OpenSSL. These commands then bring everything that the tests use, the [local services](../local-services/README.md) included:

```sh
pnpm install
pnpm exec playwright install chromium firefox webkit
conformance/fetch-sources.sh
crates/provatia-platform/fonts/fetch-fonts.sh
docker compose --file local-services/compose.yaml up --detach --wait
pnpm build
export PROVATIA_TEST_DATABASE_URL=postgres://provatia:provatia@127.0.0.1:5433/postgres
export PROVATIA_TEST_S3_ENDPOINT=http://127.0.0.1:8334
```

On macOS, Chromium asks the system for a microphone even for its fake one, which the tests of recording use: the terminal they run from needs access to the microphone (System Settings, Privacy & Security, Microphone), or they wait for it to the end of their time. WebKit plays the recordings of the staff interface's tests aloud there.

On Linux without a sound device, Firefox plays no recording, as the unit tests of the player's components and the suite [`simulations`](../tools/end-to-end/README.md#engines) need: `pulseaudio --start` gives it one that leads nowhere.

## Commands

| Command | Runs |
|---|---|
| `pnpm check` | Every check that needs no service: formats, which `pnpm format` writes, lints, types, documentation, the specs, the licences and the layers of the crates, the conventions of `scripts/check-*.ts`, and the [testing programmes](../programmes/README.md#commands) |
| `cargo test --workspace` | The Rust tests, but those against a running kernel |
| `pnpm -r test` | The npm packages' tests, but those against a running kernel |
| `pnpm test-with-kernel` | Every suite [against a kernel](#suites-against-a-kernel), which it builds and serves; or those named after it, such as `pnpm test-with-kernel packages/player tools/end-to-end/launch`; or a command, such as `pnpm test-with-kernel bash`, a shell in which `PROVATIA_URL` names the kernel and `PROVATIA_CREDENTIAL` holds a credential with every scope |
| `pnpm test-installation` | The three services installed from their release images by `installation/installation.sh`, whose commands add the LTI tool, create an organisation, and write and restore a backup; a certificate that an authority of the test issues, and its renewal; a learner's launch, the first sign-in of an administrator, and the bounds of the proxy; and an upgrade and the loss of a database server while candidates answer ([On one machine](installing.md#on-one-machine), [Losing a machine](operating.md#losing-a-machine)). It runs on Linux alone, as an installation does, and Docker needs host networking |
| `pnpm test-local-start` | `pnpm serve-local` from a clean checkout, and what it prints, used in a browser |
| `scripts/test-gallery.sh packages/player-components` | The [visual tests](../packages/player-components/README.md#tests) of a gallery, after `build-gallery` of the package, in the container image that took its screenshots, `scripts/gallery-image`; also of `packages/staff-interface`, with its [screens](../packages/staff-interface/README.md#tests), and of the [candidate pages](../packages/candidate-interface/README.md#tests), `packages/candidate-interface` |
| `git ls-files -z '*.sh' \| xargs -0 docker compose --file scripts/compose.yaml run --rm --no-TTY shellcheck` | The shell scripts, by [ShellCheck](https://www.shellcheck.net/) |
| `docker compose --file scripts/compose.yaml run --rm gitleaks` | Every commit for secrets, by [gitleaks](https://github.com/gitleaks/gitleaks). A worktree is refused, since its history lies outside it |
| `cargo deny check`, `pnpm audit`, `pnpm audit deprecations` | Advisories, licences, and layers of the crates; advisories of the npm packages; those marked deprecated |

A package reads the others as `pnpm build` last wrote them, in its tests too: after a change of one, build before the tests of those that use it. `pnpm check` builds by itself.

The commands of the [conformance suite](../conformance/README.md#commands) and of [performance](../performance/README.md#measuring) are with them.

## What shows that a part is done

A task names these checks by their names:

| Check | Of | Shows |
|---|---|---|
| Input | An interaction | Its [rendering fixtures](../conformance/README.md#rendering-fixtures) pass by pointer, by touch, by keyboard, and through its equivalent without dragging where it has one |
| Component | A component | Its gallery entry shows each of its states, or says why it lacks one that `specs/player/design-system` "Component gallery" names for all; its visual test passes; axe-core finds no violation in the light, dark, and high-contrast themes; and `pnpm check-component-styles` and `pnpm check-gallery` pass |
| Screen | A screen | Playwright performs each of its operations by keyboard alone; axe-core finds no violation of WCAG 2.2 level A or AA in the three themes; nothing scrolls sideways at 320 CSS pixels; every string shows in English and in Indonesian; and every request is one the API description names |
| Growth | An operation | On collections of two sizes, the larger sends no more statements and no more requests to another service; and an element of a list takes no more than its texts and 512 bytes |
| API | An operation of the assessment platform | Every response its tests receive validates against the API description |
| Record | An operation of the assessment platform | An accepted request leaves its audit record and, where it has an event type, its event; a refused one leaves neither |
| Repeat | A request that changes the kernel | With the assessment platform made to fail between the kernel's answer and its own commit, the request sent again has the effect of one, in both services |

The screenshots of a visual test are taken in the container alone, since each system draws text its own way. Where the container cannot run, the other parts of the check are run, the task stays unticked, and the hand-over names the screenshots to take.

## Configuration

| Variable | Value |
|---|---|
| `PROVATIA_TEST_DATABASE_URL` | A PostgreSQL server for the tests, with a superuser. Each test creates a database of its own there and removes it; most are copies of one that the run migrates first, and that the next run removes. One test of each service migrates and uses it as an owner who is no superuser |
| `PROVATIA_TEST_S3_ENDPOINT` | An S3-compatible service without authentication |
| `PROPTEST_CASES` | How many cases each property test runs, in place of its own number: 256 where it states none, and as few as 2 where a case takes seconds. A longer search names one test, as in `PROPTEST_CASES=40 cargo test --package provatia-kernel --test kernel adaptive_sequences`, which takes some minutes |
| `PROVATIA_TEST_SEQUENCES` | How many sequences of steps the [attempt controller's test over an unreliable network](../packages/attempt-controller/test/unreliable-network.test.ts) draws: 500 when not set |

`pnpm test-with-kernel` needs none of these, and sets the variables its suites read, which `scripts/test-with-kernel.sh` holds. It tells the kernel alone where the kernel's database is, which lets no other role in, and where its objects are: a service that would read them itself fails its suite.

Runs against a kernel go on at once, each with a kernel, databases whose owners are no superusers, as in an installation, and a [test CAT engine](../tools/provatia-test-cat-engine/README.md) of its own, on ports the system assigns. The adaptive content names the engine at its default address, and the suites import it with the base URL of their run's engine, `PROVATIA_TEST_CAT_ENGINE_URL`, in its place. The kernel's log is in a temporary directory of the run, removed when the run ends; a run that fails prints the log's last 50 lines first. A run that is killed leaves its databases and their owners, whose names begin with `provatia_test_` or `provatia_run_`, and the next run of the same kind removes them: each run holds an advisory lock on its name while it goes on, so a run whose lock is free has ended. The local services let the server take 1,000 connections: a kernel test holds 45 at most, and as many tests run at once as the computer has processors, or 16 in CI.

## In CI

CI runs the same commands (`.github/workflows/ci.yml`), and `scripts/changed-parts.sh` leaves out what a change cannot alter. A job whose browser tests failed keeps their pictures, the [traces of their steps](../tools/end-to-end/README.md#commands), and the logs of the services, as an artifact for 7 days.

| Change | Runs |
|---|---|
| Documents that no test and no program reads | The checks of the documents, the specs, and the shell scripts, the tests of the scripts, and the secret scan |
| Crates alone | Also `pnpm check`, the lints and the tests of every crate, the suites against a kernel, the installation, and the local start |
| npm packages alone | The same with the tests and the galleries of every npm package in place of the crates' |
| Anything else | Everything |

A machine runs one line of the suites in `scripts/test-with-kernel.sh`: keep the lines about as long as one another when a suite grows, and move a testing programme of the suite `simulations` from one to another.

The advisories and the licences of the dependencies, and the layers of the crates, are read when a manifest changes, and once a day besides (`.github/workflows/dependencies.yml`); GitHub ends the daily runs of a public repository in which nothing has happened for 60 days, and tells whoever last changed their time when one fails ([Events that trigger workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule)).

## Suites against a kernel

`scripts/test-with-kernel.sh` lists them, each by its path.

| Suite | Checks |
|---|---|
| `scripts/test-kernel-api-guide.ts`, `scripts/test-platform-api-guide.ts` | Every shell block of the two API guides, in order, each printing the output its page shows after it |
| `test-kernel` of the [npm packages](../packages/) | The client, the attempt controller, the components, the player, and the pages of both interfaces, in a browser whose page has another origin than the kernel |
| [`tools/end-to-end`](../tools/end-to-end/README.md) | A launch through the LTI tool, answered and scored; attempts through the API alone, with templates, adaptive sections, interventions, rescoring, and erasure; an examination held through both interfaces, from its content to its released results; and each reference simulation of `programmes/` taken as its journey sheet says, with the verdicts on its runs, and with the keyboard alone and by touch on a small screen. In Chromium, and in Firefox and WebKit too [what can break in one engine alone](../tools/end-to-end/README.md#engines) |
| `against_kernel` of `provatia-kernel-client`, `provatia-lti-tool`, and `provatia-platform` | What each does with a real kernel, and that it sends only requests the API description documents |

## Screen reader run

The run checks what VoiceOver says of the player, for `specs/player/accessibility` "Keyboard and screen reader operation" and "Content alternatives exposed", and of the interfaces of the assessment platform, for `specs/platform/candidate-interface` "Accessibility of the candidate pages" and `specs/platform/staff-interface/accessibility` "Keyboard and screen reader operation". Guidepup drives VoiceOver and Playwright the browser, from `test/screen-reader/` of [`@provatia/player`](../packages/player/README.md#tests), [`@provatia/candidate-interface`](../packages/candidate-interface/README.md#tests), and [`@provatia/staff-interface`](../packages/staff-interface/README.md#tests), and from the suite [`screen-reader`](../tools/end-to-end/README.md#screen-reader) of the end-to-end tests:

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

The tests check the configuration, its Config Key against the example of Safe Exam Browser's developer page "Config Key", the keys of each request, and the links of each page. A run in the browser itself shows that both agree. The last one, on 2026-12-26, took version 3.10.3 for Windows, on Windows Server 2025 with NVDA 2026.3.3, through a whole attempt:

| Tried | Seen |
|---|---|
| The link of the entry page | The other browser asks "Open Safe Exam Browser?", which fetches the configuration and opens the start page |
| The keys | The platform's Config Key, that of the SEB Configuration Tool, and the one sent are the same, as are the two Browser Exam Keys |
| The 24 questions of a test with every interaction of `content/sample` | Each stored as it was answered with the mouse and the keyboard, and the same question with its answer after a reload |
| The end, and the quit password | "Leave Safe Exam Browser" closes it. Before that it refuses a wrong password, and takes the right one; opened again, the attempt goes on |
| A browser that was broken off | Locked at its next start until the password is typed |
| Another version, 3.10.2 | Refused, since its Browser Exam Key is another |
| NVDA | Says the entry, the wait, a passage with a table, an answer, a pause, and the quit password |

The machines were virtual, which the browser refuses, so the configuration had `allowVirtualMachine` beside what the platform writes. Left for a person at a real computer, with the platform [served locally](../README.md#run-the-whole-system-locally), the staff interface open in a browser other than Safari, and [Safe Exam Browser](https://safeexambrowser.org/download_en.html) for Windows or macOS:

1. Create an examination taken in Safe Exam Browser, admitted by an invigilator, whose device check asks for the microphone and whose test asks for a file. Save its configuration, `examination.seb`, list its Browser Exam Key as the [staff guide](staff-guide.md#take-it-in-safe-exam-browser) says, and publish it. The configuration allows the addresses of `PROVATIA_PLATFORM_PUBLIC_URL` and `PROVATIA_PLATFORM_KERNEL_URL` alone, so another computer than the one that serves needs both at addresses it reaches.
2. Enter a candidate's access code in another browser, follow the link, and admit the candidate. Record a sentence in the device check and hear it.
3. In a written answer, cut a sentence with the keyboard and paste it elsewhere. Hand in a file from a stick.
4. Quit in the middle with the password that the invigilation screen shows, open the configuration again, and end the attempt. Who tries this alone keeps the password at hand, since nothing else leaves the browser.

### LTI tool against saLTIre

A run against [saLTIre's emulator](https://saltire.lti.app/platform) shows the LTI tool with a learning platform that Provatia did not write. It needs the tool and the kernel served at public HTTPS addresses, with the planets test "Planets" of `content/planets`, three items out of 3. The last run, with saLTIre 3.3.2 on 2026-12-09, saw each flow complete:

| Flow | Done | Observed |
|---|---|---|
| Registration | The tool's message, login, and key set URLs entered in saLTIre's Security Model; `platform register` with saLTIre's Platform Details | Each side accepted the other |
| Deep linking | A user with the role `membership#Instructor` linked the open delivery, with 2 attempts | saLTIre verified the RS256 signature of the `LtiDeepLinkingResponse`: an `ltiResourceLink` with `scoreMaximum` 3 and the custom parameter `provatia_deep_link` |
| Launch | A user with the role `membership#Learner`, the custom parameter, and a line item. saLTIre does not launch the link it was given, so its parameter was entered by hand | The link was bound, and the player showed "Item 1 of 3" |
| Attempt | The three items answered, and the test ended | `result.finalized` with `SCORE` 3 |
| Score | | saLTIre's gradebook: 1 as a ratio, `Completed`, `FullyGraded`, with the event's time to the millisecond |

### LTI tool in Moodle and Canvas

saLTIre does not show whether the fields that the guide names for [Moodle](lti-tool.md#moodle) and [Canvas](lti-tool.md#canvas) stand so in them, nor what their gradebooks make of a score. On 2026-12-31 an installation stood in one [private network](lti-tool.md#in-a-private-network) with Moodle 5.3.2, and one with Canvas `release/2026-05-20.143` on a server of its own. Each was registered by the tables of the guide, and "Planets" chosen in the picker, with 2 attempts:

| Done | Gradebook of Moodle | Gradebook of Canvas |
|---|---|---|
| A learner ended with two of three answers right | 2 of 3 after 10 s, to the teacher and the learner | 2 of 3 after 31 s, to the teacher and the learner |
| They took it again, with one right | 1 of 3 | 1 of 3, as the second submission |
| The key of an item was corrected, and the delivery scored again | 2 of 3 | 2 of 3 |
| The same, in an assignment of one attempt that was due 1 minute before | | From 2 to 1 of 3, one submission, not late |
| That item was annulled | 2 of 3 | From 1 back to 2 of 3 in that assignment |
| A person marked an essay and a drawing, in Canvas 1 minute after it was due | Nothing before, then 9 of 12 | 2 of 12 as under review before, then 9 of 12, not late |

Until the range of the network was taken out of its list, Moodle refused the teacher's choice with the message that the guide quotes. Left for whoever has an account there is a Canvas that Instructure hosts, whose issuer and URLs no run has seen: register the tool in it, and see one score arrive.

### Lists in Excel

The tests read workbooks and CSV files as Excel writes them, and what Provatia writes. On 2026-12-26 Excel 16.115.2 for Mac opened a workbook of Provatia without a repair: `0042`, `=1+1`, `+62 812`, `1E5`, Arabic, two lines, and a text of 32,767 characters stood as they were, 85.5 was a number, and a moment a date in the zone of whoever saved it. Left is the other direction, on a computer whose region is Indonesia, where a decimal has a comma:

1. In the candidates of an examination whose test needs a score from elsewhere, press **Download the empty list**. In Excel, enter a candidate with the number 0042 and a score with a decimal, and save the list as a workbook and as "CSV UTF-8".
2. Enter each of the two files: the candidate has the number 0042, and the score as it was typed.

### Phones

The tests run in the engines of the browsers, and the pages were tried on 2026-12-26 in the emulator of Android 17 with Chrome 145 and the simulator of iOS 26.5 with Safari: entry, device check, recordings, spoken answers, the keyboard on the glass, a lock of ten minutes, ten minutes without a network, and a browser that was killed. Neither has a camera, a loudspeaker, or a headset. A person with an iPhone, an Android phone, a third phone to call them with, and an installation reached over HTTPS shows the rest, in a [reference simulation](../programmes/README.md#taking-a-reference-simulation) of TOEFL iBT and the sample test:

| Do | See |
|---|---|
| Scan a slip with the camera, and on the iPhone a second candidate's while the page of the first stands open | The page says whose it is, and the address holds no code |
| Set the iPhone to silent, and play the sound of the device check | It is heard, or the page says what to do after "No" |
| Connect a headset during a recording, and take it off during a spoken answer | The recording goes on, and the page says that the microphone is gone |
| Call each phone during a recording, and during a spoken answer | The recording goes on or offers **Play**, and a marker hears the answer without the call |
| On the iPhone, take the listening of the EPS-TOPIK simulation, and touch nothing until the clock brings the next question | Its recording starts, or the page says that it did not start by itself, and **Play** starts it |
| On the iPhone, answer two questions aloud, one after the other | Safari asks for the microphone once in the test |
| On both phones, say nothing for the first 6 seconds of a spoken answer, and then speak | The page says that nothing is heard until you speak, and a marker hears the answer |
| Pull the page down at its top during a recording, slowly and quickly, and swipe from the edge of the Android phone | The page is not loaded again, the tab stays, and the recording goes on |
| Dictate a sentence in an essay, and take a proposal of the keyboard, also of Samsung's | The marker reads what the field shows |
| Change from Wi-Fi to the mobile network in the middle of an essay | "Saved" comes back by itself |
| Hand in a photograph taken for the question | The invigilator opens it |
| Open the address from a chat, in the browser of that app, and in Samsung Internet | The page asks for the code, or names a browser to use |

## Breaking the code

That a test fails without the code it covers is seen by breaking the code. For Rust, [cargo-mutants](https://mutants.rs) breaks each changed line in turn, and names what no test noticed:

```sh
git diff main > /tmp/changes.diff
cargo mutants --in-diff /tmp/changes.diff --package provatia-qti-runtime
```

Read first that the unbroken code passed in the same place: where it fails, for a source not fetched or an option its tests refuse, every break counts as caught. A change that survives gets a test, or shows code that nothing needs. One that changes nothing a caller can see is left, and the commit says why. TypeScript is broken by hand.

## Tests that name what they cover

| A test of | Names it | Checked by |
|---|---|---|
| A scenario of a spec | `<spec path>#<scenario title>`, at the end of a line of a comment, or as a test's name | `pnpm check-scenario-coverage`, which asks for those of a change once it is archived |
| A reading of the standard ([interpretations](../conformance/interpretations.md)) | The identifier of the interpretation in a comment, such as `/// The test of interpretation INT-001 of the conformance suite.`, or in the `interpretations` of a fixture | `cargo run --package provatia-conformance -- check` |

## Generated files

A test or a check compares each with what its command writes:

| File | Command |
|---|---|
| `crates/provatia-authoring/src/templates/written/`, `programmes/coverage-matrix.md` | `cargo run --package provatia-programmes -- write` |
| `docs/kernel-api/openapi.json` | `cargo run --package provatia-kernel -- openapi > docs/kernel-api/openapi.json` |
| `docs/platform-api/openapi.json` | `cargo run --package provatia-platform -- openapi > docs/platform-api/openapi.json` |
| The screenshots of a gallery, `packages/*/test/gallery/screenshots/` | `scripts/test-gallery.sh packages/<package> --update-snapshots`, after looking at what changed |
| The pictures of an interface's pages, `packages/*/test/pictures/screenshots/` | `scripts/test-gallery.sh packages/<package> --config test/pictures --update-snapshots`, after looking at what changed |
| The media and the modules of `content/sample/`, and the media of the fixtures | `pnpm copy-sample-files`, and `pnpm generate-media` |
