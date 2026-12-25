# End-to-end tests

`@provatia/end-to-end` uses the services as people and clients do, in Chromium. Each directory but `steps/` is a suite of its own, with its Playwright configuration, its setup, its tests, and what they share. `steps/` holds what the suites with an assessment platform share:

| File                     | Holds                                                                                                                  |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------------- |
| `staff.ts`               | The parts of the staff members in an examination, on the screens of the staff interface                                |
| `candidate.ts`           | The part of a candidate, on the candidate pages and in the player                                                      |
| `simulation.ts`          | The examination an administrator publishes of a reference simulation, and the question screen as its candidates use it |
| `written-simulations.ts` | A reference simulation, written from the sheet of its testing programme                                                |
| `take.ts` | One entry's attempt taken by a hand of `hands.ts`: every screen met, from the entry page to the end page, the first interaction of each kind answered, and each part ended once every kind is |
| `hands.ts` | The keyboard, after each of whose keys the focus is on a control with a ring, in sight and under nothing, with which Tab goes once around each new kind of screen and reaches every control, those of a toolbar by the arrow keys, and on which axe-core finds no failure of WCAG 2.2 level AA in any variant; and touch, with which each control is tapped, and on each new kind of screen nothing scrolls sideways and each control is at least 24 pixels each way and comes into sight clear of the bars and notices |

```mermaid
flowchart LR
  launch["launch"] -- "a learner" --> learning["test learning platform"] --> tool["LTI tool"] --> kernel[("kernel")]
  attempts["attempts"] -- "a client" --> kernel
  examination["examination"] -- "staff, candidates" --> platform["assessment platform"] --> kernel
  simulations["simulations"] -- "staff, candidates" --> platform
  access["access"] -- "candidates without a mouse" --> platform
  reader["screen-reader"] -- "a candidate, with VoiceOver" --> platform
  start["local-start"] -- "a developer" --> local["what pnpm serve-local prints"]
```

## Commands

