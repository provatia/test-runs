/**
 * What an interaction lets its candidate do by its attributes: begin before
 * the preparation is over, end the recording, and hear it.
 */
import type { QtiValue } from "@provatia/kernel-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { RetrieveFileEvent } from "../../src/index.ts";
import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import { accessibleNodes } from "../accessibility-tree.ts";
import {
  placeRecording,
  recordASecond,
  said,
  waitToSay,
} from "./placed-recording.ts";

const BEGIN_EARLY = ' data-begin-early="true"';
const PLAYBACK = ' data-playback="true"';

/** The names of the buttons that assistive technology is offered. */
async function buttons(): Promise<string[]> {
  return (await accessibleNodes())
    .filter(({ role }) => role === "button")
    .map(({ name }) => name);
}

/** What has the focus within `component`. */
function focused(component: Element): string | undefined {
  return component.shadowRoot?.activeElement?.textContent.trim();
}

/** Presses, by the keyboard alone, the button `name` of `component`. */
async function press(component: Element, name: string): Promise<void> {
  await expect.poll(buttons).toContain(name);
  for (let tabs = 0; tabs < 5 && focused(component) !== name; tabs += 1) {
    await userEvent.tab();
  }
  expect(focused(component)).toBe(name);
  await userEvent.keyboard("{Enter}");
}

/** The file that the response `value` holds. */
function fileOf(value: QtiValue | undefined): { mime: string; data: string } {
  return (value as { base: { file: { mime: string; data: string } } }).base
    .file;
}

/** player/rendering#Recording begun early */
test("the candidate ends a preparation of 420 seconds by the keyboard, and the interaction records at once and says so where the focus is", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 420,
    response: 45,
    attributes: BEGIN_EARLY,
  });
  const heard = await waitToSay(
    component,
    "Prepare your answer. Recording starts in 420 seconds.",
  );
  await press(component, ENGLISH_RECORDING.begin);
  const recording = "Recording. Speak now, for up to 45 seconds.";
  await waitToSay(component, recording, heard);
  expect(heard.slice(-2)).toEqual([
    "Prepare your answer. Recording starts in 420 seconds.",
    recording,
  ]);
  await expect.poll(() => focused(component)).toBe(recording);
  expect(reported.map(({ state }) => state)).toEqual(["recording"]);
  expect(await buttons()).toEqual([]);
  item.remove();
});

/** player/rendering#Preparation that ends by itself */
test("the focus on the control that starts the recording moves, as the preparation ends by itself, to what the interaction says", async () => {
  const { item, component } = await placeRecording({
    preparation: 3,
    response: 45,
    attributes: BEGIN_EARLY,
  });
  await expect.poll(buttons).toContain(ENGLISH_RECORDING.begin);
  component.shadowRoot?.querySelector("button")?.focus();
  const recording = "Recording. Speak now, for up to 45 seconds.";
  await waitToSay(component, recording);
  await expect.poll(() => focused(component)).toBe(recording);
  item.remove();
});

/** player/rendering#Press as the preparation ends */
test("a press meant for the control that starts the recording does not end it as the preparation has just ended by itself", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 1,
    response: 45,
    attributes: BEGIN_EARLY + PLAYBACK,
  });
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.begin]);
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.end]);
  component.shadowRoot?.querySelector("button")?.click();
  await recordASecond(component);
  expect(await buttons()).toEqual([ENGLISH_RECORDING.end]);
  expect(reported.map(({ state }) => state)).toEqual(["recording"]);
  item.remove();
});

/** player/rendering#Recording ended and heard by its candidate */
test("the candidate ends the recording by the keyboard, hears it, and stops what they hear, and the interaction records no other", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
    attributes: PLAYBACK,
  });
  const play = vi.spyOn(HTMLMediaElement.prototype, "play");
  onTestFinished(() => play.mockRestore());
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  await recordASecond(component);
  await press(component, ENGLISH_RECORDING.end);
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  await expect.poll(() => focused(component)).toBe(ENGLISH_RECORDING.recorded);
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);

  await press(component, ENGLISH_RECORDING.play);
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.stopPlaying]);
  const audio = play.mock.contexts[0] as HTMLAudioElement;
  await expect.poll(() => audio.currentTime).toBeGreaterThan(0);
  // The second of two presses would undo the first.
  await new Promise((resolve) => setTimeout(resolve, 600));
  await press(component, ENGLISH_RECORDING.stopPlaying);
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.play]);
  expect(audio.paused).toBe(true);
  expect(reported.length).toBe(2);
  item.remove();
});

