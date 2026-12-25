import { LitElement } from "lit";
import { expect, test } from "vitest";

import { ENGLISH, ENGLISH_LATER } from "../../../src/locales/index.ts";
import { LoadedWords } from "../../../src/locales/loaded-words.ts";

/** A component that shows a word that fails to load once. */
class Host extends LitElement {
  readonly locale = ENGLISH;
  asked = 0;
  readonly words = new LoadedWords(this, "later", {
    en: () => {
      this.asked += 1;
      return this.asked === 1
        ? Promise.reject(new TypeError("Failed to fetch"))
        : Promise.resolve(ENGLISH_LATER);
    },
    id: () => Promise.reject(new Error("not asked for")),
  });

  protected override render() {
    return this.words.locale()?.strings.later.check.back;
  }
}
customElements.define("test-loaded-words", Host);

test("words that did not load without a connection are asked for again once the network is back", async () => {
  const host = new Host();
  document.body.append(host);
  await host.updateComplete;
  await host.words.loading;
  expect(host.renderRoot.textContent).toBe("");
  window.dispatchEvent(new Event("online"));
  await expect
    .poll(() => host.renderRoot.textContent)
    .toBe(ENGLISH_LATER.check.back);
  expect(host.asked).toBe(2);
  host.remove();
});
