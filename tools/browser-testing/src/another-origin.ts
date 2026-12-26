/**
 * What a page may do with another origin: be shown in its frame, load its
 * script, and send a portable custom interaction's frame there.
 */
import { expect, type Page } from "@playwright/test";

/** A page of another origin, which the tests answer for. */
const ELSEWHERE = "https://elsewhere.example/";

/** Expects a page of another origin to be refused a frame of `address`. */
export async function expectNoFrameOf(
  page: Page,
  address: string,
): Promise<void> {
  const refused = page.waitForEvent("requestfailed", {
    predicate: (request) => request.url() === address,
  });
  // A page without an address has an origin of its own. From one at a site,
  // Chromium lets no frame reach an address of this computer, whatever that
  // answers (Local Network Access).
  await page.setContent(`<!doctype html><iframe src="${address}"></iframe>`);
  await refused;
}

/** Expects a script of another origin that `page` is made to load to be blocked. */
export async function expectScriptBlocked(page: Page): Promise<void> {
  const blocked = await page.evaluate(
    (source) =>
      new Promise<string>((resolve) => {
        document.addEventListener(
          "securitypolicyviolation",
          (event) => resolve(event.blockedURI),
          { once: true },
        );
        const script = document.createElement("script");
        script.src = source;
        document.head.append(script);
      }),
    `${ELSEWHERE}script.js`,
  );
  expect(blocked).toBe(`${ELSEWHERE}script.js`);
}

/**
 * Expects the frame of the portable custom interaction that `start` shows in
 * `page`, once its field `label` is there, to reach nothing when it sends
 * itself to another site.
 */
export async function expectFrameKept(
  page: Page,
  start: () => Promise<void>,
  label: string,
): Promise<void> {
  const requests: string[] = [];
  await page.route(`${ELSEWHERE}**`, async (route) => {
    requests.push(route.request().url());
    await route.fulfill({ contentType: "text/html", body: "Elsewhere" });
  });
  await start();
  await expect(
    page
      .frameLocator("provatia-portable-custom-interaction iframe")
      .getByLabel(label),
  ).toBeVisible();
  await page.evaluate(() => {
    document.addEventListener("securitypolicyviolation", ({ blockedURI }) => {
      Object.assign(globalThis, { provatiaBlocked: blockedURI });
    });
  });
  const frame = page
    .frames()
    .find((candidate) => candidate.url() === "about:srcdoc");
  await frame?.evaluate((url) => location.assign(url), `${ELSEWHERE}?answer=2`);
  // The page's policy blocks it, and tells of no more than the site. Chromium
  // then shows an error in the frame, and the others what stood there.
  await expect
    .poll(() =>
      page.evaluate(
        () => (globalThis as { provatiaBlocked?: string }).provatiaBlocked,
      ),
    )
    .toBe(new URL(ELSEWHERE).origin);
  expect(requests).toEqual([]);
}
