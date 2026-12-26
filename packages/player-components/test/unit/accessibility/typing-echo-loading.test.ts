import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";
import { recordSpeech } from "../../recorded-speech.ts";
import { turnedOn } from "../../supports.ts";

/** player/accessibility#Characters and words echoed in order */
test("what is typed before the code of speech has loaded is echoed in the order typed", async () => {
  const spoken = recordSpeech();
  const item = placeItem(
    itemMarkup(
      '<p>Name it: <qti-text-entry-interaction response-identifier="RESPONSE"/></p>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>',
    ),
  );
  item.supports = turnedOn(
    ["spoken"],
    "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>characters-and-words</typing-echo></spoken>",
  );
  await item.updateComplete;
  const field = bodyRoot(item)
    .querySelector("provatia-text-entry-interaction")
    ?.shadowRoot?.querySelector("input");
  if (field == null) {
    throw new Error("the text entry shows no field");
  }
  // In one task, so that no code loads between two of the characters.
  for (const data of "red planet ") {
    field.value += data;
    field.dispatchEvent(
      new InputEvent("input", { data, inputType: "insertText" }),
    );
  }
  await expect
    .poll(() => spoken.map(({ text }) => text))
    .toEqual(["r", "e", "d", "red", "p", "l", "a", "n", "e", "t", "planet"]);
});
