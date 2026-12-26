/**
 * What MathML 3 has and MathML Core leaves out, as each engine draws it: by the
 * ink of its lines, and by where its parts stand.
 */
import { expect, test } from "vitest";

import { itemMarkup } from "../../samples/items.ts";
import { bodyRoot, placeItem } from "../placed-item.ts";
import { pictureOf } from "./picture.ts";

/** Shows `formulas` in one paragraph, black on white. */
async function shown(...formulas: readonly string[]) {
  const item = placeItem(
    itemMarkup(
      `<p>${formulas
        .map(
          (formula) =>
            `<math xmlns="http://www.w3.org/1998/Math/MathML">${formula}</math>`,
        )
        .join(" ")}</p>`,
    ),
  );
  item.style.cssText =
    "display: block; padding: 20px; background: white; color: black; font-size: 30px";
  await item.updateComplete;
  await document.fonts.ready;
  const drawn = [...bodyRoot(item).querySelectorAll("math")];
  expect(drawn).toHaveLength(formulas.length);
  return { item, drawn };
}

/** Something without ink, twice as wide and as high as a letter. */
const ROOM = '<mspace width="2em" height="1em" depth="1em"/>';

/** Where a side, the middle, and the other side of a formula are looked at. */
const PLACES = [
  [0, 0.2],
  [0.4, 0.6],
  [0.8, 1],
] as const;

/**
 * Where each of `formulas` has ink: at its three heights, each from the left
 * over the middle to the right.
 */
async function inkOf(...formulas: readonly string[]): Promise<string[]> {
  const { item, drawn } = await shown(...formulas);
  const { scale, hasInk } = await pictureOf(item);
  const box = item.getBoundingClientRect();
  return drawn.map(({ firstElementChild }) => {
    if (firstElementChild === null) {
      throw new Error("the page shows an empty formula");
    }
    const { left, top, width, height } =
      firstElementChild.getBoundingClientRect();
    const x = (part: number) =>
      Math.round((left - box.left + part * width) * scale);
    const y = (part: number) =>
      Math.round((top - box.top + part * height) * scale);
    return PLACES.map(([above, below]) =>
      PLACES.map(([before, after]) =>
        hasInk(x(before), y(above), x(after), y(below)) ? "#" : ".",
      ).join(""),
    ).join(" ");
  });
}

/** Where each letter, number, and text of `formula` stands, by what it reads. */
async function placesOf(formula: string): Promise<(text: string) => DOMRect> {
  const { drawn } = await shown(formula);
  const tokens = drawn.flatMap((math) => [
    ...math.querySelectorAll("mi, mn, mtext"),
  ]);
  return (text) => {
    const token = tokens.find(({ textContent }) => textContent === text);
    if (token === undefined) {
      throw new Error(`the page shows no ${text}`);
    }
    return token.getBoundingClientRect();
  };
}

/** Checks that two edges, or two distances, are the same to a pixel. */
function expectInLine(one: number, other: number): void {
  expect(Math.abs(one - other)).toBeLessThan(1);
}

/** player/rendering#Number struck out or in a box */
test("what a menclose encloses is struck out, boxed, or under a line", async () => {
  const notations = {
    updiagonalstrike: "..# .#. #..",
    downdiagonalstrike: "#.. .#. ..#",
    "updiagonalstrike downdiagonalstrike": "#.# .#. #.#",
    horizontalstrike: "... ### ...",
    verticalstrike: ".#. .#. .#.",
    box: "### #.# ###",
    roundedbox: "### #.# ###",
    circle: "### #.# ###",
    top: "### ... ...",
    "left right": "#.# #.# #.#",
    "bottom left": "#.. #.. ###",
    actuarial: "### ..# ..#",
    longdiv: "### #.. #..",
    rightarrow: "... ... ...",
  };
  expect(
    await inkOf(
      ...Object.keys(notations).map(
        (notation) => `<menclose notation="${notation}">${ROOM}</menclose>`,
      ),
    ),
  ).toEqual(Object.values(notations));
  const [unnamed, division, enclosed, root] = await inkOf(
    `<menclose>${ROOM}</menclose>`,
    `<menclose notation="longdiv">${ROOM}</menclose>`,
    `<menclose notation="radical">${ROOM}</menclose>`,
    `<msqrt>${ROOM}</msqrt>`,
  );
  expect(unnamed).toBe(division);
  expect(enclosed).toBe(root);
});

