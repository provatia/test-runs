import { defineConfig } from "@playwright/test";
import { SCREENSHOT_CONFIGURATION } from "@provatia/browser-testing/gallery-configuration";

/**
 * The screenshots of the staff interface's screens, of the build
 * `pnpm build` writes, whose files and requests `stand-in.ts` answers.
 */
export default defineConfig({
  ...SCREENSHOT_CONFIGURATION,
  // Each worker draws a whole application. In the emulated image on 10 loaded
  // cores, 4 took up to 11 s for a screen, and 10 exceeded the limit of 120 s.
  workers: 4,
  use: {
    ...SCREENSHOT_CONFIGURATION.use,
    // No server has this address.
    baseURL: "https://school.example",
    // The screens show times in the browser's language and time zone.
    locale: "en-US",
    timezoneId: "Asia/Jakarta",
  },
});
