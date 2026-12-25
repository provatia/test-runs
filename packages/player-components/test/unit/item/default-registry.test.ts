import { expect, test } from "vitest";

import {
  CHOICE_INTERACTION,
  itemMarkup,
  RESPONSE_DECLARATION,
} from "../../../samples/items.ts";
import { defaultRegistry } from "../../../src/index.ts";
import { placeItem } from "../../placed-item.ts";

// This file runs in a page of its own, so no other test has loaded a
// component before it.
test("an interaction's component is loaded only when an item uses the interaction", async () => {
  await placeItem(itemMarkup("<p>No interaction here.</p>")).updateComplete;
  expect(customElements.get("provatia-choice-interaction")).toBeUndefined();
  await placeItem(itemMarkup(CHOICE_INTERACTION, RESPONSE_DECLARATION))
    .updateComplete;
  expect(customElements.get("provatia-choice-interaction")).toBeDefined();
});

/** The QTI interactions of the QTI 3.0.1 information model that the player renders. */
const INTERACTIONS = [
  "associate",
  "choice",
  "drawing",
  "end-attempt",
  "extended-text",
  "gap-match",
  "graphic-associate",
  "graphic-gap-match",
  "graphic-order",
  "hotspot",
  "hottext",
  "inline-choice",
  "match",
  "media",
  "order",
  "position-object",
  "select-point",
  "slider",
  "text-entry",
  "upload",
];

test("the default registry holds a renderer for each standard interaction", () => {
  expect(
    INTERACTIONS.filter(
      (name) => defaultRegistry.get(`qti-${name}-interaction`) === undefined,
    ),
  ).toEqual([]);
});
