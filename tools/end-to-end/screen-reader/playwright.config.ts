import { defineConfig } from "@playwright/test";
import { fakeMicrophone } from "@provatia/browser-testing/microphone";
import { runPort } from "@provatia/browser-testing/ports";
import {
  SCREEN_READER_PROJECT,
  SUITE_CONFIGURATION,
} from "@provatia/browser-testing/suite-configuration";

/** The port the assessment platform is served on. */
const port = await runPort("PROVATIA_PLATFORM_TEST_PORT");

/**
 * What VoiceOver says of what the reference simulations add to the
 * candidate pages, against a running kernel and the assessment platform
 * the setup of the simulations serves.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  globalSetup: "../simulations/setup.ts",
  // An administrator publishes an examination of a reference simulation
  // through the staff interface before each test.
  timeout: 300_000,
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    actionTimeout: 10_000,
    launchOptions: fakeMicrophone(true),
  },
  projects: [{ ...SCREEN_READER_PROJECT, testDir: "." }],
});
