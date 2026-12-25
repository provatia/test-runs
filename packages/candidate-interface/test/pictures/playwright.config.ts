import { defineConfig } from "@playwright/test";
import { SCREENSHOT_CONFIGURATION } from "@provatia/browser-testing/gallery-configuration";

/**
 * The screenshots of the candidate pages, of the build `pnpm build` writes,
 * whose files and requests `stand-in.ts` answers.
 */
export default defineConfig({
  ...SCREENSHOT_CONFIGURATION,
  use: {
    ...SCREENSHOT_CONFIGURATION.use,
    // No server has this address, which the start page shows.
    baseURL: "https://school.example",
    // The pages show times in the browser's language and time zone.
    locale: "en-US",
    timezoneId: "Asia/Jakarta",
  },
});
