import { nextEvent } from "@provatia/browser-testing/events";
// The host loads the stylesheet of the tokens, which sizes the components.
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { toggledSupports } from "../../../src/accessibility/toggled-supports.ts";
import { readPnpDocument } from "../../../src/accessibility/pnp-document.ts";
import { ToggleSupportEvent } from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import type { ProvatiaSupportToggle } from "../../../src/shell/support-toggle.ts";
import "../../../src/shell/support-toggle.ts";
import { placeInPage } from "../../placed-item.ts";

/** A toggle of `support`, placed in the page until the test finishes. */
async function placeToggle(
  support: ProvatiaSupportToggle["support"],
): Promise<{ toggle: ProvatiaSupportToggle; button: HTMLButtonElement }> {
  const toggle = document.createElement("provatia-support-toggle");
  toggle.support = support;
  placeInPage(toggle);
  await toggle.updateComplete;
  const button = toggle.shadowRoot?.querySelector("button");
  if (button == null) {
    throw new Error("the toggle shows no button");
  }
  return { toggle, button };
}

test("a toggle is named by its support, pressed while the support is on, and asks for the other state", async () => {
  const { toggle, button } = await placeToggle("line-reader");
  expect(button.textContent.trim()).toBe("Line reader");
  expect(button.getAttribute("aria-pressed")).toBe("false");
  const asked = nextEvent<ToggleSupportEvent>(toggle, ToggleSupportEvent.type);
  await userEvent.click(button);
  const event = await asked;
  expect([event.support, event.isOn]).toEqual(["line-reader", true]);
  expect(button.getAttribute("aria-pressed")).toBe("false");
  toggle.isOn = true;
  await toggle.updateComplete;
  expect(button.getAttribute("aria-pressed")).toBe("true");
  const turnedOff = nextEvent<ToggleSupportEvent>(
    toggle,
    ToggleSupportEvent.type,
  );
  await userEvent.click(button);
  expect((await turnedOff).isOn).toBe(false);
});

test("a toggle takes its name from its locale, marked with the locale's language", async () => {
  const { toggle, button } = await placeToggle("magnification");
  toggle.locale = INDONESIAN;
  await toggle.updateComplete;
  expect(button.textContent.trim()).toBe("Pembesaran");
  expect(button.getAttribute("lang")).toBe("id");
});

test("focusing a toggle focuses its button", async () => {
  const { toggle, button } = await placeToggle("captions");
  toggle.focus();
  expect(toggle.shadowRoot?.activeElement).toBe(button);
});

test("a toggle without a support shows nothing", async () => {
  const toggle = document.createElement("provatia-support-toggle");
  placeInPage(toggle);
  await toggle.updateComplete;
  expect(toggle.shadowRoot?.querySelector("button")).toBeNull();
});

/** player/accessibility#Magnification without a zoom amount */
test("magnification is turned on and off only where the PNP document gives it a zoom amount", () => {
  const offered = { active: [], offered: ["magnification"], prohibited: [] };
  expect(
    toggledSupports(offered, readPnpDocument(pnpDocument("<magnification/>"))),
  ).toEqual([]);
  expect(
    toggledSupports(
      offered,
      readPnpDocument(
        pnpDocument('<magnification><text zoom-amount="1.5"/></magnification>'),
      ),
    ),
  ).toEqual(["magnification"]);
});
