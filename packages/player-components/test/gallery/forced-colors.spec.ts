import { expect, test } from "@playwright/test";

import { showStory } from "./stories.ts";

/**
 * A story for each way of showing that something is selected, and the
 * elements of it that are and that are not.
 */
const SELECTIONS = [
  {
    id: "interactions-choice-interaction--selected",
    selected: ".choice:has(input:checked)",
    unselected: ".choice:not(:has(input:checked))",
  },
  {
    id: "interactions-match-interaction--selected",
    selected: '.provatia-pick[aria-pressed="true"]',
    unselected: '.provatia-pick[aria-pressed="false"]',
  },
] as const;

/** player/accessibility#Unavailable hottext in forced colours */
test("a hottext that cannot be selected stands apart in the system's forced colours", async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: "active", reducedMotion: "reduce" });
  await showStory(page, "interactions-hottext-interaction--disabled", "light");
  const color = (selector: string) =>
    page
      .locator(selector)
      .first()
      .evaluate((element) => getComputedStyle(element).color);
  expect(await color('.qti-hottext[aria-disabled="true"]')).not.toBe(
    await color('.qti-hottext[aria-checked="true"]'),
  );
});

/** player/accessibility#Selection in forced colours */
for (const { id, selected, unselected } of SELECTIONS) {
  test(`${id} shows what is selected in the system's forced colours`, async ({
    page,
  }) => {
    await page.emulateMedia({
      forcedColors: "active",
      reducedMotion: "reduce",
    });
    await showStory(page, id, "light");
    const background = (selector: string) =>
      page
        .locator(selector)
        .first()
        .evaluate((element) => getComputedStyle(element).backgroundColor);
    expect(await background(selected)).not.toBe(await background(unselected));
  });
}
