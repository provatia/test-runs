# Browser testing

`@provatia/browser-testing` holds the helpers of the npm packages' tests in a browser; Layout lists each.

## Commands

| Command | Does |
|---|---|
| `pnpm --filter @provatia/browser-testing test` | Runs the unit tests of `test/` in Node.js |

## Layout

| Path | Holds |
|---|---|
| `src/vitest-browser.ts` | The browser configuration of a Vitest project |
| `src/api-report-commands.ts` | The commands of a Vitest project that record the calls the first test module of the portable custom interactions, `content/portable/modules/api.js`, reports on the console of any frame of the page |
| `src/api-reports.ts` | `reportCount` and `reportsUntil`, which read those calls in the page and wait for the one a test expects |
| `src/shadow-roots.ts` | Finding what components show, and where the focus is, through their shadow roots |
| `src/modalities.ts` | The ways a candidate operates the player, the pointer, touch, the keyboard alone, and taps without dragging, and the gestures of each, as reaching a control or typing into a field |
| `src/keys.ts` | `pressAt` and `pressEnterAt`, which press a key at a time the test states, for what depends on how soon a key follows another |
| `src/parts.ts` | The selectors of the interactions' parts that the candidate's actions drive |
| `src/fixture-actions.ts` | The types of the candidate actions of the rendering fixtures, which a test in Node.js imports too, since the module imports nothing |
| `src/actions.ts` | `perform`, which performs a candidate action of the format of the rendering fixtures on an item renderer in a way of operating the player |
| `src/sample-test.ts` | `sampleItemReferences`, the item references of the sample test, `content/sample/test.xml`, each with the rendering fixture its item is copied from |
| `src/frame-fields.ts` | The command of a Vitest project that touches the field a portable custom interaction shows in its frame |
| `src/events.ts` | `nextEvent`, the next event of a type a target dispatches |
| `src/voice-over.ts` | `expectSpoken`, which waits until VoiceOver says a phrase, in the [screen reader run](../../docs/testing.md#screen-reader-run) |
| `src/typing.ts` | `typeText`, which types into a field without the browser's keyboard |
| `src/string-pairs.ts` | `pairs`, each string of an interface in English beside the one in Indonesian |
| `src/another-origin.ts` | What a page may do with another origin, for the tests of its content security policy: be shown in its frame, load its script, and send a portable custom interaction's frame there |
| `src/portable-answer.ts` | `answerPortable`, which answers the portable custom interaction of `content/portable/` and expects the kernel to record it |
| `src/ways-out.ts` | `recordWaysOut`, which records each link, form, `target`, and window a page offers in any state, through its shadow roots, and `waysOutOf`, those that leave the addresses a test names |
| `src/indexed-db.ts` | `storedSaves`, the records of a store of the attempt controller in a page, of saves or of highlights, which a Playwright test reads too |
| `src/end-test.ts` | `checkAnswers` and `endTest`, which reach the page before the end and end the attempt as a candidate does |
| `src/host-page.html`, `src/host-page.ts` | The host page that the Playwright tests of `@provatia/player` and the end-to-end tests open the built player on, and `openHostPage`, which opens it for an attempt |
| `src/gallery.ts` | `builtGallery`, the stories and documentation pages of a gallery Storybook built, which fails while a source of the gallery is newer than the build |
| `src/gallery-configuration.ts`, `src/serve-gallery.ts` | The Playwright configuration of a gallery's tests, and the server of the built gallery it starts |
| `src/gallery-tests.ts` | The tests of a gallery a package declares in its Playwright suite: a screenshot of each story in each variant, the axe-core rules of WCAG 2.2 level AA on each, and each entry's page of its documentation and every story |
| `src/wcag.ts` | `WCAG_TAGS`, the tags of the axe-core rules of WCAG 2.2 level AA, and `wcagFindings`, the results of a run that fail a test, given those left undecided that a package's tests accept |
| `src/services.ts` | Starting a service's executable, reading what it prints, waiting until it answers, and stopping it |
| `src/suite-configuration.ts`, `src/service-logs.ts` | What the Playwright configurations of the suites share: a test that fails leaves a picture of each open page and a trace, and a run that fails prints the last lines of its services' logs, and their requests that were slow or got no answer |
| `src/static-server.ts` | Serving a test page's files as a production server does |
| `src/reference-device.ts` | `benchmarkIndex`, Lighthouse's BenchmarkIndex of a page, and `calibrate`, the search for the rate at which a machine's index is in the range Lighthouse calibrates its fourfold slowdown for |
| `src/ports.ts` | `freePort`, a port of the loopback interface that nothing listens on and the system gives to nobody else, and `listeningPort`, the one a server listens on |
| `test/` | The unit tests of `src/reference-device.ts`, `src/services.ts`, and `src/service-logs.ts` |
