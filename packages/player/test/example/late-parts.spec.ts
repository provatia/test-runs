/**
 * Code that loads after the first of the player, in several files of which one
 * does not arrive, in the bundle as a page loads it.
 */
import { expect, test } from "@playwright/test";
import { openHostPage } from "@provatia/browser-testing/host-page";

import { startEssay } from "../started-attempts.ts";

/** A file that the code of the essay's interaction imports. */
const IMPORTED = /\/bundle\/assets\/text-interaction-[\w-]+\.js$/;

/** player/rendering#Connection lost while a question's code loads */
test("a question whose code arrived in part is shown once it is asked for again", async ({
  page,
}) => {
  await page.route(IMPORTED, (route) => route.abort());
  await openHostPage(page, await startEssay("late-parts"));
  const again = page.locator('[part="unloaded"] button');
  await expect(again).toBeVisible();
  await page.unroute(IMPORTED);
  await again.click();
  await expect(
    page.locator("provatia-extended-text-interaction textarea"),
  ).toBeVisible();
  await expect(again).toHaveCount(0);
});
