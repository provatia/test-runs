/**
 * The font of formulas while it loads, where less motion is asked for, in a
 * file of its own: Vitest gives each file a page, where no other test has
 * loaded it.
 */
import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import { expect, onTestFinished, test, vi } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";

/** player/design-system#Word of waiting where less motion is asked for */
test("where less motion is asked for, a formula's place says that it loads as late as elsewhere, and at once then", async () => {
  await chromiumProtocol().send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-motion", value: "reduce" }],
  });
  vi.stubGlobal(
    "FontFace",
    class extends FontFace {
      override load(): Promise<FontFace> {
        return new Promise(() => undefined);
      }
    },
  );
  onTestFinished(async () => {
    vi.unstubAllGlobals();
    await chromiumProtocol().send("Emulation.setEmulatedMedia", {
      features: [],
    });
  });
  const item = placeItem(
    itemMarkup(
      '<p>What is <math xmlns="http://www.w3.org/1998/Math/MathML"><mn>2</mn></math> squared?</p>',
    ),
  );
  await expect
    .poll(() => bodyRoot(item).querySelector(".provatia-awaited"))
    .not.toBeNull();

  // One put there now has all of its wait before it.
  const awaited = document.createElement("span");
  awaited.className = "provatia-awaited";
  bodyRoot(item).append(awaited);
  const shownAt = (milliseconds: number) => {
    for (const animation of awaited.getAnimations()) {
      animation.pause();
      animation.currentTime = milliseconds;
    }
    return getComputedStyle(awaited).visibility;
  };
  expect(shownAt(210)).toBe("hidden");
  expect(shownAt(220)).toBe("visible");
});
