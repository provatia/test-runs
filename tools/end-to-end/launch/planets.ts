/** The part of a learner in the planets test. */
import { expect, type Page } from "@playwright/test";
import { planetsItems } from "@provatia/kernel-testing/planets-package";
import { endTest } from "@provatia/player-testing/end-test";

/**
 * Answers each item of the planets test correctly in the player on `page`,
 * which offers no break, and ends the attempt.
 */
export async function completePlanets(page: Page): Promise<void> {
  const items = planetsItems();
  for (const [index, { prompt, correct }] of items.entries()) {
    await expect(page.getByText(prompt, { exact: true })).toBeVisible();
    await expect(page.locator("provatia-break-control")).toHaveCount(0);
    await page.locator(`[data-choice-identifier="${correct}"]`).click();
    if (index < items.length - 1) {
      await page.locator('[part="next"]').click();
    }
  }
  await endTest(page);
  await expect(page.getByText("All your answers are saved.")).toBeVisible();
}
