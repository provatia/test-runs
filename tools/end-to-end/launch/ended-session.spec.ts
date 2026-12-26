import { expect, test } from "@playwright/test";
import { manage } from "@provatia/kernel-testing/management";
import { planetsItems } from "@provatia/kernel-testing/planets-package";

import { begin, newLearner, RESOURCE_LINK } from "./learning-platform.ts";
import { playerClient } from "./player-page.ts";

/** lti/launches#Answer after the session ended */
test("a learner who answers after the session ended reads to launch again, and the answer is sent then", async ({
  page,
}) => {
  const [first] = planetsItems();
  if (first === undefined) {
    throw new Error("the planets test has no item");
  }
  const launch = {
    user: newLearner(),
    link: RESOURCE_LINK,
    role: "Learner",
    locale: "id",
  };
  const answer = page.locator(`[data-choice-identifier="${first.correct}"]`);

  await begin(page, "/launch", launch);
  await expect(answer).toBeVisible();
  const { attempt } = await playerClient(page);
  await manage("POST", `/v1/attempts/${attempt}/candidate-session-tokens`, {
    revoke_earlier: true,
  });
  await answer.click();
  await expect(page.getByRole("alert")).toContainText(
    "Luncurkan lagi dari platform pembelajaran, di browser ini.",
  );
  await expect(page).toHaveTitle("Sesi ini sudah berakhir");
  await expect(page.locator("provatia-player")).toHaveCount(0);

  await begin(page, "/launch", launch);
  await expect(answer).toBeVisible();
  const relaunched = await playerClient(page);
  expect(relaunched.attempt).toBe(attempt);
  await expect
    .poll(async () => (await relaunched.item()).responses)
    .toEqual({ RESPONSE: { base: { identifier: first.correct } } });
});
