import { expect, onTestFinished, test } from "vitest";

import { movesWith } from "../../samples/attempts.ts";
import "../../src/index.ts";
import { ENGLISH, INDONESIAN } from "../../src/locales/index.ts";
import { LocalizedElement } from "../../src/localized-element.ts";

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

test("a component whose code loads once it is in the page shows what it was given last", async () => {
  class LateComponent extends LocalizedElement {
    static override properties = {
      ...LocalizedElement.properties,
      text: { attribute: false },
    };
    declare text: string;
    protected override render() {
      return this.text;
    }
  }
  const late = document.createElement("provatia-late");
  const give = (text: string) => Object.assign(late, { locale: ENGLISH, text });
  give("earlier");
  document.body.append(late);
  onTestFinished(() => late.remove());
  customElements.define("provatia-late", LateComponent);
  give("last");
  await expect.poll(() => late.shadowRoot?.textContent).toBe("last");
});
