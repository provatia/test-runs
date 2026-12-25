/**
 * The Playwright configurations of screenshots under test, one of which the
 * `test/gallery/playwright.config.ts` of a package exports: the paths here
 * are relative to that directory.
 */
import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

import { freePort } from "./ports.ts";

// The port the built gallery is served on: free when the run starts, so that
// runs share a machine. Each worker evaluates this file again with the
// runner's environment, and so takes the runner's port.
const port = (process.env["PROVATIA_GALLERY_PORT"] ??= String(
  await freePort(),
));

/** The script that serves a built gallery. */
const SERVER = fileURLToPath(new URL("serve-gallery.ts", import.meta.url));

/** The files whose tests compare a screenshot. */
const SCREENSHOT_TESTS = ["visual.spec.ts", "pages.spec.ts", "screens.spec.ts"];

/**
 * The visual tests, the project `screenshots`, compare screenshots with those
 * committed under `screenshots/`, which are taken in the Playwright container
 * image on linux/amd64, so the tests run in that image, by
 * `scripts/test-gallery.sh`. The project `checks` holds the others, which
 * pass on any platform of the image.
 */
export const SCREENSHOT_CONFIGURATION = defineConfig({
  snapshotPathTemplate: "{testDir}/screenshots/{arg}{ext}",
  // The slowest stories of the staff gallery, in three runs in the image at
  // load averages of 17 to 63 on 10 cores, took up to 64 s for a test of
  // WCAG, 33 s of it axe-core's analysis, and 5.6 s for two screenshots
  // alike; with Playwright's defaults of 30 s and 5 s, a run at 19 to 44
  // failed 40 of its 621 tests. Each timeout is about twice the slowest.
  timeout: 120_000,
  // The image renders the same pixels every time, so a screenshot must match
  // exactly: a changed token value changes them.
  expect: {
    timeout: 12_000,
    toHaveScreenshot: { threshold: 0, maxDiffPixels: 0 },
  },
  // A story without a committed screenshot fails; --update-snapshots writes
  // the screenshots.
  updateSnapshots: "none",
  fullyParallel: true,
  reporter: "list",
  use: {
    browserName: "chromium",
    baseURL: `http://127.0.0.1:${port}`,
    launchOptions: {
      args: [
        // A page is painted whole at each change. Painted in part, the
        // corners of a button came in two shades over 16 runs of one page,
        // and in one with this.
        "--disable-partial-raster",
        // A fake microphone, which the browser refuses every story, so that
        // the recording interaction shows the same state on any machine.
        "--use-fake-device-for-media-stream",
        "--use-fake-ui-for-media-stream=deny",
      ],
    },
  },
  projects: [
    { name: "screenshots", testMatch: SCREENSHOT_TESTS },
    { name: "checks", testIgnore: SCREENSHOT_TESTS },
  ],
});

/** The visual tests of a gallery that Storybook built. */
export const GALLERY_CONFIGURATION = defineConfig({
  ...SCREENSHOT_CONFIGURATION,
  webServer: {
    command: `node ${SERVER} ../../storybook-static ${port}`,
    url: `http://127.0.0.1:${port}/index.json`,
    reuseExistingServer: false,
  },
});
