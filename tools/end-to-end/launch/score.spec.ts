import { expect, test } from "@playwright/test";

import {
  begin,
  learningPlatformUrl,
  newLearner,
  RESOURCE_LINK,
} from "./learning-platform.ts";
import { completePlanets } from "./player-page.ts";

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
  const user = newLearner();
  await begin(page, "/launch", {
    user,
    link: RESOURCE_LINK,
    role: "Learner",
    line_item: "true",
  });

  await expect(page.locator("provatia-item").first()).toBeVisible();
  await expect(page.locator("provatia-break-control")).toHaveCount(0);
  await completePlanets(page);

  await expect
    .poll(async () => {
      const recorded = (await (
        await fetch(
          new URL(`/recorded-scores/${RESOURCE_LINK}`, learningPlatformUrl()),
          { signal: AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS) },
        )
      ).json()) as Record<string, unknown>[];
      return recorded.find((score) => score["userId"] === user);
    })
    .toMatchObject({
      scoreGiven: 3,
      scoreMaximum: 3,
      activityProgress: "Completed",
      gradingProgress: "FullyGraded",
    });
});
