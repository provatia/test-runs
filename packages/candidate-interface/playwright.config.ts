import { defineConfig } from "@playwright/test";
import { freePort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";

// The port the candidate interface is served on: free when the run starts, so
// that runs share a machine. Each worker evaluates this file again with
// the runner's environment, and so takes the runner's port.
const port = (process.env["PROVATIA_CANDIDATE_INTERFACE_PORT"] ??= String(
  await freePort(),
));

/**
 * The tests of the candidate interface's pages, against a running kernel
 * and the assessment platform `test/pages/setup.ts` starts, on the build
 * `pnpm build` writes.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  testDir: "test/pages",
  testMatch: "*.spec.ts",
  globalSetup: "./test/pages/setup.ts",
  // A test prepares an examination through the API and takes an attempt.
  timeout: 120_000,
  // The waits of the player's tests against a kernel, which these pages
  // hold, where Playwright's 5 s fails under load.
  expect: { timeout: MAX_WAIT_MILLISECONDS },
  fullyParallel: true,
  use: { baseURL: `http://127.0.0.1:${port}` },
  projects: [
    { name: "chromium", use: { browserName: "chromium" } },
    {
      name: "screen-reader",
      testDir: "test/screen-reader",
      // VoiceOver runs once per machine and reads the window in front, so
      // its tests run one at a time in a browser with a window.
      workers: 1,
      use: { browserName: "chromium", headless: false },
    },
  ],
});
