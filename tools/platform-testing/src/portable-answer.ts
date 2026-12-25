/** The answer to the portable custom interaction of `content/portable/`. */
import { expect, type Page } from "@playwright/test";

/**
 * Answers the interaction `page` shows with "Phobos", and expects the kernel
 * to record it and the page to say that it is saved.
 */
export async function answerPortable(page: Page): Promise<void> {
  const saved = page.waitForResponse(
    (response) =>
      /\/v1\/attempts\/att_\w+\/items\/[^/]+\/responses$/.test(
        response.url(),
      ) && (response.request().postData() ?? "").includes("Phobos"),
  );
  await page
    .frameLocator("provatia-portable-custom-interaction iframe")
    .getByLabel("Answer")
    .fill("Phobos");
  const answer = await saved;
  expect(answer.status()).toBe(200);
  expect(answer.request().postDataJSON()).toMatchObject({
    responses: { RESPONSE: { base: { string: "Phobos" } } },
  });
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
}
