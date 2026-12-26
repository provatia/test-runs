// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

test("a support's parameters apply only while the support is on", async () => {
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  const pnp =
    '<magnification><all-content zoom-amount="2"/></magnification><text-appearance><letter-spacing>2</letter-spacing></text-appearance>';
  item.supports = turnedOn([], pnp);
  await item.updateComplete;
  expect(getComputedStyle(item).zoom).toBe("1");
  expect(getComputedStyle(item).letterSpacing).toBe("normal");
  item.supports = turnedOn(["magnification", "text-appearance"], pnp);
  await item.updateComplete;
  expect(getComputedStyle(item).zoom).toBe("2");
  expect(getComputedStyle(item).letterSpacing).toMatch(/^2\.6+7px$/);
});

/** player/accessibility#Support turned off again */
test("a support turned off again leaves the item as it was", async () => {
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  await item.updateComplete;
  const pnp = '<magnification><all-content zoom-amount="2"/></magnification>';
  item.supports = turnedOn(["magnification"], pnp);
  await item.updateComplete;
  expect(getComputedStyle(item).zoom).toBe("2");
  item.supports = turnedOn([], pnp);
  await item.updateComplete;
  expect(getComputedStyle(item).zoom).toBe("1");
});

/**
 * The height the item renderer `item` shows its paragraph at, and the
 * width it shows its image at, in CSS pixels.
 */
function shownSizes(item: HTMLElement): readonly [number, number] {
  const paragraph = bodyRoot(item).querySelector("p");
  const image = bodyRoot(item).querySelector("img");
  if (!paragraph || !image) {
    throw new Error("the item renderer shows no paragraph or no image");
  }
  return [
    paragraph.getBoundingClientRect().height,
    image.getBoundingClientRect().width,
  ];
}

/** player/accessibility#Magnification */
test("magnification of all content stands in place of the zooms of text and of non-text content", async () => {
  const item = placeItem(
    itemMarkup(
      `<p>Mars</p><img src="${location.origin}/test/images/canvas.png" alt="Mars" width="40" height="20"/>`,
    ),
  );
  item.base = location.origin;
  await item.updateComplete;
  // An image that does not show is as wide as its alternative text.
  await bodyRoot(item).querySelector("img")?.decode();
  const [text, width] = shownSizes(item);
  expect(width).toBe(40);
  item.supports = turnedOn(
    ["magnification"],
    '<magnification><all-content zoom-amount="2"/><text zoom-amount="1.5"/><non-text zoom-amount="3"/></magnification>',
  );
  await item.updateComplete;
  const [magnifiedText, magnifiedWidth] = shownSizes(item);
  expect(magnifiedText).toBeCloseTo(2 * text, 0);
  expect(magnifiedWidth).toBeCloseTo(2 * width, 0);
});

test("a zoom that is not above 0 counts as not given", async () => {
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  const textSize = async (zooms: string) => {
    item.supports = turnedOn(
      ["magnification"],
      `<magnification>${zooms}</magnification>`,
    );
    await item.updateComplete;
    const paragraph = bodyRoot(item).querySelector("p");
    return paragraph && getComputedStyle(paragraph).fontSize;
  };
  expect(await textSize('<text zoom-amount="0"/>')).toBe("16px");
  // A zoom of all content would stand in place of that of text.
  expect(
    await textSize('<all-content zoom-amount="0"/><text zoom-amount="1.5"/>'),
  ).toBe("24px");
});

test("magnification of non-text content magnifies the canvas a drawing interaction draws in its own shadow root", async () => {
  const item = placeItem(
    itemMarkup(
      '<qti-drawing-interaction response-identifier="RESPONSE"><object type="image/png" data="canvas.png" width="200" height="100"/></qti-drawing-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
    ),
  );
  item.supports = turnedOn(
    ["magnification"],
    '<magnification><non-text zoom-amount="2"/></magnification>',
  );
  await item.updateComplete;
  const canvas = bodyRoot(item)
    .querySelector("provatia-drawing-interaction")
    ?.shadowRoot?.querySelector("canvas");
  if (!canvas) {
    throw new Error("the drawing interaction shows no canvas");
  }
  expect(getComputedStyle(canvas).zoom).toBe("2");
});

/** A choice interaction of the one choice "Mars". */
const CHOICE = [
  '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="A">Mars</qti-simple-choice></qti-choice-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>',
] as const;

/**
 * The computed style of the first choice the choice interaction of `item`
 * shows, its transitions finished.
 */
function choiceStyle(item: HTMLElement): CSSStyleDeclaration {
  const choice = bodyRoot(item)
    .querySelector("provatia-choice-interaction")
    ?.shadowRoot?.querySelector(".choice");
  if (!choice) {
    throw new Error("the choice interaction shows no choice");
  }
  for (const transition of choice.getAnimations()) {
    transition.finish();
  }
  return getComputedStyle(choice);
}

/** player/accessibility#Text appearance of components and modal feedback */
test("the colours of text appearance reach the components inside the item renderer", async () => {
  const item = placeItem(itemMarkup(...CHOICE));
  item.supports = turnedOn(
    ["text-appearance"],
    "<text-appearance><font-color>#FFFF00</font-color><background-color>#000000</background-color></text-appearance>",
  );
  await item.updateComplete;
  expect(choiceStyle(item).color).toBe("rgb(255, 255, 0)");
  expect(choiceStyle(item).backgroundColor).toBe("rgb(0, 0, 0)");
});