| Command                                                                   | Runs                                                                                                                   | Needs                                                                                                                                                                                                            |
| ------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pnpm test-with-kernel tools/end-to-end/launch` | One suite: `launch`, `attempts`, `examination`, `simulations`, or `access`, which `pnpm test-with-kernel` runs one after another | What [Commands](../../docs/testing.md#commands) says of `pnpm test-with-kernel` |
| `pnpm --filter @provatia/end-to-end test-screen-reader`                   | `screen-reader`, with VoiceOver, which [Screen reader run](../../docs/testing.md#screen-reader-run) describes          | The same, and macOS                                                                                                                                                                                              |
| `pnpm test-local-start`                                                   | `local-start`, against a local start of its own                                                                        | What the [README](../../README.md#run-the-whole-system-locally) says                                                                                                                                                       |

Each service listens on a port free when the run starts, and each run and learner has names of its own, so that several runs share a machine. The tests take the words of the staff interface from its English strings, so that `tsc` finds a string that was renamed. No test waits for a fixed time: the CAT engine holds each stage, and fails when told to, until the test goes on.

A test that fails leaves a picture of each of its open pages in `test-results/`, and a trace of its steps, requests, and console, which `pnpm --filter @provatia/end-to-end exec playwright show-trace <file>` opens. Run alone with `--trace on`, as `pnpm test-with-kernel pnpm --filter @provatia/end-to-end exec playwright test --config launch --trace on`, it keeps its page at each step too. The next run empties the directory. A run that fails prints, of each service its setup started, the last 50 lines of the log, the requests that took longer than a second or got no answer, and where the whole log is.

## Launch

`setup.ts` starts the test learning platform and the LTI tool, registers the one with the other in the database `PROVATIA_LTI_DATABASE_URL` names, binds a resource link to a delivery of `content/planets` and one to `content/moons`, and removes the registration at the end.

| Test                      | Shows                                                                                                                               |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `score.spec.ts`           | A learner launched, the answers, and the score the learning platform records                                                        |
| `framed-launch.spec.ts`   | The postMessage storage of a frame, which keeps a login without a cookie; and a tab without one, or a page of another site          |
| `portable-custom.spec.ts` | A portable custom interaction under the content security policy of the tool's player page, and its response and state in the kernel |
| `ended-session.spec.ts`   | An answer given after the session ended, which is kept, and sent once the learner launches again                                    |
| `pages.spec.ts`           | The picker, the page of a completed attempt, and a refusal, with a keyboard alone in a window 320 CSS pixels wide                   |

## Attempts

A client without LTI, from the import of `content/templates` to the erasure of a candidate.

| Test                    | Shows                                                                                                                                                                                                                                                                                                           |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `direct-path.spec.ts`   | A package with one invalid item, which leaves nothing behind; template values, a portable custom interaction, a branch rule, and a section whose 2 seconds run out; the same with a PNP document, which takes the other branch and adds a minute; and an invalid PNP document, refused with its line and column |
| `lifecycle.spec.ts`     | A suspension, a score given and one refused, a rescoring that changes one result and leaves another, and an erasure, each once in the event log                                                                                                                                                                 |
| `browser-cache.spec.ts` | An attempt ended and gone back to, in a browser with a profile on disk, whose cache then holds no answer of the kernel but assets                                                                                                                                                                               |
| `adaptive.spec.ts`      | An adaptive section that waits through an outage of its CAT engine, a reload included, with its time standing still                                                                                                                                                                                             |

## Examination

`questions.spec.ts` takes one question of each kind through both interfaces, in English, Indonesian, Japanese, Korean, and Arabic: written in the editor, answered rightly for every point, marked, and rescored once a right answer is corrected.

`programme.spec.ts` takes UTBK SNBT from its template: the author writes the questions that `runs/scores.json` answers, and in each section one more that gives the rest of its points, and fills the template with them. A candidate gives the answers of the script, and another none. Staff read the points that the script states, which `provatia-programmes run` proves of the imported package, and the candidate the score of each subtest over the two. Texts, times, answers, and points are read from `programmes/utbk-snbt`.

`examination.spec.ts` holds four tests. The first question of an organisation, which its administrator writes, previews, and gives to a class with the keyboard alone, and a candidate answers. A question in two parts, a wrong word to mark and its correction, written, answered, and scored. A spoken answer, asked for, recorded with the fake microphone of Chromium, and played by the marker who marks it. Then one examination, through the staff interface and the candidate pages alone. Each of its 6 staff members and 3 candidates has a browser context of their own, in `Asia/Jakarta`, and a staff member does only what their role allows. Every request of a staff member's browser must be one `docs/platform-api/openapi.json` names, and every request of a candidate's go to a candidate endpoint.

```mermaid
sequenceDiagram
  participant staff as Staff interface
  participant candidate as Candidate pages
  participant platform as Assessment platform
  participant kernel as Kernel
  staff->>platform: the author imports content/examination, assembles a test of its moons and its essay
  staff->>platform: the invigilator imports the candidates, creates the examination, publishes
  platform->>kernel: create the delivery
  candidate->>platform: enter the access code, wait
  staff->>platform: the invigilator admits each
  platform->>kernel: start the attempt
  candidate->>kernel: answer the first item, in the player
  candidate->>kernel: Ani, whose PNP document grants it, takes a break and returns
  platform-->>staff: Ani is on a break, and nobody needs the invigilator
  candidate->>platform: Budi enters the code in a second browser
  staff->>platform: admit him again, record an incident of Citra
  candidate->>kernel: write the essay, end the attempt
  kernel-->>platform: attempt.completed, from the event log
  staff->>platform: two markers mark each essay, a third adjudicates one
  platform->>kernel: the score of each settled essay
  staff->>platform: the administrator closes, reads of the break in the report, releases two entries, then the third
  candidate->>platform: read the result
  staff->>platform: correct the score of Budi's essay
  candidate->>platform: Budi reads it
