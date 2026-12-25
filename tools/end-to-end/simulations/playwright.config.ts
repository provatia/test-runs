import { defineConfig } from "@playwright/test";
import { fakeMicrophone } from "@provatia/browser-testing/microphone";
import { runPort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

/** The port the assessment platform is served on. */
const port = await runPort("PROVATIA_PLATFORM_TEST_PORT");

/**
 * The longest a step waits for the pages to show the next screen or offer a
 * control. With four runs of TOEIC at once beside ten busy processes, and
 * each page slowed four times, a screen came up to 10.2 s after a press, and
 * with six runs up to 21.5 s.
 */
const SCREEN_MILLISECONDS = 30_000;

/**
 * The runs of the simulations: each reference simulation taken as a
 * candidate does, in Chromium against a running kernel and the assessment
 * platform `setup.ts` serves, and then every script, judged with the runs in
 * the browser against the verdicts; and each taken with the keyboard alone
 * and by touch on a small screen.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  // A candidate answers every question of a test, and the 20 of EPS-TOPIK's
  // Listening hold them for at least 20 s each.
  timeout: 600_000,
  // What fails in this many of the tests fails in most: the rest of the run,
  // each waiting for a screen that does not come, says nothing more.
  maxFailures: 10,
  expect: { timeout: SCREEN_MILLISECONDS },
  globalSetup: "./setup.ts",
  use: {
    browserName: "chromium",
    baseURL: `http://127.0.0.1:${port}`,
    actionTimeout: SCREEN_MILLISECONDS,
    launchOptions: fakeMicrophone(true),
  },
  projects: [
    {
      name: "candidates",
      testMatch: "programmes/*.spec.ts",
    },
    {
      name: "verdicts",
      testMatch: "verdicts.spec.ts",
      dependencies: ["candidates"],
    },
    { name: "access", testMatch: "access.spec.ts" },
  ],
});
