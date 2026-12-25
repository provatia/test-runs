/**
 * Each recording played in the browser the test runs in, Chromium and
 * WebKit, whichever browser's format it is in.
 */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import {
  PLAYED_MILLISECONDS,
  player,
  RECORDINGS,
} from "./recording-player.tsx";

/**
 * platform/marking#Spoken answer marked
 * platform/marking#Recording made in another browser
 */
test.each(Object.entries(RECORDINGS))(
  "a recording in the format %s records shows its length of 45 seconds, as the browser reads it, and plays from its start to its end",
  async (_, source) => {
    const { audio, place } = player(source);
    await expect.poll(place).toBe("0:00 of 0:45");
    audio.muted = true;
    audio.playbackRate = 16;
    await userEvent.click(
      audio.parentElement?.querySelector("button") ?? audio,
    );
    await expect
      .poll(() => audio.ended, { timeout: PLAYED_MILLISECONDS })
      .toBe(true);
    await expect.poll(place).toBe("0:45 of 0:45");
  },
);
