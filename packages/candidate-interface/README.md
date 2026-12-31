# @provatia/candidate-interface

The candidate interface of the assessment platform: the pages on which a candidate enters an access code, waits for admission, starts and takes the examination in the complete player of [`@provatia/player`](../player/README.md), and reads a released result with its score report (`specs/platform/candidate-interface`, `specs/platform/score-reports`), the page of an examination's score board, which anyone with its address reads (`specs/platform/score-board`), and the lookup page of score reports, which anyone with a report's number reads. Its pages are Lit components on native form elements, and load Lit, the strings of the candidate's language, and the player once an access code is accepted, and nothing else.

## Use

With the [whole system served locally](../../README.md#run-the-whole-system-locally):

```sh
pnpm --filter @provatia/candidate-interface serve
```

Vite serves the pages at `http://127.0.0.1:5173/candidate/`, or on the next port that is free, and sends the candidate endpoints' requests to the platform `PROVATIA_PLATFORM_URL` names, `http://127.0.0.1:8082` when it is unset; `pnpm --filter @provatia/candidate-interface build` writes the bundle to `dist/`, built for `/candidate/`, the path the assessment platform serves it under ([Pages](../../docs/platform.md#pages)), with `frame-script-hashes.json` as the staff interface's build writes it.

## Where things are

The package exports no module: its build is the bundle of `index.html`, and then, apart, that of `board.html`, the score board at `/candidate/board.html#` and the examination's identifier, which `vite build --mode board` writes beside it so that neither page loads a chunk the other shares, and that of `report.html`, the lookup page, which `--mode report` writes so too and the assessment platform shows at `/reports/` and a report's number.

| Path | Holds |
|---|---|
| `src/entry/` | The pages of a candidate's entry, from the access code to the result: `app.ts`, `<provatia-candidate>`, which shows the page the flow leads to, in the candidate's language, with the player for an attempt and its review; `flow.ts`, the flow up to an accepted access code: the entry token in the tab's session storage, the requests that follow it, `api.ts`, and the page each answer leads to, one of `views.ts`, without an element or a text; `platform-clock.ts`, the time that the platform's answers state, by which the pages go; and `pages.ts`, the entry and message pages, each a template of native elements that wear the [parts of `@provatia/tokens`](../tokens/README.md#parts) |
| `src/entry/accepted-code/` | What loads once an access code is entered: `flow.ts`, the flow from the waiting page to the result; the pages, `before-start.ts`, `player-pages.ts`, `end-page.ts`, and `results.ts`, each with its styles; `other-code.ts`, the dialog over a page in whose tab another code is opened; `told.ts`, what the pages before and after an attempt tell of it, as text; `turn.ts`, what the entry page says of a turn still to come; and `drawing.ts`, which draws them, loads what each needs, the player and the device check, and downloads a score report |
| `src/entry/device-check/` | `<provatia-device-check>`, the check of the candidate's sound, and microphone, before Start |
| `src/score-board.ts` | `<provatia-score-board>`, the score board, read every 10 seconds while it is shown |
| `src/score-reports/` | `lookup.ts`, `<provatia-report-lookup>`, the lookup page: a number typed or taken from the address, and what its report shows; and `report-values.ts`, those values |
| `src/page/` | What the pages of all three share: their column, the choice of their language, where the tab keeps it beside the entry token, the symbols of a code that is typed, why a control was refused, that an answer is awaited, and the value of an outcome |
| `src/locales/` | The strings in English and Indonesian: in `first/` those of the first load, and beside it those of every page of a candidate, of which `load.ts` loads one language. The rest hold both languages, and come with what shows them: a score, the comments of a marker, the score board, the lookup page |
| `unopened.html` | What each page says, in both languages, where its script has not run within 5 seconds, as in a browser too old for it. The build puts it into the page's element, whose shadow root then covers it |

## How it works

```mermaid
flowchart LR
  entry["Entry page<br/>POST /v1/entry"] --> waiting["Waiting page<br/>GET /v1/entry?seen=waiting&wait=55"]
  waiting -- "admitted" --> start["Start page<br/>GET /v1/entry?seen=admitted&wait=55"]
  start -- "Start" --> attempt["The player<br/>POST /v1/entry/attempts"]
  waiting -- "admitted, the attempt open" --> taken["The player<br/>POST /v1/entry/candidate-session-tokens"]
  start -- "admission over" --> none
  attempt -- "provatia-attempt-completed" --> ended["End page of the way it ended"]
  ended -- "a result to keep or cancel" --> choice["Keep or cancel, a cancel confirmed<br/>GET /v1/entry/choice<br/>POST /v1/entry/attempts/{attempt}/choice"]
  entry -- "admission over" --> none["This examination is no longer open"]
  waiting -- "refused" --> refused["You were not let in"]
  waiting -- "admission over" --> none
  waiting -- "code replaced, or entered elsewhere" --> elsewhere["You are no longer waiting here"]
  entry -- "closed, released" --> result["Result page<br/>GET /v1/entry/results"]
  result <-- "POST /v1/entry/attempts/{attempt}/candidate-session-tokens" --> review["Review in the player"]
  result -- "POST /v1/entry/reports/{report_number}/document" --> report["PDF document of a score report"]
  taken -- "no answer" --> unanswered["This page could not be loaded<br/>Try again"]
  unanswered -- "after a pause, or Try again" --> taken
```

The entry token is kept in the tab's session storage, which a reload keeps and a new tab or a restarted browser does not. The duplicate of a tab has it too: a tab whose candidate session token is refused asks for another only while it is shown, and, where both are shown in two windows, after a pause once it has just asked, so that the two do not take the attempt from each other without end. A press in a tab allows it one asking without that pause, for the window the candidate works in. The tab discards the token once its page needs it no more, and keeps it where an answer is still missing, so that Try again can ask for it. The result page has it in memory alone, for the review of an attempt, so a reload of that page asks for the access code again.

The access code is taken from the fragment of the address too, `/candidate/#7K3M9QX2T4HW`, as a printed QR code gives it: a browser sends a fragment to no server, and the page removes it from its address, though not from the browser's list of visited pages ([threat model](../../docs/threat-model.md#limits)). A code refused until the examination opens is sent again each time the page is shown before that time, since an examination may be put off while a phone sleeps. From that time on it is not: to enter ends the page of another computer, at which the candidate may sit by then.

The waiting page, the start page, and an end page that awaits a result, or how the attempt was terminated, hold a waiting request of the assessment platform, which answers as the entry changes. A request that is not answered, also one that left the page of an open attempt or of a result not loaded, is sent again after the [pause of the player](../../docs/player.md#the-life-of-an-answer), drawn at random and doubled from 1 to 30 seconds, so that a full room does not ask as one; at once as the device comes online; and by a hidden page once it is shown. The next request asks for no wait, so that the page knows at once when the platform is back.

Start loads the player first if it has not loaded, so that no time runs on an attempt the page cannot show.

Where the examination states a `device_check`, the start page shows Start once the candidate has taken the check, or chosen to go on without it:

```mermaid
stateDiagram-v2
  [*] --> sound: Play the sound, at the volume chosen
  sound --> voice: heard, and the microphone checked
  sound --> passed: heard, the sound alone checked
  voice --> passed: recorded up to 5 seconds, played back, and heard
  sound --> failed: not heard
  voice --> failed: refused, no microphone, or not heard
  failed --> sound: Check again
  failed --> skipped: Go on without the check
  passed --> [*]: Start shown
  skipped --> [*]: Start shown
```

The sound is a WAVE file of three notes that the page makes, so none is loaded for it. An audio element plays it, and the recording, as the player plays the recordings of a test: an iPhone set to silent mutes the Web Audio API and not an audio element ([WebKit bug 237322](https://bugs.webkit.org/show_bug.cgi?id=237322)), so that a check through the one would fail where the test is heard. `<provatia-volume-control>`, the player's own control, sets its volume and holds it for the test; where the browser leaves the volume to the buttons of the device, as an iPhone's does, the control hides itself. The seconds left of the recording stand in a timer, which a screen reader does not say by itself, since it would speak into the recording.

When the player reports that the kernel refused the candidate session token, the platform's answer to the request for a new one decides the page:

| Answer | Page |
|---|---|
| A candidate session token | The attempt goes on |
| 401, the entry token refused, or 409, the entry no longer admitted | That of the entry, read again |
| None, or a server error | Not loaded, with the token kept and Try again, until the page, which asks on, has an answer |

The first load holds the entry page, and the one that says that a page could not be loaded, with their strings in one language. The rest comes by a dynamic `import()`:

| Loads | As |
|---|---|
| The flow and the pages after an accepted code, what tells of a turn still to come, and the strings of every page in the candidate's language | A typed code is checked, or a reload reads the entry |
| The device check, with the player's control of the volume and its strings | The waiting or start page of an examination that states one is shown |
| The player | The candidate waits, or an attempt or a review opens |

Where one does not load, the page says so, and asks for it again within 30 seconds. Try again loads the page again, since the files a page names are gone once a later release is served. A review that does not load leaves the results shown, with a notice, as does a score report that is not downloaded.

The kernel names to the player how an attempt ended, and does not tell a termination by an invigilator from one by the close of the examination: the page of a terminated attempt says which it was once the entry does. A page that slept as the attempt ended has it from the entry alone (`attempt_end`).

The PDF document of a score report is written by the assessment platform (`specs/platform/score-reports` "Report downloaded by its candidate"), which the result page asks for in its own language and the browser's time zone. In Safe Exam Browser that page offers none, but names the candidate's own browser and offers the link that leaves: the address filter of the configuration keeps Safe Exam Browser for macOS and iOS from a file that a page made, and the one for Windows saves it on the computer of the room. The lookup page takes the number from its address, `/reports/7K3M9QX2T4HW8RNC`, or from its field, and sends it alone: what follows `#`, the signed statement a QR code holds, stays in the browser.

What the candidate does next, such as going back from a review that is being opened, aborts the requests of what came before, as `<provatia-candidate>` does when it leaves the document.

The heading of a new page takes the focus, described by the text under it, so that a screen reader reads both, and the entry page gives it to the field. What changes later on the same page is said in a status region. VoiceOver drops what such a region says while the focus moves, so none says alone what the candidate must hear as a page comes.

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/candidate-interface test` | `test/unit/`, in Node.js: the flow, on answers each test gives, what the pages tell of an attempt, the words of the locales, and the sample sound |
| `scripts/test-gallery.sh packages/candidate-interface`, after `pnpm build` | `test/pictures/`, the pages on the answers of `stand-in.ts`, so that neither a platform nor a kernel runs. `states.ts` holds every state of a page, by the answers that lead to it: `pages.spec.ts` compares a screenshot of each, 1,280 and 320 pixels wide, with those committed, and `accessibility.spec.ts` checks each in both languages. The other files do what a candidate does |
| `pnpm --filter @provatia/candidate-interface test-kernel` | `test/pages/`, what the services alone decide, against a running kernel and the assessment platform their setup starts, on the bundle `pnpm build` writes |
| `pnpm --filter @provatia/candidate-interface test-screen-reader` | `test/screen-reader/`, the candidate interface's part of the [screen reader run](../../docs/testing.md#screen-reader-run): what VoiceOver says as a candidate enters and is admitted, on a macOS host, never in CI |
| `pnpm check-bundle-size`, after `pnpm build` | Fails when the compressed first load, the code of the page, the stylesheet, and the strings of `src/locales/first/` in the language that has the most, exceeds its budget: `platform/candidate-interface#First load of the candidate interface`; and so those of the score board, `platform/score-board#First load of the board`, and of the lookup page |

A test of a page belongs in `test/pictures/` unless a service has to decide what it asks. Those that compare no pixels run without the image too, in this directory, within a minute: `pnpm exec playwright test --config test/pictures --project=checks`.

The tests of `test/pages/` run by `pnpm test-with-kernel packages/candidate-interface` ([Suites against a kernel](../../docs/testing.md#suites-against-a-kernel)). Their setup starts the platform with [`@provatia/platform-testing`](../../tools/platform-testing/README.md) and signs a staff member in, with whom each test publishes an examination of `content/examination` through the API. They hold every request of every test to a candidate endpoint of the platform or of the kernel, and every link, form, `target`, and window that any page renders to the candidate pages, as [`recordWaysOut`](../../tools/player-testing/README.md#layout) records them.

The criteria of WCAG 2.2 level A and AA, by what checks them on the pages around the player, whose own are in [its table](../player-components/README.md#tests):

| Criteria | Checked by |
|---|---|
| 1.1.1, 1.2.2, 1.3.1, 1.3.5, 1.4.1 to 1.4.4, 1.4.12, 2.1.1, 2.2.1, 2.2.2, 2.4.1, 2.4.2, 2.4.4, 2.5.3, 2.5.8, 3.1.1, 3.1.2, 3.3.2, 4.1.2 | The axe-core rules, in part, on every state in `test/pictures/accessibility.spec.ts` |
| 1.4.4, 1.4.10 | The same file: each state 320 pixels wide, and with its text at 200 % |
| 1.4.11 | The tests of `@provatia/tokens`, on the colours the components put side by side |
| 2.1.1, 2.1.2, 2.4.3 | `test/pages/accessibility.spec.ts`, which takes the candidate from the access code to the review by the keyboard alone, and finds the focus on each page's heading; and in `test/pictures/`, `device-check.spec.ts`, and `results.spec.ts` for the choice of a result |
| 3.1.2 | `test/pictures/accessibility.spec.ts`: what staff wrote has a `lang` that names no language, but for a name within a sentence of the page, since the criterion exempts proper names |
| 3.3.1, 3.3.3 | `test/pictures/entry.spec.ts`, which reads what is said of a code that is wrong or not whole |
| 3.3.4 | `test/pictures/results.spec.ts`, as the cancel of a result is asked once more |
| 4.1.3 | `test/pictures/device-check.spec.ts` and `results.spec.ts`, which read what the status says |
| 1.2.1, 1.2.3 to 1.2.5, 1.3.2 to 1.3.4, 1.4.5, 1.4.13, 2.1.4, 2.3.1, 2.4.5 to 2.4.7, 2.4.11, 2.5.1, 2.5.2, 2.5.4, 2.5.7, 3.2.1 to 3.2.4, 3.2.6, 3.3.7, 3.3.8 | No test |
