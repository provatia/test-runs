import { defineConfig } from "@playwright/test";
import { runPort } from "@provatia/browser-testing/ports";
import {
  SCREEN_READER_PROJECT,
  SUITE_CONFIGURATION,
} from "@provatia/browser-testing/suite-configuration";

/** The port the staff interface is served on. */
const port = await runPort("PROVATIA_STAFF_INTERFACE_PORT");

/**
 * The tests of the staff interface's screens, against a running kernel
 * and the assessment platform `test/screens/setup.ts` starts, on the build
 * `pnpm build` writes.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  testDir: "test/screens",
  testMatch: "*.spec.ts",
  globalSetup: "./test/screens/setup.ts",
  // A second sign-in waits for the next time step of the authenticator,
  // 30 s at most.
  timeout: 120_000,
  // How long a step waits for a screen. While runs of the simulations kept
  // the load at about 30 on 10 processors, Playwright's 5 s failed 4 tests
  // of 154 on the screen that follows a sign-in.
  expect: { timeout: 30_000 },
  fullyParallel: true,
  use: { baseURL: `http://127.0.0.1:${port}` },
  projects: [
    { name: "chromium", use: { browserName: "chromium" } },
    SCREEN_READER_PROJECT,
  ],
});
