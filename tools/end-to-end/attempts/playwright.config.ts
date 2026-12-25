import { defineConfig } from "@playwright/test";
import { HOST_PAGE } from "@provatia/browser-testing/host-page";
import { freePort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

// The port the host page is served on: free when the run starts, so that
// runs share a machine. Each worker evaluates this file again with the
// runner's environment, and so takes the runner's port.
const hostPagePort = (process.env["PROVATIA_HOST_PAGE_PORT"] ??= String(
  await freePort(),
));

/**
 * The attempts run in Chromium against a running kernel, on the host
 * page of `@provatia/browser-testing`, whose origin differs from the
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
