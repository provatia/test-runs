/**
 * Each page of the candidate interface in each of its states, on a laptop and
 * on a phone, compared with its committed screenshot. The variants change
 * colours alone, which the gallery compares for each component.
 */
import { expect, test } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";

import { PAGES } from "../page.ts";
import { answerWith } from "./stand-in.ts";
import { show, statesIn, WORDS } from "./states.ts";

/**
 * The widths of a laptop and of the smallest screen the pages serve, that one
 * dark, where an image that only a light page shows is missed.
 */
const SCREENS = [
  { width: 1280, variant: "light" },
  { width: 320, variant: "dark" },
];

/** Where what a page says begins, below the choice of its language. */
const PAGE_TOP = 100;

/**
 * platform/candidate-interface#Phone too old for the page
 * platform/candidate-interface#Words that do not load
 */
test("a page whose words do not load, or whose script does not run, says after 5 seconds to load it again and which browsers it needs", async ({
  page,
}) => {
  await answerWith(page, {});
  const said = page.getByText("Safari 16.4");
  for (const [missing, ...pages] of [
    ["**/english-*.js", PAGES],
    ["**/*.js", `${PAGES}board.html`, "/reports/", PAGES],
  ] as const) {
    await page.route(missing, (route) => route.abort());
    for (const at of pages) {
      await page.goto(at);
      await expect(said).toHaveCount(2);
      for (const [seconds, isShown] of [
        [4.9, false],
        [5, true],
      ] as const) {
        await page.evaluate((passed) => {
          for (const animation of document.getAnimations()) {
            animation.pause();
            animation.currentTime = passed * 1000;
          }
        }, seconds);
        await expect(said.first()).toBeVisible({ visible: isShown });
        await expect(said.last()).toBeVisible({ visible: isShown });
      }
    }
  }
  for (const { width } of SCREENS) {
    await page.setViewportSize({ width, height: 720 });
    expect(await layoutFailures(page)).toEqual([]);
    await expect(page).toHaveScreenshot(`unopened--${String(width)}.png`);
  }
});

for (const name of Object.keys(statesIn(WORDS.en))) {
  test(name, async ({ page }) => {
    await show(page, name);
    for (const { width, variant } of SCREENS) {
      await page.setViewportSize({ width, height: 720 });
      // platform/candidate-interface#One beginning
      if (name !== "review") {
        const [first] = await page.locator("main > :first-child").all();
        expect((await first?.boundingBox())?.y).toBe(PAGE_TOP);
      }
      await page.evaluate((shown) => {
        document.documentElement.dataset["provatiaVariant"] = shown;
      }, variant);
      await expect(page).toHaveScreenshot(
        `${name.replace(/\W+/g, "-")}--${String(width)}.png`,
        { fullPage: true },
      );
    }
  });
}