/** player/rendering#Recorded answer heard on return */
test("a recorded answer that names its file alone is played once the host gives its bytes, to its end, and falls silent as the candidate leaves", async () => {
  const first = await placeRecording({ preparation: 0, response: 2 });
  await waitToSay(first.component, ENGLISH_RECORDING.recorded);
  await expect.poll(() => first.reported.length).toBe(2);
  const { mime, data } = fileOf(first.reported[1]?.value);
  const bytes = Uint8Array.from(atob(data), (byte) => byte.charCodeAt(0));
  first.item.remove();

  const file = "fil_06hzp1s2bq4m9c7xk3d5r8tvwa";
  const { item, component } = await placeRecording({
    attributes: PLAYBACK,
    responses: {
      RESPONSE: { base: { file: { id: file, mime } } },
    },
  });
  const play = vi.spyOn(HTMLMediaElement.prototype, "play");
  onTestFinished(() => play.mockRestore());
  const asked: string[] = [];
  item.addEventListener(RetrieveFileEvent.type, (event) => {
    asked.push(event.file);
    event.bytes = Promise.resolve(new Blob([bytes], { type: mime }));
  });
  await press(component, ENGLISH_RECORDING.play);
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.stopPlaying]);
  await expect
    .poll(buttons, { timeout: 8000 })
    .toEqual([ENGLISH_RECORDING.play]);

  await press(component, ENGLISH_RECORDING.play);
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.stopPlaying]);
  const audio = play.mock.contexts.at(-1) as HTMLAudioElement;
  expect(asked).toEqual([file]);
  item.remove();
  expect(audio.paused).toBe(true);
});

/** player/rendering#Recorded answer heard as the test is paused */
test("a recording that is played falls silent as the test is paused, and plays again from its button", async () => {
  const { item, component } = await placeRecording({
    preparation: 0,
    response: 4,
    attributes: PLAYBACK,
  });
  const play = vi.spyOn(HTMLMediaElement.prototype, "play");
  onTestFinished(() => play.mockRestore());
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  await press(component, ENGLISH_RECORDING.play);
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.stopPlaying]);
  const audio = play.mock.contexts[0] as HTMLAudioElement;

  item.suspended = true;
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.play]);
  expect(audio.paused).toBe(true);
  expect(audio.ended).toBe(false);

  item.suspended = false;
  // The second of two presses would undo the first.
  await new Promise((resolve) => setTimeout(resolve, 600));
  await press(component, ENGLISH_RECORDING.play);
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.stopPlaying]);
  item.remove();
});

/** player/rendering#Recorded answer that cannot be played */
test("where the recording cannot be fetched, the interaction says so, that the answer is recorded all the same, and offers to play it again", async () => {
  const { item, component } = await placeRecording({
    attributes: PLAYBACK,
    responses: {
      RESPONSE: {
        base: { file: { id: "fil_06hzp1s2bq4m9c7xk3d5r8tvwa" } },
      },
    },
  });
  item.addEventListener(RetrieveFileEvent.type, (event) => {
    event.bytes = Promise.reject(new TypeError("no connection"));
  });
  await press(component, ENGLISH_RECORDING.play);
  await waitToSay(component, ENGLISH_RECORDING.unplayed);
  expect(await buttons()).toEqual([ENGLISH_RECORDING.play]);
  item.remove();
});

/** player/rendering#Recording that states neither */
test("an interaction that states neither offers no control in the preparation, while it records, or once it has", async () => {
  const { item, component } = await placeRecording({
    preparation: 1,
    response: 2,
  });
  const offered = new Set<string>();
  const changed = new MutationObserver(() => {
    for (const button of component.renderRoot.querySelectorAll("button")) {
      offered.add(button.textContent.trim());
    }
  });
  changed.observe(component.renderRoot, {
    childList: true,
    subtree: true,
  });
  onTestFinished(() => changed.disconnect());
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect([...offered]).toEqual([]);
  expect(said(component)).toBe(ENGLISH_RECORDING.recorded);
  item.remove();
});
