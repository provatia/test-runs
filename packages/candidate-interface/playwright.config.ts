import { defineConfig } from "@playwright/test";
import { runPort } from "@provatia/browser-testing/ports";
import {
  SCREEN_READER_PROJECT,
  SUITE_CONFIGURATION,
} from "@provatia/browser-testing/suite-configuration";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";

/** The port the candidate interface is served on. */
const port = await runPort("PROVATIA_CANDIDATE_INTERFACE_PORT");

/**
 * The tests of the candidate interface's pages, against a running kernel
 * and the assessment platform `test/pages/setup.ts` starts, on the build
 * `pnpm build` writes.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  testDir: "test/pages",
  testMatch: "*.spec.ts",
  globalSetup: "./test/pages/setup.ts",
  // A test with VoiceOver waits up to 20 s for each phrase.
  timeout: 120_000,
  // The waits of the player's tests against a kernel, which these pages
  // hold, where Playwright's 5 s fails under load.
  expect: { timeout: MAX_WAIT_MILLISECONDS },
  fullyParallel: true,
  use: { baseURL: `http://127.0.0.1:${port}` },
  projects: [
    // The slowest took 8 s on a machine of CI, and a wait takes 12 s to fail.
    { name: "chromium", timeout: 30_000, use: { browserName: "chromium" } },
    SCREEN_READER_PROJECT,
  ],
});
