import { defineConfig } from "@playwright/test";
import { SCREEN_READER_PROJECT } from "@provatia/browser-testing/suite-configuration";

import { PLATFORM_CONFIGURATION } from "../steps/platform-configuration.ts";

/**
 * What VoiceOver says of what the reference simulations add to the
 * candidate pages, against a running kernel and the assessment platform
 * the setup of the simulations serves.
 */
export default defineConfig(PLATFORM_CONFIGURATION, {
  globalSetup: "../simulations/setup.ts",
  // An administrator publishes an examination of a reference simulation
  // through the staff interface before each test.
  timeout: 300_000,
  projects: [{ ...SCREEN_READER_PROJECT, testDir: "." }],
});
