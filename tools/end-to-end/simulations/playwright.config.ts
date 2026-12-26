import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

import { PLATFORM_CONFIGURATION } from "../steps/platform-configuration.ts";

/**
 * A reference simulation taken in Chromium against a running kernel and the
 * assessment platform `setup.ts` serves.
 */
export const SIMULATION_CONFIGURATION = defineConfig(PLATFORM_CONFIGURATION, {
  // A candidate answers every question of a test, and the 20 of EPS-TOPIK's
  // Listening hold them for at least 20 s each.
  timeout: 600_000,
  // What fails in this many of the tests fails in most: the rest of the run,
  // each waiting for a screen that does not come, says nothing more.
  maxFailures: 10,
  globalSetup: fileURLToPath(new URL("setup.ts", import.meta.url)),
});

/**
 * Each reference simulation taken as its candidates take it, and then every
 * script, judged with the runs in the browser against the verdicts.
 */
export default defineConfig(SIMULATION_CONFIGURATION, {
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
  ],
});
