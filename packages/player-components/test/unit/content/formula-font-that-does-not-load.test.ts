/**
 * The font of formulas on a device that has none, where the connection is gone
 * before it loads, in a file of its own: Vitest gives each file a page, where
 * no other test has loaded it.
 */
import { expect, onTestFinished, test, vi } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { withoutModule } from "../../blocked-modules.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";

/** player/rendering#Formula whose font does not load */
test("a formula is not shown until its font has loaded, and is told as what did not load", async () => {
  // A device that has none of the fonts asked for by name.
  vi.stubGlobal(
    "FontFace",
    class extends FontFace {
      constructor(family: string, source: string | BufferSource) {
        super(
          family,
          typeof source === "string" ? 'local("No such font")' : source,
        );
      }
    },
  );
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
  const unblock = await withoutModule("built-formula-font");
  const item = placeItem(
    itemMarkup(
      '<p><math xmlns="http://www.w3.org/1998/Math/MathML"><msqrt><mn>2</mn></msqrt></math></p>',
    ),
  );
  const notice = () => item.shadowRoot?.querySelector('[part="unloaded"]');
  await expect.poll(() => notice()?.role).toBe("alert");
  expect(bodyRoot(item).querySelector("math")).toBeNull();
  expect(bodyRoot(item).textContent).not.toContain("loading");
  await unblock();
  item.loadAgain();
  await item.updateComplete;
  expect(notice()).toBeNull();
  expect(bodyRoot(item).querySelector("math")?.textContent).toBe("2");
  expect(document.fonts.size).toBe(1);
});
