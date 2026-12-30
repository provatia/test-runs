import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";
import { FIREFOX_FAKE_MICROPHONE } from "@provatia/browser-testing/microphone";

import { PLATFORM_CONFIGURATION } from "../steps/platform-configuration.ts";

/**
 * The two that between them hold every kind of question of them all, taken by
 * each hand.
 */
const EVERY_KIND = /candidates of (PTE Academic|TKA SD\/MI and SMP\/MTs) /;

/**
 * The two that between them hold every kind of question of those without a
 * recording, since Playwright's WebKit records nothing on Linux.
 */
const WITHOUT_RECORDING = /candidates of (IELTS Academic|TOEFL ITP) /;

/**
 * Each reference simulation taken in Chromium, and two of them each by the
 * keyboard alone and by touch in Firefox and WebKit too, against a running
 * kernel and the assessment platform `setup.ts` serves.
 */
export default defineConfig(PLATFORM_CONFIGURATION, {
  // A candidate goes through a whole test, which took up to 3 minutes on a
  // machine with nothing else to do.
  timeout: 600_000,
  // What fails in this many of the tests fails in most: the rest of the run,
  // each waiting for a screen that does not come, says nothing more.
  maxFailures: 10,
  globalSetup: fileURLToPath(new URL("setup.ts", import.meta.url)),
  // Each test has an examination of its own, and waits most of its time for a
  // recording or a least time to end: on the 4 processors of a machine of CI,
  // eight at once took 12.8 minutes for what four took 17.5.
  fullyParallel: true,
  workers: 8,
  projects: [
    { name: "chromium" },
    {
      name: "firefox",
      grep: EVERY_KIND,
      use: { browserName: "firefox", launchOptions: FIREFOX_FAKE_MICROPHONE },
    },
    {
      name: "webkit",
      grep: WITHOUT_RECORDING,
      use: { browserName: "webkit", launchOptions: {} },
    },
  ],
});
