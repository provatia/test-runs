# @provatia/candidate-interface

The candidate interface of the assessment platform: the pages on which a candidate enters an access code, waits for admission, starts and takes the examination in the complete player of [`@provatia/player`](../player/README.md), and reads a released result with its score report (`specs/platform/candidate-interface`, `specs/platform/score-reports`), the page of an examination's score board, which anyone with its address reads (`specs/platform/score-board`), and the lookup page of score reports, which anyone with a report's number reads. Its pages are Lit components on native form elements, and load Lit, the strings of the candidate's language, the player once an access code is accepted, and lean-qr as a score report opens, and nothing else.

## Use

With the assessment platform served locally as [Assessment platform](../../docs/platform.md#commands) describes:

```sh
pnpm --filter @provatia/candidate-interface serve
```

Vite serves the pages and sends the candidate endpoints' requests to the platform `PROVATIA_PLATFORM_URL` names, `http://127.0.0.1:8082` when it is unset; `pnpm --filter @provatia/candidate-interface build` writes the bundle to `dist/`, built for `/candidate/`, the path the assessment platform serves it under ([Pages](../../docs/platform.md#pages)), with `frame-script-hashes.json` as the staff interface's build writes it.

## Exports

The package exports no module: its build is the bundle of `index.html`, and then, apart, that of `board.html`, the score board at `/candidate/board.html#` and the examination's identifier, which `vite build --mode board` writes beside it so that neither page loads a chunk the other shares, and that of `report.html`, the lookup page, which `--mode report` writes so too and the assessment platform shows at `/reports/` and a report's number.

| Path | Holds |
|---|---|
| `unopened.html` | What each page says, in both languages, where its script has not run within 5 seconds, as in a browser too old for it. The build puts it into the page's element, whose shadow root then covers it |
| `src/app.ts` | `<provatia-candidate>`, the interface: it shows the page the flow leads to, in the candidate's language, with the player for an attempt and its review |
| `src/flow.ts` | The candidate's flow up to an accepted access code: the entry token in the tab's session storage, the requests that follow it, and the page each answer leads to, without an element or a text |
| `src/pages.ts` | The entry and message pages, each a template of native elements that wear the [parts of `@provatia/tokens`](../tokens/README.md#parts) |
| `src/accepted-code/` | What loads once an access code is accepted: `flow.ts`, the flow from the waiting page to the result; `pages.ts`, the waiting, start, attempt, end, result, and review pages, with their styles; and `drawing.ts`, which draws them and loads what each needs: the player, a score report, and the device check |
| `src/device-check.ts` | `<provatia-device-check>`, the check of the candidate's sound, and microphone, before Start |
| `src/api.ts` | The requests of the candidate endpoints |
| `src/board.ts` | `<provatia-score-board>`, the score board, read every 10 seconds while it is shown |
| `src/report-document.ts` | The score report a candidate opens from a result: its page, which prints on one A4 sheet with its QR code, and the request of its PDF document; loaded as a report is opened |
| `src/report-values.ts` | The values of a report as its pages show them, which the report and the lookup page share |
| `src/lookup.ts` | `<provatia-report-lookup>`, the lookup page: a number typed or taken from the address, and what its report shows |
| `src/language.ts`, `src/tab-storage.ts` | The choice of the language, and where the tab keeps it beside the entry token |
| `src/page-locale.ts` | The locale of a page that anyone opens, the board and the lookup page |
| `src/refusal-notice.ts` | Why a control was refused, above the control |
| `src/value-list.ts`, `src/column.ts`, `src/unseen.ts` | The list of labels and values, the column of a page, and what only a screen reader reads, which the entries share |
| `src/values.ts` | The text of an outcome's value, which the result pages and the board share |
| `src/locales/` | The strings of each locale, English and Indonesian: in `first/` those of the entry and message pages, and beside it those of every page, which `load.ts` loads, of the score board, and of the score reports |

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
  waiting -- "code entered elsewhere" --> elsewhere["You are waiting on another page"]
  entry -- "closed, released" --> result["Result page<br/>GET /v1/entry/results"]
  result <-- "POST /v1/entry/attempts/{attempt}/candidate-session-tokens" --> review["Review in the player"]
  result <-- "GET /v1/entry/reports/{report_number}" --> report["Score report<br/>printed, or saved as a PDF document<br/>POST /v1/entry/reports/{report_number}/document"]
  waiting -- "no answer" --> unanswered["This page could not be loaded<br/>Try again"]
  unanswered --> waiting
```

The entry token is kept in the tab's session storage, which a reload keeps and a new tab or a restarted browser does not. The duplicate of a tab has it too: a tab whose candidate session token is refused asks for another only while it is shown, so that the two do not take the attempt from each other. A reload reads the entry again and shows its page. The tab discards the token once it has no more use for it: the attempt ends, and its result is chosen where the candidate may cancel it, the entry is refused, the examination is closed, or the platform refuses the token. The result page alone keeps it in memory, for the review of an attempt, so a reload of that page asks for the access code again.

The entry page enters as soon as the code is whole, and takes one from the fragment of its address, `/candidate/#7K3M9QX2T4HW`, as a printed QR code gives it: a browser sends a fragment to no server, and the page removes it from its address, though not from the browser's list of visited pages ([threat model](../../docs/threat-model.md#limits)). Under the field it says why a code is refused: that it is not known, when the examination opens, in the browser's time zone, that no attempt is left, or to which examination the candidate was moved. A page shown again before the opening time it told asks for it anew, since an examination may be put off while a phone sleeps; from that time on the candidate enters by themselves, as an entry ends the page of another computer they may sit at by then. A code entered after the end of admission shows that the examination admits no one, and keeps no token.

The waiting page holds a waiting request of the assessment platform, which answers at the admission; an attempt open in another browser then goes on with no action of the candidate. The page takes a request as not answered 10 seconds after the end of its wait, and any other after 30 seconds, as the player does. One that is not answered is sent again after the [pause of the player](../../docs/player.md#the-life-of-an-answer), drawn at random and doubled from 1 to 30 seconds, so that a full room does not ask as one; at once as the device comes online; and by a hidden page once it is shown. From the second in a row, the page says that it gets no answer. The request after that asks for no wait, so that the page knows at once when it is back. A candidate who was refused, or whose code was entered again elsewhere, is led back to the entry page.

The start page shows the candidate's name, reference, and the examination, and says that the time begins at the press of Start. It holds a waiting request as the waiting page does, which tells it when admission ends or the code is entered elsewhere. Start loads the player first if it has not loaded, so that no time runs on an attempt the page cannot show, and then starts the attempt. A start that is refused keeps the page, and says beside Start why: that the examination could not start and the invigilator should be told, where the kernel refuses its context; that it is suspended; or that no answer came. Where the examination asks for a start code, Start sends the one typed in the field beside it, and a code that is wrong, or not yet released, is said to be under the field.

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

The sound is a WAVE file of three notes that the page makes, so none is loaded for it. An audio element plays it, and the recording, as the player plays the recordings of a test: an iPhone set to silent mutes the Web Audio API and not an audio element ([WebKit bug 237322](https://bugs.webkit.org/show_bug.cgi?id=237322)), so that a check through the one would fail where the test is heard. `<provatia-volume-control>`, the player's own control, sets its volume and holds it for the test, whose recordings then play at it; where the browser leaves the volume to the buttons of the device, as an iPhone's does, the control hides itself. The page asks the browser for the microphone itself, as the permissions policy of the candidate pages lets their own origin do, and records with `MediaRecorder`; it plays the recording back from memory, sends it in no request, and lets go of the microphone once the recording ends, of each sound once it has played, and of the recording once the page is left. A failure says what to do and to tell the invigilator, or whoever gave the code where entries are admitted automatically. Each step takes the focus with its words, and the status beside the controls says the sound's playing and ending, and the recording's. The seconds left of the recording stand in a timer, which a screen reader does not say by itself, since it would speak into the recording.

When the player reports that the kernel refused the candidate session token, the platform's answer to the request for a new one decides the page:

| Answer | Page |
|---|---|
| A candidate session token | The attempt goes on |
| 401, the entry token refused | The attempt continues in another browser |
| 409, the entry no longer admitted | That of the entry, read again |
| None, or a server error | Not loaded, with the token kept and Try again |

The first load holds the entry and message pages, with their strings in one language. A typed access code loads the flow and the pages after it, and the strings of every page in the candidate's language, so that they arrive with the answer to the code; a reload with an entry token loads them as the entry is read. The device check loads with the waiting or start page of an examination that states one, and with it the player's control of the volume and the player's strings, so that the candidates of the others do without it. Where one of them does not load, the page says that it could not be loaded, and Try again loads the page again.

The player loads while the candidate waits, or as an attempt or a review opens, by a dynamic `import()`. When it does not load, the attempt is shown as not loaded, and Try again loads the page again, whose entry token the tab keeps: the files a page names are gone once a later release is served. A review whose player does not load leaves the results shown, with a notice.

The end page says how the attempt ended, as the kernel names it to the player: by the candidate, at the end of its time, at the end of the examination, or by a termination. It says that every answer is saved only where the player does, once the kernel has answered for the last one, and what the candidate will read later, which the entry names. The kernel does not tell a termination by an invigilator from one by the close of the examination, so the page of a terminated attempt then says what the entry does, once the platform has learnt of the completion. A page that slept as the attempt ended has it from the entry alone (`attempt_end`, [How an entry token ended](../../docs/platform-api/admission.md#entry-tokens)). Where the examination lets its candidates cancel a result, the end page shows the result with Keep and Cancel; Cancel opens an alert dialog that says a cancelled result is never released, whose focus starts on Go back, and the page then says which was chosen.

Beside each result whose examination issues score reports stands the control that opens its report, or why it has none: that one is issued once the result is final, or that the attempt was terminated. The report loads with its page by a dynamic `import()`, and one that does not load leaves the results shown, with a notice. The page prints on one A4 sheet without its controls, with the QR code that lean-qr draws of what the report gives it to hold, at the error correction level M. Its PDF document is written by the assessment platform ([Score reports](../../docs/platform-api/results.md#score-reports)), which draws every script a report holds: the page sends it the language of the pages and the browser's time zone, in which the platform prints the completion date and the time of issue in its own words, and saves the document it answers. A document that is not downloaded leaves the page, which says so. The request of the document is in the page's own code, so that the first load holds none of it.

The lookup page takes the number from its address, `/reports/7K3M9QX2T4HW8RNC`, or from its field, at `/reports/` too, and sends it alone: what follows `#`, the signed statement a QR code holds, stays in the browser. It says whether the report is issued, with what it shows, or since when it is withdrawn, or that no report has the number, in the browser's language among those of the candidate pages.

What the candidate does next, such as going back from a review that is being opened, aborts the requests of what came before, as `<provatia-candidate>` does when it leaves the document.

The heading of a new page takes the focus, described by the text under it, so that a screen reader reads both, and the entry page gives it to the field; the heading of the attempt is read and not shown. VoiceOver drops what a live region says while the focus moves, so no page says in one alone what the candidate must hear.

The language is the first for which a locale exists of those the candidate's PNP document asks an interface to use, which the entry names, and then of the browser's, chosen by `selectLanguage` of `@provatia/player-components/languages`, as the player's is, otherwise English; the player is given the elements' locale of the same language. Every page of an accepted access code, but those that show the player, has a choice of the language at its top, which the tab keeps. The entry page is in the browser's language, also after a candidate's entry was refused, since the next access code may be another candidate's.

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/candidate-interface test` | The unit tests of the candidate's flow, in Node.js, on answers each test gives, and of what a report's page asks its PDF document to print and of its QR code |
| `pnpm --filter @provatia/candidate-interface test-kernel` | The tests of the pages in `test/pages/`, against a running kernel and the assessment platform their setup starts, on the bundle `pnpm build` writes |
| `scripts/test-gallery.sh packages/candidate-interface`, after `pnpm build` | `test/gallery/`: a screenshot of each page and state, 1,280 and 320 pixels wide and in each variant, compared with those committed, and that none scrolls sideways. `stand-in.ts` answers the files and the requests, so neither a platform nor a kernel runs |
| `pnpm --filter @provatia/candidate-interface test-screen-reader` | `test/screen-reader/`, the candidate interface's part of the [screen reader run](../../docs/testing.md#screen-reader-run): what VoiceOver says as a candidate enters and is admitted, on a macOS host, never in CI |
| `pnpm check-bundle-size`, after `pnpm build` | Fails when the compressed first load, the code of the page, the stylesheet, and the strings of `src/locales/first/` in the language that has the most, exceeds its budget: `platform/candidate-interface#First load of the candidate interface`; and so those of the score board, `platform/score-board#First load of the board`, and of the lookup page |

The tests of the pages need the variables and the kernel of [Suites against a kernel](../../docs/testing.md#suites-against-a-kernel), `PROVATIA_OPERATOR_CREDENTIAL` and `PROVATIA_PLATFORM_DATABASE_URL` among them, and `provatia-platform` built by `cargo build`; their setup starts the platform with [`@provatia/platform-testing`](../../tools/platform-testing/README.md), serving the bundle, signs a staff member in, with whom each test publishes an examination of `content/examination` through the API, and the tests open the pages at `/candidate/`. They run the screen check of the entry, waiting, start, end, and result pages and of a review in English and Indonesian, with the keyboard alone, and of the device check, the score board, a score report, and the lookup page, and hold every request of every test to a candidate endpoint of the platform or of the kernel, and every link, form, `target`, and window that any page of any test renders to the candidate pages, as [`recordWaysOut`](../../tools/browser-testing/README.md#layout) records them.

The criteria of WCAG 2.2 level A and AA, by what checks them on the pages around the player, whose own are in [its table](../player-components/README.md#tests):

| Criteria | Checked by |
|---|---|
| 1.1.1, 1.2.2, 1.3.1, 1.3.5, 1.4.1 to 1.4.4, 1.4.12, 2.1.1, 2.2.1, 2.2.2, 2.4.1, 2.4.2, 2.4.4, 2.5.3, 2.5.8, 3.1.1, 3.1.2, 3.3.2, 4.1.2 | The axe-core rules, in part, on each page the screen check above is run on |
| 1.4.4, 1.4.10 | `accessibility.spec.ts`: each page 320 pixels wide, and with its text at 200 %; `test/gallery/` for the pages it does not reach |
| 1.4.11 | The tests of `@provatia/tokens`, on the colours the components put side by side |
| 2.1.1, 2.1.2, 2.4.3 | `accessibility.spec.ts` and `device-check.spec.ts`, which take the candidate from the access code to the review by the keyboard alone, and find the focus on each page's heading |
| 3.3.1, 3.3.3 | `entry.spec.ts`, which reads what is said of a code that is wrong or not whole |
| 3.3.4 | `accessibility.spec.ts`, as the cancel of a result is asked once more |
| 4.1.3 | `device-check.spec.ts` and `report.spec.ts`, which read what the status says |
| 1.2.1, 1.2.3 to 1.2.5, 1.3.2 to 1.3.4, 1.4.5, 1.4.13, 2.1.4, 2.3.1, 2.4.5 to 2.4.7, 2.4.11, 2.5.1, 2.5.2, 2.5.4, 2.5.7, 3.2.1 to 3.2.4, 3.2.6, 3.3.7, 3.3.8 | No test |
