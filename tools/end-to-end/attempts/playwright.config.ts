import { defineConfig } from "@playwright/test";
import { runPort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";
import { HOST_PAGE } from "@provatia/player-testing/host-page";

/** The port the host page is served on. */
const hostPagePort = await runPort("PROVATIA_HOST_PAGE_PORT");

/**
 * The attempts run in Chromium against a running kernel, on the host
 * page of `@provatia/player-testing`, whose origin differs from the
 * kernel's, with the player bundle `pnpm build` writes, which the player's
 * script `serve-page` serves, once `setup.ts` has imported the templates
 * package.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  timeout: 180_000,
  globalSetup: "./setup.ts",
  expect: { timeout: 60_000 },
  use: {
    browserName: "chromium",
    baseURL: `http://127.0.0.1:${hostPagePort}`,
  },
  webServer: {
    command: `pnpm --filter @provatia/player serve-page ${HOST_PAGE} ${hostPagePort}`,
    url: `http://127.0.0.1:${hostPagePort}/`,
    reuseExistingServer: false,
  },
});
