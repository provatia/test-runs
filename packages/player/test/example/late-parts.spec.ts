/**
 * Code that loads after the first of the player, in several files of which one
 * does not arrive, in the bundle as a page loads it.
 */
import { expect, test } from "@playwright/test";
import { checkAnswers } from "@provatia/player-testing/end-test";
import { openHostPage } from "@provatia/player-testing/host-page";

import { startEssay } from "../essay.ts";

/** A file that the code of the essay's interaction imports. */
const IMPORTED = /\/bundle\/assets\/text-interaction-[\w-]+\.js$/;

/** The file of the code that keeps the bars from hiding the question. */
const BARS = /\/bundle\/assets\/bars-[\w-]+\.js$/;

/** player/rendering#Connection lost while a question's code loads */
test("a question whose code arrived in part is shown once it is asked for again", async ({
  page,
}) => {
  await page.route(IMPORTED, (route) => route.abort());
  await openHostPage(page, (await startEssay()).candidateSessionToken);
  const again = page.locator('[part="unloaded"] button');
  await expect(again).toBeVisible();
  await page.unroute(IMPORTED);
  await again.click();
  await expect(
    page.locator("provatia-extended-text-interaction textarea"),
  ).toBeVisible();
  await expect(again).toHaveCount(0);
});

test("the page before the end comes though the code that keeps the bars from hiding the question does not", async ({
  page,
}) => {
  let isRefused = false;
  await page.route(BARS, (route) => {
    isRefused = true;
    return route.abort();
  });
  await openHostPage(page, (await startEssay()).candidateSessionToken);
  await checkAnswers(page);
  await expect(
    page.locator('provatia-answer-check [part="end-test"]'),
  ).toBeVisible();
  expect(isRefused).toBe(true);
});
