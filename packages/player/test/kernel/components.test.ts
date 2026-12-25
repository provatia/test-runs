import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { providedAttempt } from "@provatia/kernel-testing/provided";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import GUIDE from "../../../../docs/player.md?raw";
import "../../src/index.ts";
import { endTest, placePlayer } from "./placed-player.ts";

/**
 * The custom elements in `root` and in the shadow roots inside it, by
 * name: an element whose name holds a hyphen, as HTML requires of a
 * custom element's.
 */
function customElementsIn(root: ParentNode, found = new Set<string>()) {
  for (const element of root.querySelectorAll("*")) {
    if (element.localName.includes("-")) {
      found.add(element.localName);
    }
    if (element.shadowRoot !== null) {
      customElementsIn(element.shadowRoot, found);
    }
  }
  return found;
}

/**
 * player/composition#Complete player built from public components
 */
test("each custom element the complete player renders, during the attempt and in its review, is a public component documented in the player guide", async () => {
  const element = placePlayer(
    providedAttempt("components").candidateSessionToken,
  );
  const tool = document.createElement("button");
  tool.slot = "tools";
  tool.textContent = "Calculator";
  element.append(tool);
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceB"]'),
  );
  const rendered = customElementsIn(document.body);
  await endTest(element);
  const review = await whenShown(element, "provatia-review");
  await expect
    .poll(() => review.shadowRoot?.querySelector('[part="review"]'))
    .not.toBeNull();
  customElementsIn(document.body, rendered);
  expect([...rendered].sort()).toEqual(
    expect.arrayContaining([
      "provatia-choice-interaction",
      "provatia-item",
      "provatia-player",
      "provatia-review",
      "provatia-toolbar",
    ]),
  );
  for (const name of rendered) {
    expect(customElements.get(name), name).toBeDefined();
    expect(GUIDE, name).toContain(`\`<${name}>\``);
  }
});
