import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { defineConfig } from "@playwright/test";
import { freePort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

// The port the assessment platform is served on, and the directory of
// results that the setup of the simulations removes: chosen when the run
// starts. Each worker evaluates this file again with the runner's
// environment, and so takes the runner's.
const port = (process.env["PROVATIA_PLATFORM_TEST_PORT"] ??= String(
  await freePort(),
));
process.env["PROVATIA_SIMULATION_RESULTS"] ??= mkdtempSync(
  join(tmpdir(), "provatia-screen-reader-"),
);

/**
 * What VoiceOver says of what the reference simulations add to the
 * candidate pages, against a running kernel and the assessment platform
 * the setup of the simulations serves. VoiceOver runs once per machine
 * and reads the window in front, so the tests run one at a time in a
 * browser with a window.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  testMatch: "*.spec.ts",
  globalSetup: "../simulations/setup.ts",
  workers: 1,
  // An administrator publishes an examination of a reference simulation
  // through the staff interface before each test.
  timeout: 300_000,
  use: {
    browserName: "chromium",
    baseURL: `http://127.0.0.1:${port}`,
    headless: false,
    actionTimeout: 10_000,
    // A fake microphone, which the browser grants the recording
    // interaction.
    launchOptions: {
      args: [
        "--use-fake-device-for-media-stream",
        "--use-fake-ui-for-media-stream",
      ],
    },
  },
});
