/** What stands in the question's place once the test is over. */
import { expect, test } from "@playwright/test";
import {
  startAttemptOf,
  terminateAttempt,
} from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { openHostPage } from "@provatia/player-testing/host-page";

/** player/design-system#Word wider than the screen */
test("with text at 200%, no word of how the test ended makes the page wider than a phone", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 640 });
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken, "id");
  await page.addStyleTag({ content: "html { font-size: 200%; }" });
  await page.locator("input[data-choice-identifier]").first().waitFor();
  await terminateAttempt(attempt);
  await expect(page.locator("provatia-player .over h2")).toHaveText(
    "Pengerjaan Anda dihentikan.",
  );
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(
    320,
  );
});