```

The first item is worth 1, and an essay up to 5, with a tolerance of 1 between its marks:

| Candidate | Marks   | Score of the essay          | Result    |
| --------- | ------- | --------------------------- | --------- |
| Ani       | 5 and 4 | 5, the higher               | 6         |
| Budi      | 3 and 3 | 3, then 4 by the correction | 4, then 5 |
| Citra     | 0 and 3 | 1, by the adjudication      | 2         |

## Simulations

Each reference simulation of [`programmes/`](../../programmes/README.md) taken as its candidates take it, through both interfaces, and then the judgement of every verdict. A run in a browser shows one demand held or not, and is recorded by its name, `browser: <name>`, passed or failed with what it saw, in a directory the configuration chooses for the run; a run that fails does not fail its test, since the verdict says whether it should.

| File                                   | Holds                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| -------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `programmes/<programme>.spec.ts`       | One or more candidates taking the reference simulation as its journey sheet says, whose results the test's name states, and a run for each demand its verdicts judge in a browser; the three of IELTS share `ielts.ts`, and the two of TKA `tka.ts`                                                                                                                                                                                                                                                                                                  |
| `verdicts.spec.ts`                     | `provatia-programmes run` with the results of the runs in the browser, which runs every script and fails where a verdict disagrees with its runs, either way. Its project depends on that of the candidates, so it comes last                                                                                                                                                                                                                                                                                           |
| `simulations/steps/question-screen.ts` | The runs on the start page and the question screen that the journeys of several programmes share                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `simulations/steps/skd.ts`             | SKD, which two programmes hold: its options, its question screen, and its scores                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `simulations/steps/delivery.ts`        | The runs of the demands of delivering a real examination, which several programmes make alike: the signed report, the questions two examinations share, the cut of a rank, a coordinator apart from an invigilator, a candidate moved to another examination, a candidate refused at the check and one who comes after the close, the start page before Start, a start code, and a candidate's photo beside their waiting entry and on their slip                            |
| `simulations/steps/results.ts`         | The runs of the demands on results that several programmes make alike: the rank of each entry, the score board read while an attempt is in progress and after the close, a score report downloaded by its candidate, verified by the signature of its QR code and looked up by its number, and none for an attempt an invigilator ended                                                                                                                                                                                 |
| `simulations/steps/runs.ts`            | The results of the runs in a browser, written for the judgement of `verdicts.spec.ts`                                                                                                                                                                                                                                                                                                                                                                                                                                   |

## Access

`access.spec.ts`, with the configuration and the setup of `simulations`: each reference simulation is taken from the access code to the end page with the keyboard alone and, side by side in the same examination, by touch on a screen 320 pixels wide. Its entries by each hand between them answer every kind of interaction of its package, under the settings of its own test that change what a candidate operates, such as a final answer and a move when an item's time is up.

## Screen reader

What VoiceOver says of what the reference simulations add to the candidate pages, a test for each behaviour on the first simulation that shows it, with the setup of `simulations`. It is never part of `test-kernel`.

| Test of `simulations.spec.ts`     | Hears                                                                                        |
| --------------------------------- | -------------------------------------------------------------------------------------------- |
| JLPT                              | A sentence in Japanese, with the reading of its kanji after it, once                         |
| EPS-TOPIK                         | A sentence in Korean                                                                         |
| JFT-Basic                         | The Play control of a recording, that it pauses, and the volume beside it                    |
| EPS-TOPIK, a final answer         | That the first answer confirmed is final, the control that confirms it, and that it is final |
| EPS-TOPIK, a question's time      | That the time of a question is up, as the next opens by itself                               |
| EPS-TOPIK, a question passed over | That it does not open again, and the control that goes on                                    |
| TOEIC Writing                     | The controls that keep the answer in its box, and Undo and Redo pressed                      |

## Local start

`scripts/test-local-start.sh` passes on the addresses and credentials that `pnpm serve-local` prints.

| Test                          | Shows                                                                                                                   |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `sample-attempt.spec.ts`      | Each interaction of `content/sample` on the example host page, and the kernel's result with the answer given to one     |
| `first-administrator.spec.ts` | The administrator's invitation link followed to a password, two-step verification, and the sample test in the item bank |
