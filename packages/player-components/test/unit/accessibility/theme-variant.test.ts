// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import {
  NO_SUPPORTS,
  supportedVariant,
  VariantOverride,
} from "../../../src/index.ts";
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

/** player/accessibility#Candidate's own dark colours */
test("the colours the candidate's document gives name the variant that the theme's other colours suit", () => {
  const variantOf = (colors: string, support = "text-appearance") =>
    supportedVariant(
      turnedOn(
        [support],
        support === "text-appearance"
          ? `<text-appearance>${colors}</text-appearance>`
          : colors,
      ),
    );
  expect(
    variantOf(
      "<background-color>#000000</background-color><font-color>#FFFF00</font-color>",
    ),
  ).toBe("dark");
  expect(
    variantOf(
      "<background-color>#ffd</background-color><font-color>#000</font-color>",
    ),
  ).toBe("light");
  expect(variantOf("<font-color>#FFFF00</font-color>")).toBeUndefined();
  expect(
    variantOf(
      '<invert-display-polarity foreground="#FFFFFF" background="#003300"/>',
      "invert-display-polarity",
    ),
  ).toBe("dark");
});
