import { expect, test } from "@playwright/test";
import { planetsItems } from "@provatia/kernel-testing/planets-package";
import { endTest } from "@provatia/player-testing/end-test";

import { learningPlatformUrl, RESOURCE_LINK } from "./addresses.ts";

/** Timeout of one request for the recorded scores. */
const REQUEST_TIMEOUT_MILLISECONDS = 5000;

/**
 * lti/launches#First launch
 * lti/score-publication#Machine-scored attempt completes
 * lti/launches#Launch by a learner
 */
test("a learner launched from the learning platform answers in the player, and the learning platform records the score", async ({
  page,
}) => {
  // A learner of the test's own: the framed launch, which runs alongside,
  // launches the same resource link without a line item, and a launch of
  // the same learner there resumes the attempt and records it without one.
  const user = `learner-${crypto.randomUUID()}`;
  const learningPlatform = learningPlatformUrl();
  const launch = new URL("/launch", learningPlatform);
  launch.search = new URLSearchParams([
    ["user", user],
    ["link", RESOURCE_LINK],
    ["role", "Learner"],
    ["line_item", "true"],
  ]).toString();
  await page.goto(launch.href);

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
  await expect(page.locator('provatia-item [part="body"]')).toBeEmpty();

  await expect
    .poll(
      async () => {
        const recorded = (await (
          await fetch(
            new URL(`/recorded-scores/${RESOURCE_LINK}`, learningPlatform),
            { signal: AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS) },
          )
        ).json()) as Record<string, unknown>[];
        return recorded.find((score) => score["userId"] === user);
      },
      { timeout: 30_000 },
    )
    .toMatchObject({
      scoreGiven: 3,
      scoreMaximum: 3,
      activityProgress: "Completed",
      gradingProgress: "FullyGraded",
    });
});
