import { expect, test } from "vitest";

import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { placeInPage } from "../../placed-item.ts";

test("the save indicator says where the answers stand, and nothing before one is given", async () => {
  const indicator = document.createElement("provatia-save-indicator");
  placeInPage(indicator);
  await indicator.updateComplete;
  const status = indicator.shadowRoot?.querySelector('[role="status"]');
  expect(status?.textContent.trim()).toBe("");
  for (const state of ["saving", "kept", "saved", "unsaved"] as const) {
    indicator.state = state;
    await indicator.updateComplete;
    expect(status?.textContent.trim()).toBe(ENGLISH.strings.save[state]);
    // Each pause in typing would announce it again.
    expect(status?.getAttribute("aria-live")).toBe(
      state === "saving" ? "off" : null,
    );
  }
  indicator.locale = INDONESIAN;
  await indicator.updateComplete;
  expect(status?.textContent.trim()).toBe(INDONESIAN.strings.save.unsaved);
  expect(status?.getAttribute("lang")).toBe("id");
});
