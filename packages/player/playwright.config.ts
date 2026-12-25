import { defineConfig } from "@playwright/test";
import { HOST_PAGE } from "@provatia/browser-testing/host-page";
import { freePort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";

// The ports `scripts/serve-page.ts` serves the host page of the tests and
// the player guide's example page on: free when the run starts, so that
// runs share a machine. Each worker evaluates this file again with the
// runner's environment, and so takes the runner's ports.
const hostPagePort = (process.env["PROVATIA_HOST_PAGE_PORT"] ??= String(
  await freePort(),
));
const examplePort = (process.env["PROVATIA_EXAMPLE_PORT"] ??= String(
  await freePort(),
));

/** The size of a small phone. */
const SMALL_SCREEN = { width: 320, height: 560 };

/**
 * The tests a browser driven from outside the page runs, each on a page
 * whose origin differs from the kernel's, with the built bundle: on the
 * host page, those that close and reopen the page, that request reduced
 * motion, that measure where things lie on a small screen, that count the
 * code loaded before the first item, and that measure the player's times on
 * the reference device through the Chrome DevTools Protocol; on the host
 * page and on a page of the item renderer alone, what VoiceOver says; and
 * the attempt on the example page of the player guide. The example
 * page and the small screen are tested in WebKit too, the engine of every
 * browser on an iPhone.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  testMatch: "*.spec.ts",
  // The waits of the player's tests against a kernel, where Playwright's
  // 5 s fails under load.
  expect: { timeout: MAX_WAIT_MILLISECONDS },
  use: { browserName: "chromium" },
  projects: [
    {
      name: "resume",
      testDir: "test/resume",
      use: { baseURL: `http://127.0.0.1:${hostPagePort}` },
    },
    {
      name: "motion",
      testDir: "test/motion",
      use: { baseURL: `http://127.0.0.1:${hostPagePort}` },
    },
    {
      name: "small-screen",
      testDir: "test/small-screen",
      use: {
        baseURL: `http://127.0.0.1:${hostPagePort}`,
        viewport: SMALL_SCREEN,
      },
    },
    {
      name: "small-screen-webkit",
      testDir: "test/small-screen",
      use: {
        baseURL: `http://127.0.0.1:${hostPagePort}`,
        browserName: "webkit",
        viewport: SMALL_SCREEN,
      },
    },
    {
      name: "budget",
      testDir: "test/budget",
      testMatch: "budget.spec.ts",
      // A trace would take processor time from what is measured.
      use: { baseURL: `http://127.0.0.1:${hostPagePort}`, trace: "off" },
    },
    {
      name: "code-budget",
      testDir: "test/budget",
      testMatch: "code.spec.ts",
      use: { baseURL: `http://127.0.0.1:${hostPagePort}` },
    },
    {
      name: "screen-reader",
      testDir: "test/screen-reader",
      // VoiceOver runs once per machine and reads the window in front, so
      // its tests run one at a time in a browser with a window. The walk
      // through the sample test took 4.6 minutes on macOS 27.
      workers: 1,
      timeout: 10 * 60 * 1000,
      use: {
        baseURL: `http://127.0.0.1:${hostPagePort}`,
        headless: false,
      },
    },
    {
      name: "example",
      testDir: "test/example",
      use: { baseURL: `http://127.0.0.1:${examplePort}` },
    },
    {
      name: "example-webkit",
      testDir: "test/example",
      use: {
        baseURL: `http://127.0.0.1:${examplePort}`,
        browserName: "webkit",
      },
    },
  ],
  webServer: [
    {
      command: `node scripts/serve-page.ts ${HOST_PAGE} ${hostPagePort}`,
      url: `http://127.0.0.1:${hostPagePort}/`,
      reuseExistingServer: false,
    },
    {
      command: `node scripts/serve-page.ts example/index.html ${examplePort}`,
      url: `http://127.0.0.1:${examplePort}/`,
      reuseExistingServer: false,
    },
  ],
});
