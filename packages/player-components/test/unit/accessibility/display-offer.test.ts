import type { Supports } from "@provatia/kernel-client";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import {
  type DisplayChoice,
  DisplayOffer,
} from "../../../src/accessibility/display-offer.ts";
import { type ActiveSupports, initialSupports } from "../../../src/index.ts";
import { placeItem } from "../../placed-item.ts";

/** How an item is shown with `supports`. */
async function lookOf(supports: ActiveSupports) {
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  item.supports = supports;
  await item.updateComplete;
  const { backgroundColor, color, fontSize, letterSpacing, zoom } =
    getComputedStyle(item);
  return {
    // To the default size of 16 pixels.
    size: (Number.parseFloat(fontSize) * Number(zoom)) / 16,
    zoom: Number(zoom),
    color,
    background: backgroundColor,
    letterSpacing,
    variant: item.getAttribute("data-provatia-variant"),
  };
}

/**
 * What is offered to a candidate whose PNP document holds `pnp` and names
 * `supports`; how an item looks as it opens, which is as the offer's first
 * choice makes it; and how it looks once they have chosen `choice` besides.
 */
async function offerOf(supports: Partial<Supports>, pnp: string) {
  const named = { active: [], offered: [], prohibited: [], ...supports };
  const given = initialSupports(named, pnpDocument(pnp));
  const offer = new DisplayOffer(named, given.document);
  const chosen = (choice: Partial<DisplayChoice>) =>
    lookOf(offer.apply(given.names, { ...offer.given, ...choice }));
  const first = await lookOf(given);
  expect(await chosen({})).toEqual(first);
  return { offer, first, chosen };
}

/** player/accessibility#Magnification without a zoom amount */
test("magnification without a zoom amount shows all content at the size chosen", async () => {
  const { offer, first, chosen } = await offerOf(
    { offered: ["magnification"] },
    "<magnification/>",
  );
  expect(offer.sizes).toEqual([1, 1.25, 1.5, 2, 3, 4]);
  expect(first).toMatchObject({ size: 1, zoom: 1 });
  expect(await chosen({ size: 4 })).toMatchObject({ size: 4, zoom: 4 });
});

/** player/accessibility#Size of the PNP document */
test("the size of the PNP document is offered in its place and shown at first", async () => {
  const { offer, first, chosen } = await offerOf(
    { active: ["magnification"] },
    '<magnification><all-content zoom-amount="1.75"/></magnification>',
  );
  expect(offer.sizes).toEqual([1, 1.25, 1.5, 1.75, 2, 3, 4]);
  expect(offer.given.size).toBe(1.75);
  expect(first).toMatchObject({ size: 1.75, zoom: 1.75 });
  expect(await chosen({ size: 1 })).toMatchObject({ size: 1, zoom: 1 });
});

test("a size that the PNP document offers is not shown before it is chosen", async () => {
  const { offer, first, chosen } = await offerOf(
    { offered: ["text-appearance"] },
    "<text-appearance><font-size>21</font-size></text-appearance>",
  );
  expect(offer.sizes).toEqual([1, 1.25, 1.5, 1.75, 2]);
  expect(first.size).toBe(1);
  expect((await chosen({ size: 1.75 })).size).toBe(1.75);
});

/** player/accessibility#Size of both supports */
test("a size chosen is that of the text, whichever supports the PNP document gives a size", async () => {
  const { offer, first, chosen } = await offerOf(
    { active: ["text-appearance", "magnification"] },
    '<text-appearance><font-size>18</font-size></text-appearance><magnification><text zoom-amount="2"/></magnification>',
  );
  expect(offer.given.size).toBe(3);
  expect(first).toMatchObject({ size: 3, zoom: 1 });
  expect(await chosen({ size: 1.5 })).toMatchObject({ size: 1.5, zoom: 1 });
  // One turned on alone gives the size at first, and the other none.
  const one = await offerOf(
    { active: ["text-appearance"], offered: ["magnification"] },
    '<text-appearance><font-size>18</font-size></text-appearance><magnification><all-content zoom-amount="2"/></magnification>',
  );
  expect(one.first).toMatchObject({ size: 1.5, zoom: 1 });
  expect(await one.chosen({ size: 3 })).toMatchObject({ size: 3, zoom: 3 });
});

