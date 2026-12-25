import { defineConfig } from "@playwright/test";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

/**
 * The launches run in Chromium against a running kernel, with the LTI tool
 * and the test learning platform that `setup.ts` starts.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  timeout: 60_000,
  globalSetup: "./setup.ts",
  use: { browserName: "chromium" },
});
