/**
 * The recording interaction of an item whose media interaction starts a
 * recording by itself, as one that asks the question.
 */
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import { bodyRoot } from "../placed-item.ts";
import { silence } from "../silence.ts";
import {
  placeRecording,
  type Recording,
  said,
  timer,
  waitToSay,
} from "./placed-recording.ts";

beforeAll(async () => {
  await commands.standIn();
});

const PREPARING = "Prepare your answer. Recording starts in 20 seconds.";

/**
 * A recording interaction after a media interaction with `attributes`,
 * which starts by itself, the audio of that, and its plays ended.
 */
async function placeAfterMedia(attributes: string, shown: Recording = {}) {
  const placed = await placeRecording({
    preparation: 20,
    response: 40,
    heard: `<qti-media-interaction response-identifier="PLAYS" autostart="true" ${attributes}><audio src="/question.wav"/></qti-media-interaction>`,
    ...shown,
  });
  const audio = bodyRoot(placed.item).querySelector("audio");
  if (audio === null) {
    throw new Error("the item shows no audio");
  }
  const plays = { ended: 0 };
  audio.addEventListener("ended", () => {
    plays.ended += 1;
  });
  return { ...placed, audio, plays };
}

/** Has the clock of the counts run ten times as fast, for one test. */
function hurryClock() {
  const now = performance.now.bind(performance);
  const clock = vi
    .spyOn(performance, "now")
    .mockImplementation(() => now() * 10);
  onTestFinished(() => clock.mockRestore());
}

/**
 * Plays `audio` with a file that a test holds, as no server has one, by the
 * control, since a browser may refuse a play that no person started.
 */
async function play(audio: HTMLAudioElement, seconds: number) {
  audio.src = silence(seconds);
  const control = audio
    .closest("provatia-media-interaction")
    ?.shadowRoot?.querySelector("[data-play]");
  if (!control) {
    throw new Error("the media interaction shows no control");
  }
  // Named "Pause" until the start of the file before this one is given up, and
  // the click finds it by the name it has when it is asked for.
  await expect
    .poll(() => control.textContent.trim())
    .toBe(ENGLISH.strings.media.play);
  await userEvent.click(control);
}

/** player/rendering#Question heard before the answer */
test("the preparation starts, whole, once the media that starts by itself has ended", async () => {
  const { item, component, audio, plays } =
    await placeAfterMedia('max-plays="1"');
  await waitToSay(component, ENGLISH_RECORDING.listening);
  expect(timer(component)).toBeUndefined();
  await play(audio, 1);
  expect(said(component)).toBe(ENGLISH_RECORDING.listening);
  await waitToSay(component, PREPARING);
  expect(plays.ended).toBe(1);
  item.remove();
});

/** player/rendering#Question heard twice */
test("the preparation starts once each play that loop asks for has ended", async () => {
  const { item, component, audio, plays } = await placeAfterMedia(
    'max-plays="2" loop="true"',
  );
  await waitToSay(component, ENGLISH_RECORDING.listening);
  await play(audio, 1);
  await waitToSay(component, PREPARING);
  expect(plays.ended).toBe(2);
  item.remove();
});

test("media that loops without an end holds the preparation for one play", async () => {
  const { item, component, audio, plays } = await placeAfterMedia(
    'max-plays="0" loop="true"',
  );
  await waitToSay(component, ENGLISH_RECORDING.listening);
  await play(audio, 1);
  await waitToSay(component, PREPARING);
  expect(plays.ended).toBe(1);
  item.remove();
});

/** player/rendering#Question that does not play */
test("the preparation starts once media that does not load has stood still for 20 seconds", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "performance"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const { item, component } = await placeAfterMedia('max-plays="1"');
  await waitToSay(component, ENGLISH_RECORDING.listening);
  vi.advanceTimersByTime(19_500);
  await component.updateComplete;
  expect(said(component)).toBe(ENGLISH_RECORDING.listening);
  vi.advanceTimersByTime(500);
  await waitToSay(component, PREPARING);
  item.remove();
});

/** player/rendering#Question that does not play */
test("the preparation starts once media that is paused has stood still", async () => {
  hurryClock();
  const { item, component, audio, plays } =
    await placeAfterMedia('max-plays="1"');
  await waitToSay(component, ENGLISH_RECORDING.listening);
  await play(audio, 30);
  await expect.poll(() => audio.currentTime).toBeGreaterThan(0.3);
  audio.pause();
  await waitToSay(component, PREPARING);
  expect(plays.ended).toBe(0);
  item.remove();
});

test("media that plays for longer than it may stand still is heard to its end", async () => {
  hurryClock();
  const { item, component, audio, plays } =
    await placeAfterMedia('max-plays="1"');
  await waitToSay(component, ENGLISH_RECORDING.listening);
  await play(audio, 4);
  await waitToSay(component, PREPARING);
  expect(plays.ended).toBe(1);
  item.remove();
});

/** player/rendering#Question already heard */
test("the preparation starts at once where the media's plays are used up", async () => {
  const { item, component } = await placeAfterMedia('max-plays="1"', {
    responses: { PLAYS: { base: { integer: 1 } } },
  });
  const heard = await waitToSay(component, PREPARING);
  expect(heard).not.toContain(ENGLISH_RECORDING.listening);
  item.remove();
});

/** player/rendering#Item left while the question is heard */
test("left while the media plays, the interaction reports nothing and frees the microphone", async () => {
  const { item, component, audio, reported } =
    await placeAfterMedia('max-plays="1"');
  await waitToSay(component, ENGLISH_RECORDING.listening);
  const page =
    component.shadowRoot?.querySelector("iframe")?.contentWindow ?? undefined;
  const asked = vi.spyOn(
    (page as Window & typeof globalThis).navigator.mediaDevices,
    "getUserMedia",
  );
  item.readOnly = true;
  await item.updateComplete;
  item.readOnly = false;
  await item.updateComplete;
  await waitToSay(component, ENGLISH_RECORDING.listening);
  await play(audio, 30);
  const stream = await (asked.mock.results[0]?.value as Promise<MediaStream>);
  await component.complete();
  expect(stream.getTracks().map(({ readyState }) => readyState)).toEqual([
    "ended",
  ]);
  item.remove();
  expect(reported).toEqual([]);
});
