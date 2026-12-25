import { defineConfig } from "@playwright/test";
import { freePort } from "@provatia/browser-testing/ports";
import { SUITE_CONFIGURATION } from "@provatia/browser-testing/suite-configuration";

// The port the assessment platform is served on: free when the run starts,
// so that runs share a machine. Each worker evaluates this file again with
// the runner's environment, and so takes the runner's port.
const port = (process.env["PROVATIA_PLATFORM_TEST_PORT"] ??= String(
  await freePort(),
));

/** The tag of the test that needs an organisation without a question. */
const FIRST = /@first/;

/**
 * The end-to-end test of an examination, in Chromium against a running
 * kernel and the assessment platform `setup.ts` serves with the builds of
 * both interfaces.
 */
export default defineConfig(SUITE_CONFIGURATION, {
  // The examination is held from an import to a release.
  timeout: 300_000,
  // How long a step waits for a screen. While runs of the simulations kept
  // the load at about 30 on 10 processors, Playwright's 5 s failed the
  // test on the screen that follows a sign-in.
  expect: { timeout: 30_000 },
  globalSetup: "./setup.ts",
  // The tests share an organisation, and all but one write questions in it.
  projects: [
    { name: "first", grep: FIRST },
    { name: "examination", grepInvert: FIRST, dependencies: ["first"] },
  ],
  use: {
    browserName: "chromium",
    baseURL: `http://127.0.0.1:${port}`,
    // A control that is missing fails the test at once, and not at the
    // end of the time the whole examination is given.
    actionTimeout: 10_000,
    // A fake microphone, which the browser grants the recording interaction
    // of a spoken answer.
    launchOptions: {
      args: [
        "--use-fake-device-for-media-stream",
        "--use-fake-ui-for-media-stream",
      ],
    },
  },
});
