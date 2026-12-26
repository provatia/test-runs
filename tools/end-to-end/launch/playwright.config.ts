import { defineConfig } from "@playwright/test";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

/**
 * The launches run in every engine, since each keeps the cookies and the
 * storage of a frame by rules of its own, against a running kernel, with the
 * LTI tool and the test learning platform that `setup.ts` starts.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  globalSetup: "./setup.ts",
  projects: [
    { name: "chromium", use: { browserName: "chromium" } },
    { name: "firefox", use: { browserName: "firefox" } },
    { name: "webkit", use: { browserName: "webkit" } },
  ],
});
