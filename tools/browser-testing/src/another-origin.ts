/**
 * What a page may do with another origin: be shown in its frame, load its
 * script, and send a portable custom interaction's frame there.
 */
import { expect, type Page } from "@playwright/test";

/** A page of another origin, which the tests answer for. */
const ELSEWHERE = "https://elsewhere.example/";

/** Expects a frame of `page` to show the error page Chromium gives for what it refuses. */
async function expectRefusedFrame(page: Page): Promise<void> {
  await expect
    .poll(() => page.frames().map((frame) => frame.url()))
    .toContain("chrome-error://chromewebdata/");
}

/**
 * Expects a page of another origin to show nothing in a frame of `address`,
 * whose own page would hold an element of `selector`.
 */
export async function expectNoFrameOf(
  page: Page,
  address: string,
  selector: string,
): Promise<void> {
  await page.route(ELSEWHERE, (route) =>
    route.fulfill({
      contentType: "text/html",
      body: `<!doctype html><title>Elsewhere</title><iframe src="${address}"></iframe>`,
    }),
  );
  await page.goto(ELSEWHERE);
  await expectRefusedFrame(page);
  await expect(page.frameLocator("iframe").locator(selector)).toHaveCount(0);
}

/** Expects a script of another origin that `page` is made to load to be blocked. */
export async function expectScriptBlocked(page: Page): Promise<void> {
  const blocked = await page.evaluate(
    (source) =>
      new Promise<string>((resolve) => {
        document.addEventListener(
          "securitypolicyviolation",
          (event) => {
            resolve(event.blockedURI);
          },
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
  const frame = page
    .frames()
    .find((candidate) => candidate.url() === "about:srcdoc");
  await frame?.evaluate((url) => {
    location.assign(url);
  }, `${ELSEWHERE}?answer=2`);
  await expectRefusedFrame(page);
  expect(requests).toEqual([]);
}
