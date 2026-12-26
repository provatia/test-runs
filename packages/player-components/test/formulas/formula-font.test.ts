/**
 * The font of formulas, in each engine: a page asks for the one Provatia
 * brings only where the device has none, and a root is as tall as what it
 * holds.
 */
import { loadFormulaFont } from "@provatia/tokens/formula-font";
import { beforeEach, expect, onTestFinished, test } from "vitest";
import { page } from "vitest/browser";

import { itemMarkup } from "../../samples/items.ts";
import { adoptContentStyles } from "../../src/content/content-styles.ts";
import { placeItem } from "../placed-item.ts";

beforeEach(() => {
  document.fonts.clear();
});

/** Fonts of text, one of which each system that runs the tests has. */
const TEXT_FONTS = ["Arial", "ArialMT", "Liberation Sans", "LiberationSans"];

/** Whether the page has asked for the font Provatia brings. */
function hasAskedForFont(): boolean {
  return performance
    .getEntriesByType("resource")
    .some(({ name }) => name.includes("built-formula-font"));
}

/**
 * How tall the sign of a root over a fraction is drawn in content in
 * `language`, as a part of the height of the fraction. The box of a root holds
 * the fraction whatever is drawn, so the ink left of the fraction is measured.
 */
async function drawnRoot(language: string): Promise<number> {
  const host = document.createElement("div");
  host.style.cssText =
    "padding: 40px; background: white; color: black; font-size: 40px";
  host.lang = language;
  const root = host.attachShadow({ mode: "open" });
  adoptContentStyles(root, undefined);
  root.innerHTML =
    "<math><msqrt><mfrac><mi>l</mi><mi>g</mi></mfrac></msqrt></math>";
  document.body.append(host);
  onTestFinished(() => host.remove());
  const fraction = root.querySelector("mfrac")?.getBoundingClientRect();
  if (fraction === undefined) {
    throw new Error("the page shows no fraction");
  }
  const box = host.getBoundingClientRect();
  const base64 = await page.screenshot({ element: host, save: false });
  const picture = await createImageBitmap(
    new Blob([Uint8Array.from(atob(base64), (byte) => byte.charCodeAt(0))]),
  );
  const scale = picture.width / box.width;
  const width = Math.floor((fraction.left - box.left) * scale) - 1;
  const context = new OffscreenCanvas(width, picture.height).getContext("2d");
  if (context === null) {
    throw new Error("the browser draws no picture");
  }
  context.drawImage(picture, 0, 0);
  // The tip of the sign covers its rows in part, and how dark they are is the
  // system's choice, so whatever is not white is ink.
  const { data } = context.getImageData(0, 0, width, picture.height);
  const rows = Array.from({ length: picture.height }, (_, row) => row).filter(
    (row) =>
      data
        .subarray(row * width * 4, (row + 1) * width * 4)
        .some((value) => value < 255),
  );
  const [first = 0] = rows;
  return ((rows.at(-1) ?? first) - first + 1) / (fraction.height * scale);
}

test("a page asks for no font for an item without a formula, nor where the device has one", async () => {
  const item = placeItem(itemMarkup("<p>How long is a year?</p>"));
  await item.updateComplete;
  expect(document.fonts.size).toBe(0);
  await Promise.all([loadFormulaFont(TEXT_FONTS), loadFormulaFont(TEXT_FONTS)]);
  expect(document.fonts.size).toBe(1);
  await loadFormulaFont([]);
  expect(document.fonts.size).toBe(1);
  expect(hasAskedForFont()).toBe(false);
});

/** player/rendering#Formula on a device without a font for mathematics */
test("a root is as tall as the fraction it holds where the device has no font for mathematics", async () => {
  await loadFormulaFont([]);
  expect(hasAskedForFont()).toBe(true);
  expect(await drawnRoot("id")).toBeGreaterThanOrEqual(1);
});

test("a root is as tall as the fraction it holds with the font an item with a formula loads", async () => {
  const item = placeItem(
    itemMarkup(
      '<p><math xmlns="http://www.w3.org/1998/Math/MathML"><mn>687</mn></math></p>',
    ),
  );
  await item.updateComplete;
  expect(document.fonts.size).toBe(1);
  expect(await drawnRoot("id")).toBeGreaterThanOrEqual(1);
});

/** player/rendering#Formula in a Japanese item */
test.each(["ja", "ko", "ar"])(
  "a root is as tall as the fraction it holds in an item in %s",
  async (language) => {
    await loadFormulaFont([]);
    expect(await drawnRoot(language)).toBeGreaterThanOrEqual(1);
  },
);
