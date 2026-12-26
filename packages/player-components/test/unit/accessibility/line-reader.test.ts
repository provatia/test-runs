// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup, RESPONSE_DECLARATION } from "../../../samples/items.ts";
import { NO_SUPPORTS, type ProvatiaItem } from "../../../src/index.ts";
import { bodyRoot, partOf, placeInPage, placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** A choice interaction of three planets, bound to `RESPONSE`. */
const PLANETS =
  '<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is closest to the Sun?</qti-prompt><qti-simple-choice identifier="A">Mercury</qti-simple-choice><qti-simple-choice identifier="B">Venus</qti-simple-choice><qti-simple-choice identifier="C">Earth</qti-simple-choice></qti-choice-interaction>';

/** The band of the line reader `item` shows, if it shows one. */
function bandOf(item: ProvatiaItem): Element | null | undefined {
  return item.shadowRoot?.querySelector('[part="line-reader"]');
}

/**
 * The colour the token `name` takes in `variant`, the light variant unless
 * another is named, as an element coloured with it computes it.
 */
function tokenColor(name: string, variant = "light"): string {
  const probe = document.createElement("div");
  probe.setAttribute("data-provatia-variant", variant);
  probe.style.color = `var(${name})`;
  placeInPage(probe);
  return getComputedStyle(probe).color;
}

/** player/accessibility#Line reader without a highlight colour */
test("a line reader without a highlight colour highlights the focused line in the light variant's line reader token", async () => {
  const item = placeItem(itemMarkup(PLANETS, RESPONSE_DECLARATION));
  item.setAttribute("data-provatia-variant", "light");
  item.supports = turnedOn(["line-reader"]);
  await item.updateComplete;
  await userEvent.tab();
  const band = bandOf(item);
  const focused = bodyRoot(item)
    .querySelector("provatia-choice-interaction")
    ?.shadowRoot?.querySelector('[data-choice-identifier="A"]');
  if (band == null || focused == null) {
    throw new Error("the item shows no band or no choice");
  }
  expect(getComputedStyle(band).fill).toBe(
    tokenColor("--provatia-semantic-color-line-reader"),
  );
  const line = band.getBoundingClientRect();
  const choice = focused.getBoundingClientRect();
  expect(line.top).toBeCloseTo(choice.top, 1);
  expect(line.bottom).toBeCloseTo(choice.bottom, 1);
});

test("the line reader leaves once it is turned off, and shows nothing while off", async () => {
  const item = placeItem(itemMarkup(PLANETS, RESPONSE_DECLARATION));
  await item.updateComplete;
  expect(bandOf(item)).toBeNull();
  item.supports = turnedOn(["line-reader"]);
  await item.updateComplete;
  expect(bandOf(item)).not.toBeNull();
  item.supports = NO_SUPPORTS;
  await item.updateComplete;
  expect(bandOf(item)).toBeNull();
});

test("in the dark variant, the band that screens the colours beneath it takes the variant's highlight, and the band that multiplies them white, which changes nothing", async () => {
  const item = placeItem(itemMarkup(PLANETS, RESPONSE_DECLARATION));
  item.setAttribute("data-provatia-variant", "dark");
  item.supports = turnedOn(["line-reader"]);
  await item.updateComplete;
  const part = (name: string) =>
    item.shadowRoot?.querySelector(`[part="${name}"]`);
  const multiplied = part("line-reader");
  const screened = part("line-reader-screen");
  if (multiplied == null || screened == null) {
    throw new Error("the item shows no bands");
  }
  expect([
    getComputedStyle(multiplied).fill,
    getComputedStyle(screened).fill,
  ]).toEqual([
    tokenColor("--provatia-primitive-color-neutral-0", "dark"),
    tokenColor("--provatia-primitive-color-neutral-800", "dark"),
  ]);
  expect([
    getComputedStyle(partOf(item, '[part="line-reader-overlay"]', "overlay"))
      .mixBlendMode,
    getComputedStyle(
      partOf(item, '[part="line-reader-screen-overlay"]', "screen overlay"),
    ).mixBlendMode,
  ]).toEqual(["multiply", "screen"]);
});

/** player/accessibility#Line reader with a highlight colour in the dark variant */
test("in the dark variant, a line reader with a highlight colour marks the line with the band that screens the colours beneath it in the variant's highlight", async () => {
  const item = placeItem(itemMarkup(PLANETS, RESPONSE_DECLARATION));
  item.setAttribute("data-provatia-variant", "dark");
  item.supports = turnedOn(
    ["line-reader"],
    '<line-reader highlight-color="#FFFF00"/>',
  );
  await item.updateComplete;
  await userEvent.tab();
  const screened = item.shadowRoot?.querySelector(
    '[part="line-reader-screen"]',
  );
  if (screened == null) {
    throw new Error("the item shows no screening band");
  }
  expect(getComputedStyle(screened).fill).toBe(
    tokenColor("--provatia-primitive-color-neutral-800", "dark"),
  );
  const choice = (identifier: string) => {
    const found = bodyRoot(item)
      .querySelector("provatia-choice-interaction")
      ?.shadowRoot?.querySelector(`[data-choice-identifier="${identifier}"]`);
    if (found == null) {
      throw new Error(`the item shows no choice ${identifier}`);
    }
    return found;
  };
  // The focus marks the focused choice's box.
  const focused = choice("A").getBoundingClientRect();
  const band = screened.getBoundingClientRect();
  expect(band.top).toBeCloseTo(focused.top, 1);
  expect(band.bottom).toBeCloseTo(focused.bottom, 1);
  // The pointer, at the middle of a choice, marks the line of its text
  // there: a band within the choice that holds the pointer's height. The
  // page's first pointer event moves it by nothing, which the line reader
  // takes for the page changing under it, so the pointer moves twice.
  await userEvent.hover(choice("B"));
  await userEvent.hover(choice("C"));
  await expect
    .poll(() => {
      const pointed = choice("C").getBoundingClientRect();
      const middle = pointed.top + pointed.height / 2;
      const line = screened.getBoundingClientRect();
      // Firefox rounds what it draws to a sixtieth of a pixel.
      return (
        line.height > 0 &&
        line.top > pointed.top - 0.1 &&
        line.bottom < pointed.bottom + 0.1 &&
        line.top <= middle &&
        middle <= line.bottom
      );
    })
    .toBe(true);
});

test("the band leaves the line it marked as another item is shown", async () => {
  const item = placeItem(itemMarkup(PLANETS, RESPONSE_DECLARATION));
  item.supports = turnedOn(["line-reader"]);
  await item.updateComplete;
  await userEvent.click(
    partOf(
      bodyRoot(item).querySelector("provatia-choice-interaction") ?? item,
      "input",
      "choice",
    ),
  );
  expect(Number(bandOf(item)?.getAttribute("height"))).toBeGreaterThan(0);
  item.markup = itemMarkup("<p>Mars</p>");
  await item.updateComplete;
  expect(bandOf(item)?.getAttribute("height")).toBe("0");
});
