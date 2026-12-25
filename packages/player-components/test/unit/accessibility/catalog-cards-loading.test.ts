/**
 * The loading of the code of catalog cards, in a file of its own: Vitest
 * gives each file a page, where no other test has loaded that code.
 */
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { NO_SUPPORTS } from "../../../src/index.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** Whether the page has loaded the code that presents catalog cards. */
function hasLoadedCards(): boolean {
  return performance
    .getEntriesByType("resource")
    .some(({ name }) => name.includes("/src/accessibility/catalog-cards"));
}

/** player/performance#Catalog card of a support that is off */
test("the code of catalog cards is loaded once the support of one is on", async () => {
  const item = placeItem(itemMarkup('<p data-catalog-idref="mars">Mars</p>'));
  item.catalogCards = [
    {
      document: { kind: "item" },
      catalog: "mars",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="glossary-on-screen"><qti-html-content>The fourth planet.</qti-html-content></qti-card>',
    },
  ];
  item.supports = turnedOn(["spoken"]);
  await item.updateComplete;
  expect(hasLoadedCards()).toBe(false);
  item.supports = turnedOn(["glossary-on-screen"]);
  await item.updateComplete;
  expect(hasLoadedCards()).toBe(true);
  const control = bodyRoot(item).querySelector("[data-support]");
  expect(control?.checkVisibility()).toBe(true);
  item.supports = NO_SUPPORTS;
  await item.updateComplete;
  expect(control?.checkVisibility()).toBe(false);
});
