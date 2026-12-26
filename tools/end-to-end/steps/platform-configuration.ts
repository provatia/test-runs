import { defineConfig } from "@playwright/test";
import { fakeMicrophone } from "@provatia/browser-testing/microphone";
import { runPort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

/** The port the assessment platform is served on. */
const port = await runPort("PROVATIA_PLATFORM_TEST_PORT");

/**
 * The longest a step waits for a page to show the next screen or offer a
 * control, so that a missing one fails its test at once. With four runs of
 * TOEIC at once beside ten busy processes, and each page slowed four times, a
 * screen came up to 10.2 s after a press, and with six runs up to 21.5 s.
 */
const MAX_SCREEN_MILLISECONDS = 30_000;

/** What the configurations of the suites with an assessment platform share. */
export const PLATFORM_CONFIGURATION = defineConfig(SUITE_CONFIGURATION, {
  expect: { timeout: MAX_SCREEN_MILLISECONDS },
  use: {
    browserName: "chromium",
    baseURL: `http://127.0.0.1:${port}`,
    // Neither that of a machine of CI nor UTC, so that a time shown by another
    // clock than the browser's is seen.
    timezoneId: "Asia/Jakarta",
    launchOptions: fakeMicrophone(true),
    actionTimeout: MAX_SCREEN_MILLISECONDS,
  },
});
