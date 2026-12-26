import { defineConfig } from "@playwright/test";
import { FIREFOX_FAKE_MICROPHONE } from "@provatia/browser-testing/microphone";

import { SIMULATION_CONFIGURATION } from "../simulations/playwright.config.ts";

/** The two that between them hold every kind of question of them all. */
const EVERY_KIND = /candidates of (PTE Academic|TKA SD\/MI and SMP\/MTs) /;

/**
 * The two that between them hold every kind of question of those without a
 * recording, since Playwright's WebKit records nothing on Linux.
 */
const WITHOUT_RECORDING = /candidates of (IELTS Academic|TOEFL ITP) /;

/**
 * Each reference simulation taken with the keyboard alone and by touch on a
 * small screen, in Chromium, and two of them each in Firefox and WebKit too.
 */
export default defineConfig(SIMULATION_CONFIGURATION, {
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
