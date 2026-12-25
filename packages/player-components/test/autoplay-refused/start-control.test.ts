/**
 * The media interaction where the browser refuses to start media that no
 * person started, as it does for a page the candidate has not pressed in:
 * each test in a file of its own, as a press in a page lets it start media
 * from then on, and Vitest gives each file a page.
 */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../src/locales/index.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { accessibleNodes } from "../accessibility-tree.ts";
import { placeAutostart } from "./placed-autostart.ts";

/** player/rendering#Autostart that waits for the candidate */
test("autostart without a control that pauses offers one that starts the media, by the keyboard, and its play is the one autostart asked for", async () => {
  const { component, media, played } = await placeAutostart(
    'data-qti-media-player-controls="none"',
  );
  const start =
    component.shadowRoot?.querySelector<HTMLElement>("[data-start]");
  if (!start) {
    throw new Error("the interaction offers no control that starts it");
  }
  expect(media.paused).toBe(true);
  expect(await accessibleNodes()).toContainEqual({
    role: "button",
    name: ENGLISH.strings.media.play,
    description: "Listen.",
  });
  const ended = new Promise((resolve) => {
    media.addEventListener("ended", resolve, { once: true });
  });
  start.focus();
  await userEvent.keyboard("{Enter}");
  await ended;
  await component.updateComplete;
  expect(played).toEqual([1]);
  expect(start.getAttribute("aria-disabled")).toBe("true");
  await userEvent.keyboard("{Enter}");
  expect(media.paused).toBe(true);
  expect(played).toEqual([1]);
  component.locale = INDONESIAN;
  await component.updateComplete;
  expect(start.textContent.trim()).toBe("Putar");
});
