import { expect, type Locator, type Page, test } from "@playwright/test";
import { contrastOf } from "@provatia/browser-testing/contrast";

import { showStory } from "./stories.ts";

/** The choices of a choice interaction that are selected, and the others. */
const CHOICES = {
  selected: ".choice:has(input:checked)",
  unselected: ".choice:not(:has(input:checked))",
};

/** The choices that wait for the other of a pair, or a gap, and the others. */
const PICKED = {
  selected: '.provatia-pick[aria-pressed="true"]',
  unselected: '.provatia-pick[aria-pressed="false"]',
};

/**
 * A story for each interaction that marks the text of what is selected, and
 * the elements of it that are and that are not. Where the story shows none
 * selected, the first is pressed.
 */
const SELECTIONS = [
  { id: "interactions-choice-interaction--selected", ...CHOICES },
  { id: "interactions-choice-interaction--without-controls", ...CHOICES },
  {
    id: "interactions-match-interaction--selected",
    selected: '.provatia-pick[aria-checked="true"]',
    unselected: '.provatia-pick[aria-checked="false"]',
  },
  { id: "interactions-associate-interaction--default", ...PICKED },
  { id: "interactions-gap-match-interaction--default", ...PICKED },
  {
    id: "interactions-hottext-interaction--selected",
    selected: '.qti-hottext[aria-checked="true"]',
    unselected: '.qti-hottext[aria-checked="false"]',
  },
] as const;

/** The lines around and in `control`, and its background. */
function markOf(control: Locator): Promise<string> {
  return control.evaluate((element) =>
    [undefined, "::after"]
      .map((part) => getComputedStyle(element, part))
      .flatMap(({ backgroundColor, borderBlockEnd, content }) => [
        content,
        borderBlockEnd,
        backgroundColor,
      ])
      .join(", "),
  );
}

/**
 * The contrast of the first text that `control` shows, in the `color` that the
 * content gives it, if any, with what the browser paints behind it, as the
 * pixels of a picture of the text have it.
 */
async function textContrastOf(
  page: Page,
  control: Locator,
  color: string,
): Promise<number> {
  const { x, y, width, height } = await control.evaluate((element, color) => {
    const textIn = (node: Node): Text | undefined => {
      if (node instanceof Text) {
        return node.data.trim() === "" ? undefined : node;
      }
      const shown =
        node instanceof HTMLSlotElement
          ? node.assignedNodes({ flatten: true })
          : [...node.childNodes];
      return shown.map(textIn).find((text) => text !== undefined);
    };
    const text = textIn(element);
    if (!text?.parentElement) {
      throw new Error("the control shows no text");
    }
    text.parentElement.style.color = color;
    const range = document.createRange();
    range.selectNodeContents(text);
    return range.getBoundingClientRect();
  }, color);
  // Within the background of the text, which may end where its box does.
  const picture = await page.screenshot({
    clip: { x: x + 1, y: y + 1, width: width - 2, height: height - 2 },
  });
  // The colours of its pixels, the most frequent, the background's, first.
  const [background = "", ...others] = await page.evaluate(
    async (source) => {
      const image = new Image();
      image.src = source;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = image.width;
      canvas.height = image.height;
      const context = canvas.getContext("2d");
      if (context === null) {
        throw new Error("the browser draws on no canvas");
      }
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, image.width, image.height);
      const counts = new Map<string, number>();
      for (let at = 0; at < data.length; at += 4) {
        const color = `rgb(${data.slice(at, at + 3).join(", ")})`;
        counts.set(color, (counts.get(color) ?? 0) + 1);
      }
      return [...counts]
        .sort(([, one], [, other]) => other - one)
        .map(([color]) => color);
    },
    `data:image/png;base64,${picture.toString("base64")}`,
  );
  return Math.max(1, ...others.map((color) => contrastOf(background, color)));
}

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
  for (const colorScheme of ["light", "dark"] as const) {
    test(`${id} shows what is selected, and its text, in the forced colours of a ${colorScheme} system`, async ({
      page,
    }) => {
      await page.emulateMedia({
        colorScheme,
        forcedColors: "active",
        reducedMotion: "reduce",
      });
      await showStory(page, id, "light");
      const control = page.locator(selected).first();
      const other = page.locator(unselected).first();
      if ((await control.count()) === 0) {
        await other.click();
        await page.mouse.move(0, 0);
      }
      await expect(control).toBeVisible();
      expect(await markOf(control)).not.toBe(await markOf(other));
      for (const color of ["", "rgb(255, 220, 120)"]) {
        expect(
          await textContrastOf(page, control, color),
        ).toBeGreaterThanOrEqual(4.5);
      }
    });
  }
}

/** player/accessibility#Selection in forced colours */
for (const id of ["table", "table-of-several"]) {
  test(`the ${id} of a match interaction shows in forced colours which marks are chosen`, async ({
    page,
  }) => {
    await page.emulateMedia({
      forcedColors: "active",
      reducedMotion: "reduce",
    });
    await showStory(page, `interactions-match-interaction--${id}`, "light");
    const markOfFirst = (isChosen: boolean) =>
      markOf(
        page
          .locator(`[aria-checked="${String(isChosen)}"] > .provatia-mark`)
          .first(),
      );
    expect(await markOfFirst(true)).not.toBe(await markOfFirst(false));
  });
}

/** player/accessibility#Chosen cell in forced colours */
test("a press at the corner of a cell undoes the match that it holds in forced colours too", async ({
  page,
}) => {
  await page.emulateMedia({ forcedColors: "active", reducedMotion: "reduce" });
  await showStory(
    page,
    "interactions-match-interaction--table-of-several",
    "light",
  );
  const control = page.locator('[data-pair="M R1"]');
  await expect(control).toHaveAttribute("aria-checked", "true");
  await page
    .locator(".cell", { has: control })
    .click({ position: { x: 2, y: 2 } });
  await expect(control).toHaveAttribute("aria-checked", "false");
});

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
