/**
 * Catalog cards that do not load until the connection is back, in a file of
 * its own: Vitest gives each file a page, where no other test has loaded
 * their code.
 */
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import type { ProvatiaItem } from "../../../src/index.ts";
import { withoutModule } from "../../blocked-modules.ts";
import { placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

/** The question `markup` beside a stimulus whose text has a card of `content`. */
function placeBesideCard(markup: string, content: string): ProvatiaItem {
  const item = placeItem(markup);
  item.stimuli = [
    {
      identifier: "year",
      markup:
        '<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="year" title="Mars"><qti-stimulus-body><p data-catalog-idref="year">A year</p></qti-stimulus-body></qti-assessment-stimulus>',
    },
  ];
  item.catalogCards = [
    {
      document: { kind: "stimulus", index: 0 },
      catalog: "year",
      card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>${content}</qti-html-content></qti-card>`,
    },
  ];
  item.supports = turnedOn(["linguistic-guidance"]);
  return item;
}

/** The text of the card `item` shows, and whether it says that a part did not load. */
function shownBy(item: ProvatiaItem): [string | undefined, boolean] {
  return [
    findThroughShadowRoots(item, "[data-provatia-card]")?.textContent.trim(),
    item.shadowRoot?.querySelector('[part="unloaded"]') != null,
  ];
}

/** player/rendering#Catalog card that does not load */
test("a card whose code, and then whose formula, does not load is told with each question that shows it, and shown once it is asked for again", async () => {
  await withoutModule("/src/accessibility/catalog-cards");
  const item = placeBesideCard(
    itemMarkup("<p>Question 1</p>"),
    'Days: <math xmlns="http://www.w3.org/1998/Math/MathML"><mn>687</mn></math>',
  );
  await expect.poll(() => shownBy(item)).toEqual([undefined, true]);

  const unblock = await withoutModule("/src/content/mathml");
  item.loadAgain();
  await expect.poll(() => shownBy(item)).toEqual(["Days:", true]);
  item.markup = itemMarkup("<p>Question 2</p>");
  await item.updateComplete;
  await expect.poll(() => shownBy(item)).toEqual(["Days:", true]);

  await unblock();
  item.loadAgain();
  await expect.poll(() => shownBy(item)).toEqual(["Days: 687", false]);
});

/** player/rendering#Catalog card of a stimulus after a question that did not load */
test("the card of a stimulus shows with the next question, though part of the question before never loaded", async () => {
  await withoutModule("/src/interactions/slider-interaction");
  const item = placeBesideCard(
    itemMarkup(
      '<qti-slider-interaction response-identifier="RESPONSE" lower-bound="0" upper-bound="9"/>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
    ),
    "687 days",
  );
  await expect.poll(() => shownBy(item)).toEqual([undefined, true]);

  item.markup = itemMarkup("<p>Question 2</p>");
  await expect.poll(() => shownBy(item)).toEqual(["687 days", false]);
});
