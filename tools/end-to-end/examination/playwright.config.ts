import { defineConfig } from "@playwright/test";

import { PLATFORM_CONFIGURATION } from "../steps/platform-configuration.ts";

/** The tag of the test that needs an organisation without a question. */
const FIRST = /@first/;

/**
 * The end-to-end test of an examination, in Chromium against a running
 * kernel and the assessment platform `setup.ts` serves with the builds of
 * both interfaces.
 */
export default defineConfig(PLATFORM_CONFIGURATION, {
  // The examination is held from an import to a release.
  timeout: 300_000,
  globalSetup: "./setup.ts",
  // The tests share an organisation, and all but one write questions in it.
  projects: [
    { name: "first", grep: FIRST },
    { name: "examination", grepInvert: FIRST, dependencies: ["first"] },
  ],
});
