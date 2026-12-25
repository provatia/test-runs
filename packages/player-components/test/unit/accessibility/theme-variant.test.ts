// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import {
  supportedVariant,
  VariantOverride,
} from "../../../src/accessibility/theme-variant.ts";
import { NO_SUPPORTS } from "../../../src/index.ts";
import { placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** player/accessibility#High-contrast theme */
test("with high contrast on, the item renderer names the high-contrast variant, and the variant the host named once it is off", async () => {
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  item.setAttribute("data-provatia-variant", "dark");
  item.supports = turnedOn(["high-contrast"]);
  await item.updateComplete;
  expect(item.getAttribute("data-provatia-variant")).toBe("high-contrast");
  item.supports = NO_SUPPORTS;
  await item.updateComplete;
  expect(item.getAttribute("data-provatia-variant")).toBe("dark");
});

/** player/accessibility#Inverted polarity */
test("with inverted polarity on without colours, the item renderer names the dark variant, and none once it is off", async () => {
  const item = placeItem(itemMarkup("<p>Mars</p>"));
  item.supports = turnedOn(
    ["invert-display-polarity"],
    "<invert-display-polarity/>",
  );
  await item.updateComplete;
  expect(item.getAttribute("data-provatia-variant")).toBe("dark");
  item.supports = NO_SUPPORTS;
  await item.updateComplete;
  expect(item.hasAttribute("data-provatia-variant")).toBe(false);
});

test("a variant the page names while the supports name one is kept, and named again once they name none", () => {
  const host = document.createElement("div");
  host.setAttribute("data-provatia-variant", "dark");
  const override = new VariantOverride(host);
  override.apply("high-contrast");
  host.setAttribute("data-provatia-variant", "light");
  override.apply("high-contrast");
  expect(host.getAttribute("data-provatia-variant")).toBe("high-contrast");
  override.apply(undefined);
  expect(host.getAttribute("data-provatia-variant")).toBe("light");
});

test("a variant the page names over the supports' is left as the page named it once they name none", () => {
  const host = document.createElement("div");
  const override = new VariantOverride(host);
  override.apply("dark");
  host.setAttribute("data-provatia-variant", "light");
  override.apply(undefined);
  expect(host.getAttribute("data-provatia-variant")).toBe("light");
});

/** The variant for a PNP document whose text appearance gives `colors`. */
function variantOf(colors: string): string | undefined {
  return supportedVariant(
    turnedOn(
      ["text-appearance"],
      `<text-appearance>${colors}</text-appearance>`,
    ),
  );
}

/** player/accessibility#Candidate's own dark colours */
test("the colours the candidate's document gives name the variant that the theme's other colours suit", () => {
  for (const [text, background, variant] of [
    ["#FFFF00", "#000000", "dark"],
    ["#000", "#ffd", "light"],
    // Of the two, the red is the lighter to the eye.
    ["#FF0000", "#404040", "dark"],
  ] as const) {
    expect(
      variantOf(
        `<font-color>${text}</font-color><background-color>${background}</background-color>`,
      ),
      `${text} on ${background}`,
    ).toBe(variant);
  }
});

/** player/accessibility#One colour alone */
test("a colour the candidate's document gives alone names the variant it stands out in", () => {
  for (const [name, color, variant] of [
    ["font-color", "#FFFF00", "dark"],
    ["font-color", "#000080", "light"],
    ["background-color", "#000080", "dark"],
    ["background-color", "#FFFFCC", "light"],
  ] as const) {
    expect(variantOf(`<${name}>${color}</${name}>`), `${name} ${color}`).toBe(
      variant,
    );
  }
});
