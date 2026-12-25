/**
 * The media interaction where the browser refuses to start media that no
 * person started, as it does for a page the candidate has not pressed in:
 * each test in a file of its own, as a press in a page lets it start media
 * from then on, and `vitest.config.ts` gives each file a page.
 */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { placeAutostart } from "./placed-autostart.ts";

/** player/rendering#Autostart the browser refuses */
test("autostart the browser refuses waits, and the control that plays starts it, counting one play", async () => {
  const { component, media, played } = await placeAutostart("");
  const control =
    component.shadowRoot?.querySelector<HTMLElement>("[data-play]");
  if (!control) {
    throw new Error("the interaction shows no control that plays");
  }
  expect(media.paused).toBe(true);
  const playing = new Promise((resolve) => {
    media.addEventListener("playing", resolve, { once: true });
  });
  await userEvent.click(control);
  await playing;
  await expect.poll(() => played).toEqual([1]);
});
