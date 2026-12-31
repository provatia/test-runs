import { readFileSync } from "node:fs";

import { expect, type Page, test } from "@playwright/test";
import { requiredEnvironmentVariable } from "@provatia/kernel-testing/environment";
import { attemptResult } from "@provatia/kernel-testing/management";
import { withinWait } from "@provatia/kernel-testing/waits";
import { endTest } from "@provatia/player-testing/end-test";
import { sampleItemReferences } from "@provatia/player-testing/sample-test";

/** The text of the file `path` of the sample package. */
function sampleFile(path: string): string {
  return readFileSync(
    new URL(`../../../content/sample/${path}`, import.meta.url),
    "utf8",
  );
}

/** The sample test's items, each with the elements that show its interactions. */
const ITEMS = sampleItemReferences(sampleFile("test.xml")).map(
  ({ key, fixture }) => ({
    key,
    interactions: [
      ...sampleFile(`items/${fixture}/item.xml`).matchAll(
        /<qti-([a-z-]+-interaction)/g,
      ),
    ].map(([, name = ""]) => `provatia-${name}`),
  }),
);

/**
 * Listens on the document of `page` for the next event of type `type`, and
 * returns the wait for it, which resolves to the value of the event's
 * property `property`, and fails as `withinWait` does.
 */
async function nextEventOf(
  page: Page,
  type: string,
  property: string,
): Promise<() => Promise<string>> {
  const handle = await page.evaluateHandle(
    ([eventType, name]) => ({
      event: new Promise<string>((resolve) => {
        document.addEventListener(
          eventType,
          (event) => {
            resolve(
              String((event as unknown as Record<string, unknown>)[name]),
            );
          },
          { once: true },
        );
      }),
    }),
    [type, property] as const,
  );
  return () =>
    withinWait(
      `the event ${type}`,
      handle.evaluate(({ event }) => event),
    );
}

/** kernel/operations#Sample attempt in a browser */
test("each item of the sample test shows in the example host page, and the kernel holds the answer given there", async ({
  page,
}) => {
  await page.goto(
    requiredEnvironmentVariable(
      "PROVATIA_PAGE_URL",
      "the URL of the example host page the local start prints",
    ),
  );
  expect(ITEMS).toHaveLength(21);
  for (const [index, { key, interactions }] of ITEMS.entries()) {
    await test.step(key, async () => {
      if (index > 0) {
        const moved = await nextEventOf(
          page,
          "provatia-position-changed",
          "position",
        );
        await page.locator('[part="next"]').click();
        expect(await moved()).toBe(key);
      }
      for (const interaction of interactions) {
        await expect(
          page.locator(`provatia-item ${interaction}`),
        ).toBeVisible();
      }
      if (key === "CHOICE") {
        await page.getByRole("checkbox", { name: "Jupiter" }).check();
        await page.getByRole("checkbox", { name: "Saturn" }).check();
      }
    });
  }
  const completed = await nextEventOf(
    page,
    "provatia-attempt-completed",
    "attempt",
  );
  await endTest(page);
  expect(await attemptResult(await completed())).toMatchObject({
    status: "final",
    reason: "completion",
    test_outcomes: { SCORE: { base: { float: 1 } } },
    items: ITEMS.map(({ key }) =>
      key === "CHOICE"
        ? {
            key,
            responses: {
              RESPONSE: { list: { identifier: ["ChoiceA", "ChoiceC"] } },
            },
          }
        : { key },
    ),
  });
});
