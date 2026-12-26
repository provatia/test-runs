import { expect, onTestFinished, test } from "vitest";

import { movesWith } from "../../samples/attempts.ts";
import "../../src/index.ts";
import { INDONESIAN } from "../../src/locales/index.ts";

test("a component given no locale shows nothing, and shows its words once its host gives one", async () => {
  const navigation = document.createElement("provatia-navigation");
  navigation.moves = movesWith({});
  document.body.append(navigation);
  onTestFinished(() => navigation.remove());
  await navigation.updateComplete;
  expect(navigation.shadowRoot?.textContent.trim()).toBe("");
  navigation.locale = INDONESIAN;
  await navigation.updateComplete;
  expect(
    navigation.shadowRoot?.querySelector('[part="next"]')?.textContent.trim(),
  ).toBe(INDONESIAN.strings.navigation.next);
});