/** player/accessibility#High contrast alone */
test("high contrast alone brings two colours and no size", async () => {
  const { offer, chosen } = await offerOf(
    { offered: ["high-contrast"] },
    "<high-contrast/>",
  );
  expect([offer.sizes, offer.colors, offer.hasLettering]).toEqual([
    [],
    ["standard", "high-contrast"],
    false,
  ]);
  expect((await chosen({ colors: "high-contrast" })).variant).toBe(
    "high-contrast",
  );
  expect((await chosen({ colors: "standard" })).variant).toBeNull();
});

test("text appearance brings each colour but those of a support that the PNP document prohibits", async () => {
  const all = await offerOf(
    { offered: ["text-appearance"] },
    "<text-appearance/>",
  );
  expect(all.offer.colors).toEqual([
    "standard",
    "high-contrast",
    "dark",
    "yellow-on-blue",
    "black-on-cream",
  ]);
  expect((await all.chosen({ colors: "dark" })).variant).toBe("dark");
  expect(await all.chosen({ colors: "yellow-on-blue" })).toMatchObject({
    color: "rgb(251, 235, 91)",
    background: "rgb(0, 0, 128)",
    variant: "dark",
  });
  const { offer } = await offerOf(
    { offered: ["text-appearance"], prohibited: ["high-contrast"] },
    "<text-appearance/><prohibit-set><high-contrast/></prohibit-set>",
  );
  expect(offer.colors).not.toContain("high-contrast");
});

/** player/accessibility#Colours of the PNP document */
test("the colours of the PNP document are offered as it gives them, and shown at first", async () => {
  const { offer, first, chosen } = await offerOf(
    { active: ["text-appearance"] },
    "<text-appearance><font-color>#808080</font-color><background-color>#FFFFFF</background-color></text-appearance>",
  );
  expect([offer.colors.at(-1), offer.given.colors]).toEqual(["own", "own"]);
  const own = { color: "rgb(128, 128, 128)", background: "rgb(255, 255, 255)" };
  expect(first).toMatchObject(own);
  expect(await chosen({ colors: "standard" })).not.toMatchObject(own);
  expect(await chosen({ colors: "own" })).toMatchObject(own);
  // Those of inverted polarity stand in the document as its attributes.
  const inverted = await offerOf(
    { offered: ["invert-display-polarity"] },
    '<invert-display-polarity foreground="#FFFFCC" background="#003300"/>',
  );
  expect(inverted.offer.colors).toEqual(["standard", "dark", "own"]);
  expect(await inverted.chosen({ colors: "own" })).toMatchObject({
    color: "rgb(255, 255, 204)",
    background: "rgb(0, 51, 0)",
  });
});

/** player/accessibility#Fonts and spacing of the PNP document */
test("the fonts and spacing of the PNP document are left without its size or its colours", async () => {
  const { offer, first, chosen } = await offerOf(
    { active: ["text-appearance"] },
    "<text-appearance><background-color>#000000</background-color><font-size>18</font-size><letter-spacing>2</letter-spacing></text-appearance>",
  );
  expect([offer.hasLettering, offer.given.isOwnLettering]).toEqual([
    true,
    true,
  ]);
  expect(first).toMatchObject({ size: 1.5, letterSpacing: "2.66667px" });
  const { letterSpacing, ...others } = first;
  expect(letterSpacing).not.toBe("normal");
  expect(await chosen({ isOwnLettering: false })).toEqual({
    ...others,
    letterSpacing: "normal",
  });
});

test("what is chosen leaves the other supports as they are", () => {
  const supports = {
    active: ["line-reader"],
    offered: ["high-contrast"],
    prohibited: [],
  };
  const { names, document } = initialSupports(
    supports,
    pnpDocument("<line-reader/><high-contrast/>"),
  );
  const offer = new DisplayOffer(supports, document);
  const chosen = offer.apply(names, {
    ...offer.given,
    colors: "high-contrast",
  });
  expect([...chosen.names]).toEqual(["line-reader", "high-contrast"]);
  const back = offer.apply(chosen.names, offer.given);
  expect([...back.names]).toEqual(["line-reader"]);
});
