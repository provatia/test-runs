/**
 * The recording interaction whose microphone gives nothing, or no more than an
 * empty room does.
 */
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import {
  PHASE_MILLISECONDS,
  placeRecording,
  said,
  waitToSay,
} from "./placed-recording.ts";

beforeEach(async () => {
  // As on Start: before a press, the browser makes and measures no sound.
  await userEvent.click(document.body);
});

/** The loudest that a phone recorded whose microphone heard nothing: -75 dB. */
const EMPTY_ROOM = 10 ** (-75 / 20);

/**
 * Has the browser give a microphone whose tone is as loud as `level`, 1 being
 * the loudest, which the function returned changes.
 */
function microphoneAt(level: number): (level: number) => void {
  const context = new AudioContext();
  const tone = new OscillatorNode(context);
  const gain = new GainNode(context, { gain: level });
  const microphone = new MediaStreamAudioDestinationNode(context, {
    channelCount: 1,
  });
  tone.connect(gain).connect(microphone);
  tone.start();
  const asked = vi
    .spyOn(navigator.mediaDevices, "getUserMedia")
    .mockImplementation(() => Promise.resolve(microphone.stream.clone()));
  onTestFinished(async () => {
    asked.mockRestore();
    await context.close();
  });
  return (changed) => {
    gain.gain.value = changed;
  };
}

/** What `component` says beside the recording that goes on. */
function told(component: Element): string {
  const [, beside] =
    component.shadowRoot?.querySelectorAll('[role="status"]') ?? [];
  return beside?.textContent.trim() ?? "";
}

/** player/rendering#Microphone that gives nothing */
test("a recording in which not a sound came gives no answer: the interaction says that nothing was recorded, and records once asked again", async () => {
  const setLevel = microphoneAt(0);
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 2,
  });
  const heard = await waitToSay(component, ENGLISH_RECORDING.empty);
  expect(heard).not.toContain(ENGLISH_RECORDING.recorded);
  setLevel(0.5);
  component.shadowRoot?.querySelector("button")?.click();
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(reported.map(({ state }) => state)).toEqual([
    "recording",
    "recording",
    "recorded",
  ]);
  item.remove();
});

/** player/rendering#Nobody heard */
test("where nobody is heard for the first 5 seconds, the interaction says so once beside the recording that goes on, until somebody is, and gives the answer", async () => {
  const setLevel = microphoneAt(EMPTY_ROOM);
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 9,
  });
  const begun = "Recording. Speak now, for up to 9 seconds.";
  await waitToSay(component, begun);
  const since = performance.now();
  expect(told(component)).toBe("");
  await expect
    .poll(() => told(component), { timeout: PHASE_MILLISECONDS })
    .toBe(ENGLISH_RECORDING.unheard);
  expect(performance.now() - since).toBeGreaterThan(4500);
  expect(said(component)).toBe(begun);
  setLevel(0.1);
  await expect.poll(() => told(component)).toBe("");
  setLevel(EMPTY_ROOM);
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(reported.at(-1)?.state).toBe("recorded");
  item.remove();
});

/** player/rendering#Silence that the browser does not measure */
test("a page held up for a second as the recording starts tells later that nobody is heard, and keeps a recording of which it did not hear all", async () => {
  microphoneAt(0);
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 8,
  });
  await waitToSay(component, "Recording. Speak now, for up to 8 seconds.");
  await new Promise((passed) => setTimeout(passed, 500));
  const heldUpAt = performance.now();
  while (performance.now() - heldUpAt < 1000) {
    // The page does nothing else.
  }
  await expect
    .poll(() => told(component), { timeout: PHASE_MILLISECONDS })
    .toBe(ENGLISH_RECORDING.unheard);
  expect(performance.now() - heldUpAt).toBeGreaterThan(5500);
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(reported.at(-1)?.state).toBe("recorded");
  item.remove();
});

/** player/rendering#Voice heard at once */
test("somebody who speaks and then thinks for longer than 5 seconds is told of no silence", async () => {
  const setLevel = microphoneAt(0.1);
  const { item, component } = await placeRecording({
    preparation: 0,
    response: 8,
  });
  await waitToSay(component, "Recording. Speak now, for up to 8 seconds.");
  await new Promise((passed) => setTimeout(passed, 1000));
  setLevel(EMPTY_ROOM);
  const seen = new Set<string>();
  const observer = new MutationObserver(() => seen.add(told(component)));
  if (component.shadowRoot !== null) {
    observer.observe(component.shadowRoot, { childList: true, subtree: true });
  }
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  observer.disconnect();
  expect(seen).not.toContain(ENGLISH_RECORDING.unheard);
  item.remove();
});

/** player/rendering#Silence that the browser does not measure */
test("a browser that holds its measuring back until a press has the interaction say nothing of silence, and give what it recorded", async () => {
  microphoneAt(0);
  vi.spyOn(AudioContext.prototype, "state", "get").mockReturnValue("suspended");
  onTestFinished(() => {
    vi.restoreAllMocks();
  });
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 7,
  });
  await waitToSay(component, "Recording. Speak now, for up to 7 seconds.");
  await new Promise((passed) => setTimeout(passed, 5700));
  expect(told(component)).toBe("");
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(reported.at(-1)?.state).toBe("recorded");
  item.remove();
});

/**
 * Has the clock of each sound context stand still for its first `seconds`,
 * though it says that it runs, as while the browser opens the sound output.
 */
function holdClock(seconds: number): void {
  const clock = Object.getOwnPropertyDescriptor(
    BaseAudioContext.prototype,
    "currentTime",
  );
  const held = vi
    .spyOn(BaseAudioContext.prototype, "currentTime", "get")
    .mockImplementation(function (this: BaseAudioContext) {
      return Math.max(0, Number(clock?.get?.call(this)) - seconds);
    });
  onTestFinished(() => held.mockRestore());
}

/** player/rendering#Sound output that is slow to open */
test.each([
  ["never goes", Infinity, 3],
  ["goes after a second and a half", 1.5, 3],
  ["goes as a recording of a second ends", 0.9, 1],
])(
  "where the clock of what measures the sound %s, a recording of which nothing was heard is the answer",
  async (_, seconds, response) => {
    microphoneAt(0);
    holdClock(seconds);
    const { item, component, reported } = await placeRecording({
      preparation: 0,
      response,
    });
    await waitToSay(component, ENGLISH_RECORDING.recorded);
    expect(reported.at(-1)?.state).toBe("recorded");
    item.remove();
  },
);

test("where that clock goes after half a second, a microphone that gives nothing is told of all the same", async () => {
  microphoneAt(0);
  holdClock(0.5);
  const { item, component } = await placeRecording({
    preparation: 0,
    response: 3,
  });
  const heard = await waitToSay(component, ENGLISH_RECORDING.empty);
  expect(heard).not.toContain(ENGLISH_RECORDING.recorded);
  item.remove();
});

test("the microphone is measured without a sound output, which may be slow to open", async () => {
  microphoneAt(0.1);
  const analysers = vi.spyOn(BaseAudioContext.prototype, "createAnalyser");
  onTestFinished(() => analysers.mockRestore());
  const { item, component } = await placeRecording({
    preparation: 0,
    response: 1,
  });
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(analysers.mock.contexts).toMatchObject([{ sinkId: { type: "none" } }]);
  item.remove();
});
