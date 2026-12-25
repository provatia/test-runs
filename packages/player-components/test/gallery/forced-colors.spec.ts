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
    selected: '.provatia-pick[aria-checked="true"]',
    unselected: '.provatia-pick[aria-checked="false"]',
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

/** player/design-system#Picture in forced colours */
test("a picture of the content stands on white in the system's forced colours, and a line drawn on one is dark", async ({
  page,
}) => {
  await page.emulateMedia({
    colorScheme: "dark",
    forcedColors: "active",
    reducedMotion: "reduce",
  });
  await showStory(
    page,
    "interactions-position-object-interaction--default",
    "dark",
  );
  const pictures = page.locator("provatia-item img");
  await expect(pictures).toHaveCount(2);
  for (const picture of await pictures.all()) {
    await expect(picture).toHaveCSS("background-color", "rgb(255, 255, 255)");
  }

  await showStory(page, "interactions-drawing-interaction--default", "dark");
  const canvas = page.locator("provatia-drawing-interaction canvas");
  await expect(canvas).not.toHaveAttribute("aria-disabled");
  await canvas.press("Space");
  await expect(canvas).toHaveCSS("background-color", "rgb(255, 255, 255)");
  const middle = await canvas.evaluate((element: HTMLCanvasElement) => [
    ...(element
      .getContext("2d")
      ?.getImageData(element.width / 2, element.height / 2, 1, 1).data ?? []),
  ]);
  // Dark, and as opaque as a line is.
  expect(Math.max(...middle.slice(0, 3))).toBeLessThan(90);
  expect(middle[3]).toBe(255);
});

/** player/accessibility#Display in forced colours */
test('"Display" shows the size chosen apart in the system\'s forced colours, and says who sets the colours', async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: "active", reducedMotion: "reduce" });
  await showStory(page, "shell-display--selected", "light");
  const border = (selector: string) =>
    page
      .locator(selector)
      .first()
      .evaluate((element) => getComputedStyle(element).borderTopColor);
  expect(await border(".sizes .option:has(:checked)")).not.toBe(
    await border(".sizes .option:not(:has(:checked))"),
  );
  await expect(page.getByText("Your device sets the colours.")).toBeVisible();
  await expect(page.getByText("Yellow on blue")).toBeHidden();
});
