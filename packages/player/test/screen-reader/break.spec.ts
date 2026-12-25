import { voiceOverTest as test } from "@guidepup/playwright";
import { expect } from "@playwright/test";
import { openHostPage } from "@provatia/browser-testing/host-page";
import { expectSpoken } from "@provatia/browser-testing/voice-over";

import { startAttemptWithBreaks } from "../kernel/attempt-commands.ts";

/** The limit of breaks, whose last minute begins 15 seconds into the first. */
const BREAK_SECONDS = 75;

/** player/shell#Break by keyboard and screen reader */
test("VoiceOver says that the attempt is on a break its candidate takes with the keyboard and that the time stands still, that the last minute has begun, and the question once they return", async ({
  page,
  voiceOver,
}) => {
  const { candidateSessionToken } = await startAttemptWithBreaks(BREAK_SECONDS);
  await openHostPage(page, candidateSessionToken);
  await expect(page.locator("provatia-item textarea")).toBeVisible();
  await expect(page.locator('[part="break"]')).toBeVisible();
  await voiceOver.navigateToWebContent();

  await voiceOver.press("Tab", { capture: false });
  await expectSpoken("Highlight");
  await voiceOver.press("ArrowRight", { capture: false });
  await expectSpoken("Take a break");
  await voiceOver.press("Space", { capture: false });
  await expectSpoken("You are on a break. Your time stands still.");
  await expectSpoken("The last minute of your break time has begun.");

  await voiceOver.press("Tab", { capture: false });
  await expectSpoken("Go on with the test");
  await voiceOver.press("Space", { capture: false });
  await expect(page.locator('provatia-player [part="item"]')).toBeFocused();
  await voiceOver.press("Tab", { capture: false });
  await expectSpoken("How high is this volcano of Mars?");
});
