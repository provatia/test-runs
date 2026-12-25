/**
 * What the Playwright configurations of the suites share, whichever pages
 * they open: a run that fails says why without being run again.
 */
import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

/**
 * A test that fails leaves a picture of each of its open pages and a trace of
 * its steps and requests in `test-results/`, and a run that fails prints what
 * its services logged. Three runs of one simulation with a trace took 35 to
 * 36 s and three without 35 to 44 s, at a load of about 30 on 10 processors;
 * the runner's processor time rose from 5.7 to 7.9 s.
 *
 * Four tests run at once, also on the 4 processors of a machine of CI, where
 * Playwright would run two: the 213 tests of the staff interface took 14.4
 * minutes there, and two at once were not done with them after 30.
 */
export const SUITE_CONFIGURATION = defineConfig({
  workers: 4,
  reporter: [
    ["list"],
    [fileURLToPath(new URL("service-logs.ts", import.meta.url))],
  ],
  use: { screenshot: "only-on-failure", trace: "retain-on-failure" },
});

/**
 * The project of a suite that hears VoiceOver, which runs once per machine
 * and reads the window in front, so its tests run one at a time in a browser
 * with a window.
 */
export const SCREEN_READER_PROJECT = {
  name: "screen-reader",
  testDir: "test/screen-reader",
  workers: 1,
  use: { browserName: "chromium", headless: false },
} as const;
