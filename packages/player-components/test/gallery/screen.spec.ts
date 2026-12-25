import { expect, test } from "@playwright/test";
import {
  layoutFailures,
  layoutFindings,
} from "@provatia/browser-testing/layout";

import { MIN_SIZES, screenFindings } from "./screen-findings.ts";
import { showStory, STORIES, storiesOf } from "./stories.ts";

/** A viewport of the least width, tall enough for any story. */
const PHONE = { width: MIN_SIZES.width, height: 800 };

/**
 * A viewport of the least height that WCAG 2.2 success criterion 1.4.10 gives
 * content which scrolls sideways, as an interaction in vertical lines does, and
 * wide enough for its story.
 */
const LOW = { width: 1024, height: 256 };

test.use({ viewport: PHONE });

/**
 * The stories of the shared CSS classes, by which the author of the content
 * gives a width and a height in the size of its text.
 */
const SIZED_BY_AUTHOR = "content-item--shared-";

/**
 * player/design-system#Choice on a touch screen
 * player/design-system#English on a right-to-left page
 * player/design-system#Arabic name on a right-to-left page
 * player/design-system#End of the attempt on a right-to-left page
 * player/design-system#Moves with large text
 * player/design-system#Early end with large text
 *
 * Every story, in a viewport 320 CSS pixels wide, scrolls only vertically,
 * cuts no text short, and lays nothing over a text or a control, also with
 * its text at 200%; each of its controls has a target of at least 44 by 44 CSS
 * pixels, and each text of the interface stands in its order. The story of an
 * interaction in vertical lines may be wider, and is asked the rest `LOW`.
 */
for (const { id } of STORIES) {
  test(`${id} fits the least width, also with text at 200%, with targets of the least size and its text in order`, async ({
    page,
  }) => {
    if (id.endsWith("--vertical-writing")) {
      await page.setViewportSize(LOW);
    }
    await showStory(page, id, "light");
    expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([]);
    expect(
      id.startsWith(SIZED_BY_AUTHOR)
        ? await page.evaluate(layoutFindings)
        : await layoutFailures(page),
    ).toEqual([]);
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

test("a page wider than its window, a text cut short, and what lies over a control or a text are reported, at each size of the text", async ({
  page,
}) => {
  await page.setContent(
    `<div style="width: 400px">A row of tiles</div>
    <p style="width: 70px; overflow: hidden; white-space: nowrap">19 of 40</p>
    <div style="height: 40px"><button>Back</button></div>
    <p style="margin: -1rem 0 0">8 answered</p>
    <p style="margin: -10px 0 0">12 not</p>`,
  );
  expect(await layoutFailures(page)).toEqual([
    "the page is 408 pixels wide in 320",
    '"8 answered" and "12 not" lie over one another',
    "with text at 200%, the page is 408 pixels wide in 320",
    'with text at 200%, "19 of 40" is cut short',
    'with text at 200%, "Back" and "8 answered" lie over one another',
  ]);
});

test("what is there for a screen reader alone, raised over the page, in a control, of one label with it, or beside it with letters that do not touch it is no finding", async ({
  page,
}) => {
  await page.setContent(
    `<button>Next</button>
    <p style="position: absolute; margin-top: -20px; clip-path: inset(50%)">Not seen</p>
    <p style="margin-top: -20px; opacity: 0">Not seen either</p>
    <div style="position: sticky; top: 0; margin-top: -20px">A bar</div>
    <button><span>Next</span></button>
    <label style="position: relative; display: block">
      <input type="checkbox" style="position: absolute; inset: 0; width: 100px"> Mars
    </label>
    <a href="#" style="display: block; line-height: 1">Back</a>
    <h1 style="margin: 0; line-height: 1">Results</h1>
    <div style="height: 20px; overflow: auto">Mercury<br>Venus<br>Earth</div>
    <button>Review</button>`,
  );
  expect(await page.evaluate(layoutFindings)).toEqual([]);
});

test("what is empty in a control without an edge lies over another control, and hides no text, and a summary holds the whole of what it cuts", async ({
  page,
}) => {
  const plain =
    "margin: 0 -12px; padding: 0 20px; border: 1px solid transparent; background: transparent";
  await page.setContent(
    `<p>Type the mark. <button style="${plain}">Turn the keys off</button></p>
    <p><button style="${plain}">Take away</button><button style="${plain}">Move</button></p>
    <details>
      <summary style="width: 60px; overflow: hidden; white-space: nowrap">2 chosen, last Why the sky is blue</summary>
    </details>`,
  );
  expect(await page.evaluate(layoutFindings)).toEqual([
    '"Take away" and "Move" lie over one another',
  ]);
});

test("a control with a target below the least size is reported", async ({
  page,
}) => {
  await page.setContent(`<button style="width: 30px; height: 30px">+</button>`);
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([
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

test("an English text in the direction of a right-to-left page, or of an Arabic name it begins with, is reported, and one in its own, or an Arabic name alone, is not", async ({
  page,
}) => {
  await page.setContent(
    `<div dir="rtl">
      <p>You are offline.</p>
      <p>15:00 until it opens</p>
      <p><bdi>15:00 until it opens. Leave this page open, on a line of its own or on several.</bdi></p>
      <p>استمع.</p>
      <p><bdi>القراءة-٢.pdf</bdi></p>
      <p><bdi>القراءة is open.</bdi></p>
      <p><bdi>The part “القراءة” is open.</bdi></p>
      <p data-download></p>
    </div>`,
  );
  await page.locator("[data-download]").evaluate((control) => {
    control.attachShadow({ mode: "open" }).innerHTML = "<p>Try again.</p>";
  });
  expect(await page.evaluate(screenFindings, MIN_SIZES)).toEqual([
    '"You are offline." stands out of its order',
    '"15:00 until it opens" stands out of its order',
    '"القراءة is open." stands out of its order',
    '"Try again." stands out of its order',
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
