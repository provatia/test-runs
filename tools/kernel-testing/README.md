# Kernel testing

`@provatia/kernel-testing` holds the helpers that the tests of the npm packages, the end-to-end tests, the browser helpers, and the performance suite share; Layout lists each. `tools/provatia-kernel-testing` is its counterpart for the crates.

## Layout

Each module is a subpath of the package, such as `@provatia/kernel-testing/setup`, so that a test in a browser imports nothing of Node.js.

| File | Holds |
|---|---|
| `src/environment.ts` | The variables that name the kernel, the API credential, and the test CAT engine |
| `src/cat-engine.ts` | The credentials the test CAT engine takes, and the requests that release a stage it holds or have it fail a call |
| `src/requests.ts` | A request to a kernel, with a timeout, sent again once after the `Retry-After` of a 503, that throws the kernel's refusal, with its status and problem details, when the kernel refuses it |
| `src/event-log.ts` | The events of a tenant's log, read page by page to its end |
| `src/management.ts` | The management requests, the pages of a list read by its cursor, and the packages of `content/` they import and deliver |
| `src/setup.ts` | The global setup, which starts an attempt for each opening the setup of a package's suite against a kernel names, in a delivery of the package and review policy it names, with the PNP document and a second connection where it asks for them |
| `src/provided.ts` | What a test reads of the setup, in Node.js or in a browser |
| `src/package-archive.ts` | A content package directory as a zip archive, whose tests name the test CAT engine at `PROVATIA_TEST_CAT_ENGINE_URL` in place of its default address |
| `src/planets-package.ts` | The planets package, and the prompt and correct choice of each item of its test, read from its documents |
| `src/candidate-files.ts` | The candidate file a file response refers to |
| `src/responses.ts` | A JSON response, as a stand-in for the kernel answers |
| `src/recorded.ts` | `asRecorded`, the responses a test gives as the kernel's result holds them |
| `src/waits.ts` | `MAX_WAIT_MILLISECONDS`, how long a test waits at most, and `withinWait` and `eventWithinWait`, which fail a wait after it |
