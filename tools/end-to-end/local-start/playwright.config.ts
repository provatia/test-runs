import { defineConfig } from "@playwright/test";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

/**
 * The browser tests of the local start run in Chromium against the
 * installation `pnpm serve-local` starts, which
 * `scripts/test-local-start.sh` names to it.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  timeout: 180_000,
  use: { browserName: "chromium" },
});
