/**
 * The host page of the tests that drive the built player from outside the
 * page, `host-page.html`, and opening it for an attempt.
 */
import { fileURLToPath } from "node:url";
import type { Page } from "@playwright/test";
import { kernelUrl } from "@provatia/kernel-testing/environment";

/**
 * The path of the host page, which shows the player of the bundle at
 * `/bundle/` for the attempt of the candidate session token in its query,
 * from the kernel at the base URL in it, in the language it names;
 * `scripts/serve-page.ts` of `@provatia/player` serves it at `/`.
 */
export const HOST_PAGE = fileURLToPath(
  new URL("host-page.html", import.meta.url),
);

/**
 * Opens the host page, served at the base URL of `page`, on `page` for the
 * attempt `candidateSessionToken` is for, from the kernel the environment
 * names, with the player's words in the host's `language` where one is
 * given.
 */
export async function openHostPage(
  page: Page,
  candidateSessionToken: string,
  language?: string,
): Promise<void> {
  const query = new URLSearchParams({
    base: kernelUrl(),
    token: candidateSessionToken,
    ...(language === undefined ? {} : { language }),
  });
  await page.goto(`/?${query.toString()}`);
}
