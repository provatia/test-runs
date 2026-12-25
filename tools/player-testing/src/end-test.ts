/** Ending the attempt that the player on a page shows, as a candidate does. */
import type { Page } from "@playwright/test";

/**
 * Asks for the page that comes before the end: from the list of questions,
 * where there is one, and otherwise by the control of the navigation.
 */
export async function checkAnswers(page: Page): Promise<void> {
  const navigation = page.locator("provatia-navigation");
  await navigation.locator('[part="next"], [part="check"]').first().waitFor();
  const place = navigation.locator('[part="place"]');
  if (await place.isVisible()) {
    await place.click();
    await page.locator('provatia-progress [part="check"]').click();
  } else {
    await navigation.locator('[part="check"], [part="end-test"]').click();
  }
}

/** Ends the attempt from the page that comes before the end. */
export async function endTest(page: Page): Promise<void> {
  await checkAnswers(page);
  await page.locator('provatia-answer-check [part="end-test"]').click();
}
