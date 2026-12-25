import { expect, test } from "@playwright/test";
import { CandidateClient } from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import { manage } from "@provatia/kernel-testing/management";
import { planetsItems } from "@provatia/kernel-testing/planets-package";

import { learningPlatformUrl, RESOURCE_LINK } from "./addresses.ts";

/** lti/launches#Answer after the session ended */
test("a learner who answers after the session ended reads to launch again, and the answer is sent then", async ({
  page,
}) => {
  const [first] = planetsItems();
  if (first === undefined) {
    throw new Error("the planets test has no item");
  }
  const launch = new URL("/launch", learningPlatformUrl());
  launch.search = new URLSearchParams([
    ["user", `learner-${crypto.randomUUID()}`],
    ["link", RESOURCE_LINK],
    ["role", "Learner"],
    ["locale", "id"],
  ]).toString();
  /** A client with the candidate session token of the page's player. */
  const client = async (): Promise<CandidateClient> =>
    CandidateClient.connect({
      baseUrl: kernelUrl(),
      candidateSessionToken:
        (await page.locator("provatia-player").getAttribute("token")) ?? "",
    });
  const answer = page.locator(`[data-choice-identifier="${first.correct}"]`);

  await page.goto(launch.href);
  await expect(answer).toBeVisible();
  const { attempt } = await client();
  await manage("POST", `/v1/attempts/${attempt}/candidate-session-tokens`, {
    revoke_earlier: true,
  });
  await answer.click();
  await expect(page.getByRole("alert")).toContainText(
    "Luncurkan lagi dari platform pembelajaran, di browser ini.",
  );
  await expect(page).toHaveTitle("Sesi ini sudah berakhir");
  await expect(page.locator("provatia-player")).toHaveCount(0);

  await page.goto(launch.href);
  await expect(answer).toBeVisible();
  const relaunched = await client();
  expect(relaunched.attempt).toBe(attempt);
  await expect
    .poll(async () => (await relaunched.item()).responses)
    .toEqual({ RESPONSE: { base: { identifier: first.correct } } });
});
