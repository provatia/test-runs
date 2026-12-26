/** An attempt on the player page of the LTI tool: its learner, and its client. */
import { expect, type Page } from "@playwright/test";
import { CandidateClient } from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import { planetsItems } from "@provatia/kernel-testing/planets-package";
import { endTest } from "@provatia/player-testing/end-test";

/**
 * Answers each item of the planets test correctly in the player on `page`,
 * and ends the attempt.
 */
export async function completePlanets(page: Page): Promise<void> {
  const items = planetsItems();
  for (const [index, { prompt, correct }] of items.entries()) {
    await expect(page.getByText(prompt, { exact: true })).toBeVisible();
    await page.locator(`[data-choice-identifier="${correct}"]`).click();
    if (index < items.length - 1) {
      await page.locator('[part="next"]').click();
    }
  }
  await endTest(page);
  await expect(page.getByText("All your answers are saved.")).toBeVisible();
}

/** A client of the attempt that the player on `page` shows. */
export async function playerClient(page: Page): Promise<CandidateClient> {
  const token = await page.locator("provatia-player").getAttribute("token");
  if (token === null) {
    throw new Error("the player page holds no candidate session token");
  }
  return CandidateClient.connect({
    baseUrl: kernelUrl(),
    candidateSessionToken: token,
  });
}
