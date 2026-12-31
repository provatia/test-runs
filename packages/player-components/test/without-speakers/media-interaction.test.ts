import { nextEvent } from "@provatia/browser-testing/events";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../src/locales/index.ts";
import { placeAutostart } from "../placed-autostart.ts";
import { silence } from "../silence.ts";

/** player/rendering#Recording on a device without headphones or speakers */
test("a recording that the device cannot play counts no play, says what to connect, and is still to be played", async () => {
  const { component, media, played } = await placeAutostart("");
  const loaded = nextEvent(media, "canplay");
  media.src = silence(5);
  await loaded;
  const shown = (selector: string) =>
    component.shadowRoot?.querySelector<HTMLElement>(selector);
  const failed = nextEvent(media, "error");
  await userEvent.click(shown("[data-play]") ?? document.body);
  await failed;
  await component.updateComplete;
  expect(shown('[role="alert"]')?.textContent.trim()).toBe(
    ENGLISH.strings.media.unplayable,
  );
  expect(played).toEqual([]);
  const control = shown("[data-play]");
  expect(control?.textContent.trim()).toBe(ENGLISH.strings.media.play);
  expect(control?.hasAttribute("aria-disabled")).toBe(false);
});