/** player/accessibility#Uniform font sizing */
test("uniform font sizing shows the prompt of an interaction at the size of the running text", async () => {
  const [interaction, declaration] = CHOICE;
  const item = placeItem(
    itemMarkup(
      `<p>Planets</p>${interaction.replace("<qti-simple", "<qti-prompt>Which is red?</qti-prompt><qti-simple")}`,
      declaration,
    ),
  );
  const sizes = () =>
    [
      bodyRoot(item).querySelector("p"),
      bodyRoot(item)
        .querySelector("provatia-choice-interaction")
        ?.shadowRoot?.querySelector('[part="prompt"]'),
    ].map((shown) => shown && getComputedStyle(shown).fontSize);
  await item.updateComplete;
  expect(sizes()).toEqual(["16px", "24px"]);
  item.supports = turnedOn(
    ["text-appearance"],
    "<text-appearance><font-size>18</font-size><uniform-font-sizing/></text-appearance>",
  );
  await item.updateComplete;
  expect(sizes()).toEqual(["24px", "24px"]);
});

/** player/accessibility#Letter and line spacing */
test("a line height multiplies that of a prompt, and of Arabic, beside that of the running text", async () => {
  const [interaction, declaration] = CHOICE;
  const item = placeItem(
    itemMarkup(
      `<p>Planets</p><p xml:lang="ar">كواكب</p>${interaction.replace("<qti-simple", "<qti-prompt>Which is red?</qti-prompt><qti-simple")}`,
      declaration,
    ),
  );
  const lineHeights = () =>
    [
      ...bodyRoot(item).querySelectorAll("p"),
      bodyRoot(item)
        .querySelector("provatia-choice-interaction")
        ?.shadowRoot?.querySelector('[part="prompt"]'),
    ].map((shown) => {
      const style = shown && getComputedStyle(shown);
      return parseFloat(style?.lineHeight ?? "");
    });
  await item.updateComplete;
  const byDefault = lineHeights();
  item.supports = turnedOn(
    ["text-appearance"],
    "<text-appearance><line-height>1.5</line-height></text-appearance>",
  );
  await item.updateComplete;
  expect(
    lineHeights().map((height, index) =>
      (height / (byDefault[index] ?? NaN)).toFixed(2),
    ),
  ).toEqual(["1.50", "1.50", "1.50"]);
});

/** player/accessibility#Inverted polarity with colours */
test("the colours of inverted polarity reach the components inside the item renderer", async () => {
  const item = placeItem(itemMarkup(...CHOICE));
  item.supports = turnedOn(
    ["invert-display-polarity"],
    '<invert-display-polarity foreground="#FFFF00" background="#000080"/>',
  );
  await item.updateComplete;
  expect(choiceStyle(item).color).toBe("rgb(255, 255, 0)");
  expect(choiceStyle(item).backgroundColor).toBe("rgb(0, 0, 128)");
  // What is drawn in ink, as the dot of a chosen radio button is, would
  // vanish on the candidate's background.
  expect(
    getComputedStyle(item).getPropertyValue(
      "--provatia-semantic-color-action-default",
    ),
  ).toBe("#FFFF00");
});

test("a colour other than # and three or six hexadecimal digits is left out, and one of three taken", async () => {
  const item = placeItem(itemMarkup(...CHOICE));
  await item.updateComplete;
  const { color } = choiceStyle(item);
  const lineReader = () =>
    getComputedStyle(item).getPropertyValue(
      "--provatia-semantic-color-line-reader",
    );
  const themeLineReader = lineReader();
  item.supports = turnedOn(
    ["text-appearance", "line-reader"],
    '<text-appearance><font-color>red} * {display:none</font-color><background-color>#fff</background-color></text-appearance><line-reader highlight-color="yellow"/>',
  );
  await item.updateComplete;
  expect(choiceStyle(item).color).toBe(color);
  expect(choiceStyle(item).backgroundColor).toBe("rgb(255, 255, 255)");
  expect(lineReader()).toBe(themeLineReader);
  item.supports = turnedOn(
    ["invert-display-polarity"],
    '<invert-display-polarity foreground="#FFFF0" background="#CCCCFF"/>',
  );
  await item.updateComplete;
  expect(choiceStyle(item).color).toBe(color);
  expect(choiceStyle(item).backgroundColor).toBe("rgb(204, 204, 255)");
});

/** player/accessibility#Colours of the text appearance inverted */
test("inverted polarity without colours of its own exchanges those of the text appearance", async () => {
  const item = placeItem(itemMarkup(...CHOICE));
  item.supports = turnedOn(
    ["text-appearance", "invert-display-polarity"],
    "<text-appearance><font-color>#000080</font-color><background-color>#FFFFCC</background-color></text-appearance><invert-display-polarity/>",
  );
  await item.updateComplete;
  expect(choiceStyle(item).color).toBe("rgb(255, 255, 204)");
  expect(choiceStyle(item).backgroundColor).toBe("rgb(0, 0, 128)");
});

test("a single column takes the offset from a column of a layout row too", async () => {
  // Where the screen is wide enough for columns.
  await resizeViewport(1280, 900);
  const item = placeItem(
    itemMarkup(
      '<div class="qti-layout-row"><div class="qti-layout-col8 qti-layout-offset2">Mars</div></div>',
    ),
  );
  item.supports = turnedOn(["layout-single-column"]);
  await item.updateComplete;
  const column = bodyRoot(item).querySelector(".qti-layout-col8");
  const row = column?.parentElement?.getBoundingClientRect();
  const box = column?.getBoundingClientRect();
  expect(row?.width).toBeGreaterThan(1000);
  expect([box?.left, box?.width]).toEqual([row?.left, row?.width]);
});
