# Browser testing

`@provatia/browser-testing` holds what the tests in a browser share, whatever they test. What only those that drive the player need is in [`@provatia/player-testing`](../player-testing/README.md).

## Layout

| Path | Holds |
|---|---|
| `src/vitest-browser.ts` | The browser configuration of a Vitest project |
| `src/chromium-protocol.ts` | `chromiumProtocol`, Chromium's DevTools Protocol, for a test that runs in every engine: in Firefox and WebKit it ends there as skipped |
| `src/shadow-roots.ts` | Finding what components show, and where the focus is, through their shadow roots |
| `src/contrast.ts` | `contrastOf`, the contrast ratio of two colours a page shows |
| `src/keys.ts` | `pressAt` and `pressEnterAt`, which press a key at a time the test states, for what depends on how soon a key follows another |
| `src/events.ts` | `nextEvent`, the next event of a type a target dispatches |
| `src/voice-over.ts` | `expectSpoken`, which waits until VoiceOver says a phrase, in the [screen reader run](../../docs/testing.md#screen-reader-run) |
| `src/another-origin.ts` | What a page may do with another origin, for the tests of its content security policy: be shown in its frame, load its script, and send a portable custom interaction's frame there |
| `src/gallery.ts` | `builtGallery`, the stories and documentation pages of a gallery Storybook built, which fails while a source of the gallery is newer than the build |
| `src/gallery-configuration.ts`, `src/serve-gallery.ts` | The Playwright configuration of a gallery's tests, and the server of the built gallery it starts |
| `src/gallery-tests.ts` | The tests of a gallery a package declares in its Playwright suite: a screenshot of each story, the axe-core rules of WCAG 2.2 level AA on each in each variant, and each entry's page of its documentation and every story |
| `src/layout.ts` | `layoutFailures`, what of a page a person cannot read or press with its text as it is and at 200 %: a page wider than its window, a text cut short, and what lies over something else |
| `src/wcag.ts` | `WCAG_TAGS`, the tags of the axe-core rules of WCAG 2.2 level AA, `wcagResults`, what these say of a page and its frames, and `wcagFindings`, the results that fail a test, given those left undecided that a package's tests accept |
| `src/services.ts` | Starting a service's executable, reading what it prints, waiting until it answers, and stopping it |
| `src/suite-configuration.ts`, `src/service-logs.ts` | What the Playwright configurations of the suites share, and their project that hears VoiceOver: a test that fails leaves a picture of each open page and a trace, and a run that fails prints the last lines of its services' logs, and their requests that were slow or got no answer |
| `src/static-server.ts` | Serving a test page's files as a production server does |
| `src/ports.ts` | `freePort`, a port of the loopback interface that nothing listens on and the system gives to nobody else; `runPort`, the one a run of Playwright serves its pages on, which its setup and its workers read too; and `listeningPort`, the one a server listens on |
| `src/microphone.ts` | `fakeMicrophone`, the launch options of Chromium with its fake microphone, granted or refused, and `FIREFOX_FAKE_MICROPHONE`, those of Firefox |
| `test/` | The unit tests of `src/services.ts` and `src/service-logs.ts` |