/** player/rendering#Sum in columns */
test("the rows of an mstack stand under one another by their decimal points, or as it states, with a line where one is written", async () => {
  const at = await placesOf(
    "<mstack><mn>424</mn><msrow><mo>+</mo><mn>33.5</mn></msrow><msline/><mn>457.5</mn></mstack>",
  );
  expect(at("424").bottom).toBeLessThanOrEqual(at("33.5").top);
  expect(at("33.5").bottom).toBeLessThanOrEqual(at("457.5").top);
  expectInLine(at("424").left, at("457.5").left);
  expectInLine(at("33.5").right, at("457.5").right);
  const byComma = await placesOf(
    '<mstack decimalpoint=","><mn>7</mn><mn>8,25</mn></mstack>',
  );
  expectInLine(byComma("7").left, byComma("8,25").left);
  const byEnd = await placesOf(
    '<mstack stackalign="right"><mn>7</mn><mn>8.25</mn></mstack>',
  );
  expectInLine(byEnd("7").right, byEnd("8.25").right);
  expect(await inkOf(`<mstack>${ROOM}<msline/>${ROOM}</mstack>`)).toEqual([
    "... ### ...",
  ]);
});

/** player/rendering#Long multiplication */
test("each row of a shifted group stands a digit further to the left", async () => {
  const at = await placesOf(
    '<mstack><msgroup shift="1"><mn>369</mn><msgroup><mn>246</mn></msgroup><mn>123</mn></msgroup><msline/><mn>15129</mn></mstack>',
  );
  const digit = at("15129").width / 5;
  expectInLine(at("369").right, at("15129").right);
  expectInLine(at("369").right - at("246").right, digit);
  expectInLine(at("246").right - at("123").right, digit);
  expect(at("246").bottom).toBeLessThanOrEqual(at("123").top);
});

/** player/rendering#Equations on lines of their own */
test("what follows a forced break stands on a line of its own", async () => {
  const at = await placesOf(
    '<mi>x</mi><mo>=</mo><mn>2</mn><mspace linebreak="newline"/><mi>y</mi><mo>=</mo><mn>30</mn>',
  );
  expect(at("2").bottom).toBeLessThanOrEqual(at("30").top);
  expectInLine(at("x").left, at("y").left);
});

/** player/rendering#Augmented matrix and numbered equation */
test("a table has the lines and alignments it states, and the label of a row after the row", async () => {
  const row = (cells: number) =>
    `<mtr>${`<mtd>${ROOM}</mtd>`.repeat(cells)}</mtr>`;
  expect(
    await inkOf(
      `<mtable columnlines="none solid none">${row(4)}</mtable>`,
      `<mtable rowlines="none solid none">${row(1).repeat(4)}</mtable>`,
      `<mtable frame="solid">${row(1)}</mtable>`,
      `<mtable>${row(2).repeat(2)}</mtable>`,
    ),
  ).toEqual([".#. .#. .#.", "... ### ...", "### #.# ###", "... ... ..."]);
  const cells = (...numbers: readonly number[]) =>
    numbers
      .map((number) => `<mtd><mo>-</mo><mn>${String(number)}</mn></mtd>`)
      .join("");
  const at = await placesOf(
    `<mtable columnalign="left right"><mtr>${cells(1, 2, 3)}<mtd columnalign="left"><mn>4</mn></mtd></mtr><mtr>${cells(1001, 1002, 1003, 1004)}</mtr></mtable>`,
  );
  expectInLine(at("1").left, at("1001").left);
  expectInLine(at("2").right, at("1002").right);
  expectInLine(at("3").right, at("1003").right);
  expect(at("4").left).toBeLessThan(at("1004").left);
  const equation = await placesOf(
    "<mtable><mlabeledtr><mtd><mtext>(1)</mtext></mtd><mtd><mi>x</mi><mo>=</mo><mn>7</mn></mtd></mlabeledtr></mtable>",
  );
  expect(equation("(1)").left).toBeGreaterThan(equation("7").right);
  expect(equation("(1)").top).toBeLessThan(equation("7").bottom);
  expect(equation("(1)").bottom).toBeGreaterThan(equation("7").top);
});
