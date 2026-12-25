/**
 * The loading of the choices of "Display", in a file of its own: Vitest gives
 * each file a page, where no other test has loaded that code.
 */
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { expect, onTestFinished, test, vi } from "vitest";

import { DisplayOffer } from "../../../src/accessibility/display-offer.ts";
import { initialSupports } from "../../../src/index.ts";
import "../../../src/shell/display.ts";
import { withoutModule } from "../../blocked-modules.ts";
import { partOf, placeInPage } from "../../placed-item.ts";

/** player/accessibility#Display that does not load */
test("choices that did not load are said not to be there yet, and are shown once they load, without another press", async () => {
  const unblock = await withoutModule("/src/shell/display-panel");
  const supports = {
    active: [],
    offered: ["text-appearance"],
    prohibited: [],
  };
  const { document: read } = initialSupports(
    supports,
    pnpDocument("<text-appearance/>"),
  );
  const display = document.createElement("provatia-display");
  display.offer = new DisplayOffer(supports, read);
  placeInPage(display);
  const shown = (selector: string) =>
    display.shadowRoot?.querySelector<HTMLElement>(selector);
  await expect.poll(() => shown('[part="open"]')).toBeTruthy();
  const told = () => shown('[role="status"]')?.textContent.trim();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });

  shown('[part="open"]')?.click();
  await expect
    .poll(told)
    .toBe(
      "The choices have not loaded yet. They will appear here by themselves.",
    );
  expect(shown("input")).toBeNull();
  const dialog = partOf(display, "dialog", "dialog");
  expect(dialog.matches(":modal")).toBe(true);
  // Opened again, it goes on waiting as before.
  await vi.advanceTimersByTimeAsync(2_000);
  shown('[part="close"]')?.click();
  shown('[part="open"]')?.click();

  await unblock();
  await vi.advanceTimersByTimeAsync(3_000);
  await expect.poll(() => shown("input:checked")).toBeTruthy();
  expect(told()).toBe("");
  expect(display.shadowRoot?.activeElement).toBe(shown("input:checked"));
  shown('[part="close"]')?.focus();
  await vi.advanceTimersByTimeAsync(5_000);
  expect(display.shadowRoot?.activeElement).toBe(shown('[part="close"]'));
});
