/** The browser Vitest runs the npm packages' browser tests in. */
import { playwright } from "@vitest/browser-playwright";

import { fakeMicrophone } from "./microphone.ts";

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
 * Chromium, Firefox, and WebKit. What asks for Chromium's protocol takes it
 * from `chromium-protocol.ts`, which leaves the others out.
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
 * The `browser` option of a Vitest project whose tests run in headless Firefox
 * as on a device without headphones or speakers, where it begins to play a
 * sound and then gives it up.
 */
export function firefoxWithoutSpeakers() {
  return {
    ...chromium(),
    provider: playwright({
      launchOptions: {
        firefoxUserPrefs: { "media.cubeb.force_null_context": true },
      },
    }),
    instances: [{ browser: "firefox" as const }],
  };
}

/**
 * The `browser` option of a Vitest project whose tests use Chromium's fake
 * microphone, granted where `isAllowed`.
 */
export function chromiumWithMicrophone(isAllowed: boolean) {
  return {
    ...chromium(),
    provider: playwright({ launchOptions: fakeMicrophone(isAllowed) }),
  };
}
