/** The player of a recording, operated with the keyboard. */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { player, RECORDINGS } from "./recording-player.tsx";

/** platform/marking#Recording by the keyboard */
test("with the keyboard alone, a marker plays a recording, pauses it, and moves it 10 seconds back, each control named by what it does now", async () => {
  const { host, audio, place, buttons } = player(RECORDINGS.safari);
  await expect.poll(place).toBe("0:00 of 0:45");
  expect(host.querySelector('[role="group"]')?.getAttribute("aria-label")).toBe(
    "Recording 1",
  );
  expect(buttons()).toEqual(["Play", "Back 10 seconds", "Forward 10 seconds"]);
  audio.muted = true;
  await userEvent.keyboard("{Tab}{Enter}");
  await expect
    .poll(buttons)
    .toEqual(["Pause", "Back 10 seconds", "Forward 10 seconds"]);
  expect(document.activeElement?.textContent).toBe("Pause");
  // Moved on 20 seconds while it plays, then paused, and moved back 10.
  await userEvent.keyboard("{Tab}{Tab}{Enter}{Enter}");
  await expect.poll(() => audio.currentTime).toBeGreaterThanOrEqual(20);
  await userEvent.keyboard("{Shift>}{Tab}{Tab}{/Shift}{Enter}");
  await expect.poll(() => audio.paused).toBe(true);
  expect(buttons()[0]).toBe("Play");
  const paused = audio.currentTime;
  await userEvent.keyboard("{Tab}{Enter}");
  await expect
    .poll(() => audio.currentTime)
    .toBeCloseTo(Math.max(0, paused - 10), 1);
});

test("a recording that the browser cannot play is said to be so, to a screen reader as well, in place of its controls", async () => {
  const { host, buttons } = player("data:audio/mp4;base64,AAAA");
  await expect
    .poll(() => host.querySelector('[role="alert"]')?.textContent)
    .toBe("This browser cannot play this recording.");
  expect(buttons()).toEqual([]);
});

test("a player given another recording while one plays offers to play it", async () => {
  const { audio, place, buttons, replace } = player(RECORDINGS.safari);
  await expect.poll(place).toBe("0:00 of 0:45");
  audio.muted = true;
  await userEvent.keyboard("{Tab}{Enter}");
  await expect.poll(() => buttons()[0]).toBe("Pause");
  replace(RECORDINGS.chrome);
  await expect.poll(() => buttons()[0]).toBe("Play");
  expect(audio.paused).toBe(true);
});
