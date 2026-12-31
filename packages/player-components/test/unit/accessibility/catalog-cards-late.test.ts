/**
 * Catalog cards whose code comes late, as on a slow connection, in a file of
 * its own: Vitest gives each file a page, where no other test has loaded it.
 */
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import { expect, test, vi } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { placeItem } from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";

const code = vi.hoisted(() => {
  let load: () => void = () => undefined;
  const loaded = new Promise<void>((resolve) => {
    load = resolve;
  });
  return { asked: vi.fn(), load, loaded };
});

vi.mock(
  import("../../../src/accessibility/catalog-cards.ts"),
  async (importOriginal) => {
    code.asked();
    await code.loaded;
    return importOriginal();
  },
);

/** player/rendering#Catalog card whose code comes once the candidate has gone on */
test("the card of a stimulus shows as the candidate comes back to it, though its code came while they were elsewhere", async () => {
  const stimuli = [
    {
      identifier: "orbit",
      markup:
        '<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbit" title="Mars"><qti-stimulus-body><p>An <span data-catalog-idref="orbit">orbit</span></p></qti-stimulus-body></qti-assessment-stimulus>',
    },
  ];
  const item = placeItem(itemMarkup("<p>Question 1</p>"));
  item.stimuli = stimuli;
  item.catalogCards = [
    {
      document: { kind: "stimulus", index: 0 },
      catalog: "orbit",
      card: '<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="linguistic-guidance"><qti-html-content>The way around the Sun</qti-html-content></qti-card>',
    },
  ];
  item.supports = turnedOn(["linguistic-guidance"]);
  await expect.poll(() => code.asked.mock.calls.length).toBe(1);

  item.markup = itemMarkup("<p>Question 2</p>");
  item.stimuli = [];
  await item.updateComplete;
  code.load();
  await vi.dynamicImportSettled();

  item.markup = itemMarkup("<p>Question 3</p>");
  item.stimuli = stimuli;
  await expect
    .poll(() =>
      findThroughShadowRoots(item, "[data-provatia-card]")?.textContent.trim(),
    )
    .toBe("The way around the Sun");
});
