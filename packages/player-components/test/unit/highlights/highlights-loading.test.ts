/**
 * A highlight of an item first shown, in a file of its own: Vitest gives each
 * file a page, where no other test has loaded the code of interactions and
 * formulas, before which the content lacks some of its text.
 */
import type { HighlightId } from "@provatia/attempt-controller";
import type { ItemKey } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { itemMarkup, RESPONSE_DECLARATION } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";

test("a highlight in the prompt of an interaction, after a formula, is shown as the item is first shown", async () => {
  const text = "moons of Mars";
  const item = placeItem(
    itemMarkup(
      `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt><math xmlns="http://www.w3.org/1998/Math/MathML"><mn>2</mn></math>${text}</qti-prompt><qti-simple-choice identifier="A">Phobos</qti-simple-choice></qti-choice-interaction>`,
      RESPONSE_DECLARATION,
    ),
  );
  item.itemKey = "I1" as ItemKey;
  item.highlights = [
    {
      id: "highlight-1" as HighlightId,
      region: { kind: "item", identifier: "I1" },
      start: 1,
      end: 1 + text.length,
      text,
      note: "",
    },
  ];
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("mark")?.textContent).toBe(text);
});
