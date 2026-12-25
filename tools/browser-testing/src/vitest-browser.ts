/** The browser Vitest runs the npm packages' browser tests in. */
import { playwright } from "@vitest/browser-playwright";

/**
 * The `browser` option of a Vitest project whose tests run in headless
 * Chromium, driven by Playwright. Each project takes a new one, since
 * Vitest names a project's browser instances after the project.
 */
export function chromium() {
  return {
    enabled: true,
    provider: playwright(),
    headless: true,
    instances: [{ browser: "chromium" as const }],
  };
}

/**
 * The `browser` option of a Vitest project whose tests run in headless
 * WebKit as well, which differs from Chromium in what it plays.
 */
export function webkit() {
  return { ...chromium(), instances: [{ browser: "webkit" as const }] };
}

/**
 * The `browser` option of a Vitest project whose tests run in headless
 * Chromium, Firefox, and WebKit, which each draw mathematics their own way.
 */
export function everyEngine() {
  return {
    ...chromium(),
    instances: [
      { browser: "chromium" as const },
      { browser: "firefox" as const },
      { browser: "webkit" as const },
    ],
  };
}

/**
 * The `browser` option of a Vitest project whose tests run in headless
 * Chromium that refuses to start media no person started, as a browser
 * does for a page the candidate has not yet pressed in; Playwright's own
 * Chromium starts any.
 */
export function chromiumRefusingAutoplay() {
  return {
    ...chromium(),
    provider: playwright({
      launchOptions: {
        args: ["--autoplay-policy=document-user-activation-required"],
      },
    }),
  };
}

/**
 * The `browser` option of a Vitest project whose tests use Chromium's fake
 * microphone, which the browser grants each page where `isAllowed`, and
 * refuses otherwise, as a candidate answers its request. On macOS, Chromium
 * asks the system for a microphone, fake or not, so the terminal the tests
 * run from needs access to the microphone (System Settings, Privacy &
 * Security, Microphone).
 */
export function chromiumWithMicrophone(isAllowed: boolean) {
  return {
    ...chromium(),
    provider: playwright({
      launchOptions: {
        args: [
          "--use-fake-device-for-media-stream",
          `--use-fake-ui-for-media-stream${isAllowed ? "" : "=deny"}`,
        ],
      },
    }),
  };
}
