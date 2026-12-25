# Player testing

`@provatia/player-testing` holds what the tests that drive the player share, from a page or from outside it.

## Layout

| Path | Holds |
|---|---|
| `src/modalities.ts` | The ways a candidate operates the player, the pointer, touch, the keyboard alone, and taps without dragging, and the gestures of each, as reaching a control or typing into a field |
| `src/parts.ts` | The selectors of the interactions' parts that the candidate's actions drive |
| `src/fixture-actions.ts` | The types of the candidate actions of the rendering fixtures, which a test in Node.js imports too, since the module imports nothing |
| `src/actions.ts` | `perform`, which performs a candidate action of the format of the rendering fixtures on an item renderer in a way of operating the player |
| `src/typing.ts` | `typeText`, which types into a field without the browser's keyboard |
| `src/frame-fields.ts` | The command of a Vitest project that touches the field a portable custom interaction shows in its frame |
| `src/api-report-commands.ts` | The commands of a Vitest project that record the calls the first test module of the portable custom interactions, `content/portable/modules/api.js`, reports on the console of any frame of the page |
| `src/api-reports.ts` | `reportCount` and `reportsUntil`, which read those calls in the page and wait for the one a test expects |
| `src/end-test.ts` | `checkAnswers` and `endTest`, which reach the page before the end and end the attempt as a candidate does |
| `src/host-page.html`, `src/host-page.ts` | The host page that the Playwright tests of `@provatia/player` and the end-to-end tests open the built player on, and `openHostPage`, which opens it for an attempt |
| `src/ways-out.ts` | `recordWaysOut`, which records each link, form, `target`, and window a page offers in any state, through its shadow roots, and `waysOutOf`, those that leave the addresses a test names |
| `src/indexed-db.ts` | `storedSaves`, the records of a store of the attempt controller in a page, of saves or of highlights, which a Playwright test reads too |
| `src/sample-test.ts` | `sampleItemReferences`, the item references of the sample test, `content/sample/test.xml`, each with the rendering fixture its item is copied from |
| `src/reference-device.ts` | `benchmarkIndex`, Lighthouse's BenchmarkIndex of a page, and `calibrate`, the search for the rate at which a machine's index is in the range Lighthouse calibrates its fourfold slowdown for |
| `test/` | The unit tests of `src/reference-device.ts` |
