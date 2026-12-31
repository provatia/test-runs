import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";

/** Whether the page has asked for the rules that load later. */
function hasAskedForRules(): boolean {
  return performance
    .getEntriesByType("resource")
    .some(({ name }) => name.includes("/src/content/later-shared-css."));
}

// player/performance#Shared CSS class of a later question
test("the rules of the shared classes load with the first content that names one, but for those that hide a text or mark a word", async () => {
  const item = placeItem(
    itemMarkup(
      `<p>Which <span class="qti-underline">planet</span> is red?</p>
       <p class="qti-hidden">Mars</p>
       <qti-choice-interaction class="qti-labels-upper-alpha" response-identifier="RESPONSE" max-choices="1">
         <qti-simple-choice identifier="A">Mars</qti-simple-choice>
       </qti-choice-interaction>`,
    ),
  );
  await item.updateComplete;
  const shown = (selector: string) => {
    const element = bodyRoot(item).querySelector(selector);
    if (element === null) {
      throw new Error(`nothing shows ${selector}`);
    }
    return getComputedStyle(element);
  };
  expect(shown(".qti-underline").textDecorationLine).toBe("underline");
  expect(shown(".qti-hidden").display).toBe("none");
  expect(hasAskedForRules()).toBe(false);

  item.markup = itemMarkup('<div><p class="qti-align-center">Mars</p></div>');
  await item.updateComplete;
  expect(shown(".qti-align-center").textAlign).toBe("center");
  // A browser may write the entry of a file after the module of it has run.
  await expect.poll(hasAskedForRules).toBe(true);
});
