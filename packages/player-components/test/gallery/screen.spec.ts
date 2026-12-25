import { expect, test } from "@playwright/test";

import { MIN_SIZES, screenFindings } from "./screen-findings.ts";
import { showStory, STORIES, storiesOf } from "./stories.ts";

/** A viewport of the least width, tall enough for any story. */
const PHONE = { width: MIN_SIZES.width, height: 800 };

test.use({ viewport: PHONE });

/**
 * player/design-system#Choice on a touch screen
 *
 * Every story, in a viewport 320 CSS pixels wide, scrolls only vertically,
 * and each of its controls has a target of at least 44 by 44 CSS pixels.
 */
for (const { id } of STORIES) {
  test(`${id} fits the least width, with targets of the least size`, async ({
    page,
  }) => {
    await showStory(page, id, "light");
    expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([]);
  });
}

/**
 * player/design-system#Hottext in a sentence
 *
 * In every story of the hottext interaction, the hottext W2, the word
 * "orbit" in a sentence, is smaller than a target of the least size, and
 * the check accepts it.
 */
for (const { id } of storiesOf("hottext-interaction")) {
  test(`${id} has its hottexts accepted at the size of their words`, async ({
    page,
  }) => {
    await showStory(page, id, "light");
    const box = await page
      .locator('[data-choice-identifier="W2"]')
      .boundingBox();
    expect(box?.height).toBeLessThan(MIN_SIZES.target);
    expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([]);
  });
}

/**
 * player/design-system#Gap match on a phone
 *
 * In every story of the gap match interaction, in a viewport 320 CSS
 * pixels wide, each choice and each gap lies within the viewport's width,
 * so the candidate reaches it without scrolling the page horizontally.
 */
for (const { id } of storiesOf("gap-match-interaction")) {
  test(`${id} has every choice and gap within the least width`, async ({
    page,
  }) => {
    await showStory(page, id, "light");
    const parts = page.locator("[data-choice-identifier]");
    expect(await parts.count()).toBeGreaterThan(0);
    for (const box of await parts.evaluateAll((elements) =>
      elements.map(
        (element) => element.getBoundingClientRect().toJSON() as DOMRect,
      ),
    )) {
      expect(box.left).toBeGreaterThanOrEqual(0);
      expect(box.right).toBeLessThanOrEqual(MIN_SIZES.width);
    }
    expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([]);
  });
}

test("a component wider than the least width, or with a smaller target, is reported", async ({
  page,
}) => {
  await page.setContent(
    `<div style="width: 400px">A row of tiles</div>
    <button style="width: 30px; height: 30px">+</button>`,
  );
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([
    "the page is 408 CSS pixels wide",
    "the target of button measures 30 by 30 CSS pixels",
  ]);
});

test("a component that scrolls its own content horizontally is reported", async ({
  page,
}) => {
  await page.setContent(
    `<div style="overflow-x: auto; width: 200px">
      <div style="width: 600px">A row of tiles</div>
    </div>`,
  );
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([
    "div scrolls 600 CSS pixels of content in 200",
  ]);
});

test("an inactive option of a roving tab index, and a control with only a role, are measured", async ({
  page,
}) => {
  await page.setContent(
    `<div role="radiogroup">
      <span role="radio" tabindex="0" style="display: inline-block; width: 44px; height: 44px"></span>
      <span role="radio" tabindex="-1" style="display: inline-block; width: 20px; height: 20px"></span>
    </div>
    <div role="switch" style="width: 30px; height: 30px"></div>`,
  );
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([
    "the target of span measures 20 by 20 CSS pixels",
    "the target of div measures 30 by 30 CSS pixels",
  ]);
});

test("a button laid out beside text is held to the size", async ({ page }) => {
  await page.setContent(
    `<p>Show the hint <button style="height: 20px">?</button> again.</p>`,
  );
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([
    expect.stringMatching(
      /^the target of button measures \d+ by 20 CSS pixels$/,
    ),
  ]);
});

test("a target in an inline element of a sentence is accepted at the size of its text", async ({
  page,
}) => {
  await page.setContent(
    `<p>Mars has <mark><span role="button" tabindex="0">two moons</span></mark>.</p>
    <div><span><span role="button" tabindex="0">Alone</span></span></div>`,
  );
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([
    expect.stringMatching(
      /^the target of span measures \d+ by \d+ CSS pixels$/,
    ),
  ]);
});

test("a target in a sentence is accepted at the size of its text, and a label is a control's target", async ({
  page,
}) => {
  await page.setContent(
    `<p>The planet's <a href="#orbit">orbit</a> takes 88 days.</p>
    <label style="display: block; min-height: 44px">
      <input type="checkbox" style="width: 20px; height: 20px"> Mercury
    </label>`,
  );
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([]);
});

/**
 * player/design-system#Scripts in the gallery
 *
 * The choice interaction has a story in Japanese, one in Korean, and one in
 * Arabic laid out right to left, each prompt in the font family the tokens
 * name for its language.
 */
for (const [story, language, direction] of [
  ["japanese", "japanese", "ltr"],
  ["korean", "korean", "ltr"],
  ["right-to-left", "arabic", "rtl"],
] as const) {
  test(`the choice interaction's story ${story} shows its prompt in the ${language} family, ${direction}`, async ({
    page,
  }) => {
    await showStory(page, `interactions-choice-interaction--${story}`, "light");
    const prompt = page.locator(".qti-prompt");
    expect(
      await prompt.evaluate((element, family) => {
        const probe = document.createElement("div");
        probe.style.fontFamily = `var(--provatia-semantic-font-family-${family})`;
        document.body.append(probe);
        const expected = getComputedStyle(probe).fontFamily;
        probe.remove();
        const style = getComputedStyle(element);
        return [style.fontFamily === expected, style.direction];
      }, language),
    ).toEqual([true, direction]);
  });
}
