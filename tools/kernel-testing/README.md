# Kernel testing

`@provatia/kernel-testing` holds what the tests that need a kernel share. `tools/provatia-kernel-testing` is its counterpart for the crates.

## Layout

Each module is a subpath of the package, such as `@provatia/kernel-testing/waits`, so that a test in a browser imports nothing of Node.js.

A test starts the attempt it opens by `startAttemptOf`, with the test and what sets the attempt apart, in Node.js and in a browser alike:

```ts
const { candidateSessionToken } = await startAttemptOf(PLANETS, {
  pnpDocument: pnpDocument("<line-reader/>"),
});
```

| File | Holds |
|---|---|
| `src/environment.ts` | The variables that name the kernel, the API credential, and the test CAT engine |
| `src/operator.ts` | Tenants created and API credentials issued, by the commands of the program that `PROVATIA_KERNEL_COMMAND` names |
| `src/cat-engine.ts` | The credentials the test CAT engine takes, and the requests that release a stage it holds or have it fail a call |
| `src/requests.ts` | A request to a kernel, with a timeout, sent again once after the `Retry-After` of a 503, that throws the kernel's refusal, with its status and problem details, when the kernel refuses it |
| `src/event-log.ts` | The events of a tenant's log, read page by page to its end |
| `src/management.ts` | The management requests, among them `startAttemptOf`, and the pages of a list read by its cursor |
| `src/management-in-browser.ts` | What `@provatia/kernel-testing/management` is in a browser: the requests about an attempt, each made by a command |
| `src/commands.ts` | Those commands, which a Vitest project names, since the API credential stays in Node.js |
| `src/setup.ts` | The global setup of a Vitest project, which gives its tests the kernel's address |
| `src/test-packages.ts` | The tests of `content/` that the suites deliver |
| `src/pnp-document.ts` | A PNP document around the supports a test names |
| `src/package-archive.ts` | A content package directory as a zip archive, whose tests name the test CAT engine at `PROVATIA_TEST_CAT_ENGINE_URL` in place of its default address |
| `src/planets-package.ts` | The prompt and correct choice of each item of the planets test, read from its documents |
| `src/candidate-files.ts` | The candidate file a file response refers to |
| `src/responses.ts` | A JSON response, as a stand-in for the kernel answers |
| `src/waits.ts` | `MAX_WAIT_MILLISECONDS`, how long a test waits at most, and `withinWait` and `eventWithinWait`, which fail a wait after it |
