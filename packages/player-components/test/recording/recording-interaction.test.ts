/**
 * The recording interaction where the browser grants the microphone, as a
 * candidate allows it when the browser asks.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";
import { commands } from "vitest/browser";

import {
  ResponseChangedEvent,
  ResponseDelayedEvent,
  ResponseKeptEvent,
} from "../../src/index.ts";
import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import { isSounding } from "../../src/shell/sounding.ts";
import { accessibleNodes } from "../accessibility-tree.ts";
import { bodyRoot, directionOf, partOf } from "../placed-item.ts";
import {
  placePortableItem,
  portableInteraction,
  itemMarkup as portableItemMarkup,
} from "../portable-custom/placed-interaction.ts";
import { resizeViewport } from "../viewport.ts";
import {
  buttons,
  PHASE_MILLISECONDS,
  placeRecording,
  press,
  recordASecond,
  said,
  timer,
  told,
  waitToSay,
} from "./placed-recording.ts";

beforeAll(async () => {
  await commands.standIn();
});

/** The state of an answer cut short, which names its seconds. */
const CUT = /^cut \d+\.\d$/;

/** player/rendering#Recording without a length */
test.each([0, -5, Number.NaN])(
  "an interaction whose data-response-seconds is %d says that the page cannot record, and asks for no microphone",
  async (response) => {
    const asked = vi.spyOn(navigator.mediaDevices, "getUserMedia");
    onTestFinished(() => {
      asked.mockRestore();
    });
    const { component, reported } = await placeRecording({ response });
    await waitToSay(component, ENGLISH_RECORDING.impossible);
    expect(asked).not.toHaveBeenCalled();
    expect(reported).toEqual([]);
  },
);

/**
 * player/rendering#Preparation and response
 * player/rendering#Recording followed by a screen reader
 */
test("granted the microphone, the interaction counts down the preparation, records for the response time, and reports the recording as an audio file, saying each phase as it starts with no action of the candidate", async () => {
  const { component, reported } = await placeRecording({
    preparation: 1,
    response: 2,
  });
  const heard = await waitToSay(
    component,
    "Recording. Speak now, for up to 2 seconds.",
  );
  expect(timer(component)).toMatch(/^Recording left 0:0[12]$/);
  await waitToSay(component, "The answer is recorded.", heard);
  expect(heard).toEqual([
    "Your answer is recorded with the microphone. Allow it when the browser asks; recording starts after the preparation time.",
    "Prepare your answer. Recording starts in 1 second, with a short tone. Then speak for up to 2 seconds.",
    "Recording. Speak now, for up to 2 seconds.",
    "The answer is recorded.",
  ]);
  await expect.poll(() => reported.length).toBe(2);
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);
  const file = (
    reported[1]?.value as { base: { file: { mime: string; data: string } } }
  ).base.file;
  expect(file.mime).toMatch(/^audio\//);
  expect(atob(file.data).length).toBeGreaterThan(1000);
});

/**
 * player/rendering#Tone before a recording
 * player/rendering#Recording followed by a screen reader
 */
test("a tone has ended before the recorder starts, and no live region says what is shown until the recording has ended", async () => {
  const played = vi.spyOn(HTMLAudioElement.prototype, "play");
  const started = vi.spyOn(MediaRecorder.prototype, "start");
  onTestFinished(() => {
    played.mockRestore();
    started.mockRestore();
  });
  const { item, component } = await placeRecording({
    preparation: 1,
    response: 2,
  });
  const phase = () => partOf(component, '.phase[aria-live="polite"]', "phase");
  await waitToSay(component, ENGLISH_RECORDING.preparing(1, 2));
  expect(told(phase())).toBe(ENGLISH_RECORDING.preparing(1, 2));
  await waitToSay(component, ENGLISH_RECORDING.recording(2));
  expect(told(phase())).toBe("");
  expect(started).not.toHaveBeenCalled();
  const ended = vi.fn();
  // Captured, so that the component hears of it later.
  (played.mock.contexts[0] as HTMLAudioElement).addEventListener(
    "ended",
    () => void ended(),
    { capture: true },
  );
  await expect.poll(() => started.mock.calls.length).toBe(1);
  expect(ended).toHaveBeenCalledBefore(started);
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(told(phase())).toBe(ENGLISH_RECORDING.recorded);
  item.remove();
});

/** player/rendering#Question left as the tone sounds */
test("a question left as the tone sounds records nothing, and frees the microphone", async () => {
  const started = vi.spyOn(MediaRecorder.prototype, "start");
  const asked = vi.spyOn(navigator.mediaDevices, "getUserMedia");
  onTestFinished(() => {
    started.mockRestore();
    asked.mockRestore();
  });
  const { item, component, reported } = await placeRecording({
    preparation: 1,
    response: 2,
  });
  await waitToSay(component, ENGLISH_RECORDING.recording(2));
  item.remove();
  const stream = (await asked.mock.results[0]?.value) as MediaStream;
  expect(stream.getTracks().map(({ readyState }) => readyState)).toEqual([
    "ended",
  ]);
  await new Promise((resolve) => setTimeout(resolve, 400));
  expect(started).not.toHaveBeenCalled();
  expect(reported).toEqual([]);
});

/** player/design-system#Time left at twice the text size */
test("with the text at twice its size, the time left stands within an item 256 CSS pixels wide, as one is between the margins of a viewport of 320", async () => {
  await resizeViewport(320, 640);
  const root = document.documentElement;
  root.style.fontSize = "200%";
  onTestFinished(() => {
    root.style.fontSize = "";
  });
  const { item, component } = await placeRecording({ preparation: 20 });
  item.style.inlineSize = "256px";
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 2));
  const time = partOf(component, '[role="timer"] span:last-child', "time left");
  expect(time.textContent).toMatch(/^0:\d\d$/);
  expect(time.getBoundingClientRect().right).toBeLessThanOrEqual(
    item.getBoundingClientRect().right,
  );
});

/** player/accessibility#Larger text of the time left */
test("a larger font size of the PNP document enlarges the time left as it does the words beside it", async () => {
  const { item, component } = await placeRecording({
    preparation: 20,
    pnp: "<text-appearance><font-size>18</font-size></text-appearance>",
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 2));
  const sizes = () =>
    ["span:first-child", "span:last-child"].map((part) =>
      parseFloat(
        getComputedStyle(partOf(component, `[role="timer"] ${part}`, part))
          .fontSize,
      ),
    );
  const [words = 0, time = 0] = sizes();
  item.supports = { ...item.supports, names: new Set(["text-appearance"]) };
  await item.updateComplete;
  expect(sizes()).toEqual([1.5 * words, 1.5 * time]);
});

/** player/rendering#Asset URLs renewed while the candidate records */
test("an item given again with renewed asset URLs lets the recording go on", async () => {
  const { component, item } = await placeRecording({
    preparation: 1,
    response: 40,
  });
  const beside = (grant: string) =>
    item.markup?.replace(
      /<img[^>]*>|(?=<qti-portable-custom-interaction)/,
      `<img src="/v1/assets/${grant}/root/town.png" alt="A town"/>`,
    );
  item.markup = beside("grant-1");
  await item.updateComplete;
  const recording =
    bodyRoot(item).querySelector("provatia-recording-interaction") ?? component;
  await waitToSay(recording, "Recording. Speak now, for up to 40 seconds.");
  item.markup = beside("grant-2");
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("provatia-recording-interaction")).toBe(
    recording,
  );
  expect(said(recording)).toBe("Recording. Speak now, for up to 40 seconds.");
  item.remove();
});

/** player/design-system#English on a right-to-left page */
test("on a right-to-left page, what the interaction says in English reads from left to right", async () => {
  const { item, component } = await placeRecording({
    preparation: 20,
    states: { RESPONSE: "recording" },
  });
  item.dir = "rtl";
  const phase = ENGLISH_RECORDING.preparing(20, 2);
  await waitToSay(component, phase);
  for (const text of [ENGLISH_RECORDING.lost, phase]) {
    expect(directionOf(item, text)).toBe("ltr");
  }
  item.remove();
});

/** player/rendering#Additional testing time */
test("a time multiplier of 1.5 stretches the preparation of 20 seconds to 30, and the recording of 40 to 60", async () => {
  const pnp =
    "<additional-testing-time><time-multiplier>1.5</time-multiplier></additional-testing-time>";
  const { component, item } = await placeRecording({
    preparation: 20,
    response: 40,
    pnp,
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(30, 60));
  expect(timer(component)).toMatch(/^Preparation left 0:(30|29)$/);
  item.remove();
  const recorded = await placeRecording({ preparation: 1, response: 40, pnp });
  await waitToSay(
    recorded.component,
    "Recording. Speak now, for up to 60 seconds.",
  );
  recorded.item.remove();
});

test("a time multiplier of additional testing time the document prohibits leaves the counts as stated", async () => {
  const { component, item } = await placeRecording({
    preparation: 20,
    response: 40,
    pnp: "<additional-testing-time><time-multiplier>1.5</time-multiplier></additional-testing-time><prohibit-set><additional-testing-time/></prohibit-set>",
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  item.remove();
});

/** player/rendering#Additional minutes */
test("additional minutes leave the counts as stated", async () => {
  const { component, item } = await placeRecording({
    preparation: 20,
    response: 40,
    pnp: "<additional-testing-time><fixed-minutes>15</fixed-minutes></additional-testing-time>",
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  item.remove();
});

/** player/rendering#Time limit while recording */
test("a recording that a time limit cuts short says and counts the seconds it truly takes, and is given 3 seconds before the limit", async () => {
  let endsAt: number | undefined;
  const { component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
    secondsLeft: () => {
      const now = performance.now();
      endsAt ??= now + 6000;
      return (endsAt - now) / 1000;
    },
  });
  await waitToSay(component, "Recording. Speak now, for up to 3 seconds.");
  expect(timer(component)).toBe("Recording left 0:03");
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  const left = ((endsAt ?? 0) - performance.now()) / 1000;
  expect(left).toBeGreaterThan(2);
  expect(left).toBeLessThan(3.5);
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);
});

/** player/rendering#Long recording before a time limit */
test("the longer a recording, the sooner before a time limit it ends, by the time a slow line takes to send it", async () => {
  const { component, item } = await placeRecording({
    preparation: 0,
    response: 100,
    secondsLeft: () => 90,
  });
  // 83.4 seconds are sent in 3.6, which 3 more follow.
  await waitToSay(component, "Recording. Speak now, for up to 84 seconds.");
  item.remove();
});

/** player/rendering#Time left too short to record */
test("without the time to record and send an answer, none is begun, and it is once time is granted", async () => {
  let left = 3.9;
  const { component, item, reported } = await placeRecording({
    preparation: 1,
    response: 45,
    secondsLeft: () => left,
  });
  await waitToSay(component, ENGLISH_RECORDING.unrecorded);
  expect(timer(component)).toBeUndefined();
  expect(item.isRecording).toBe(false);
  expect(reported).toEqual([]);
  left = 60;
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  item.remove();
});

test("the host is told of an answer still to come from the start of a recording until it is given", async () => {
  const { component, item, reported } = await placeRecording({
    preparation: 0,
    response: 1,
  });
  const delayed: { sounds: boolean; isRecording: boolean; reports: number }[] =
    [];
  item.addEventListener(ResponseDelayedEvent.type, () => {
    delayed.push({
      sounds: isSounding(document),
      isRecording: item.isRecording,
      reports: reported.length,
    });
  });
  expect(isSounding(document)).toBe(false);
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(delayed).toEqual([{ sounds: true, isRecording: true, reports: 1 }]);
  expect(isSounding(document)).toBe(false);
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);
});

/**
 * The item renderer completes the interaction before it shows another item,
 * whether the candidate moves or the kernel moves them.
 *
 * player/rendering#Item left while recording
 * player/rendering#Time limit of a hidden section while recording
 */
test("left while it records, the interaction stops and reports what it recorded", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
  });
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  await recordASecond(component);
  const completed = nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  // As the item renderer does before it shows the next item.
  await component.complete();
  const { value, state } = await completed;
  expect(state).toBe("recorded");
  expect(
    (value as { base: { file: { mime: string } } }).base.file.mime,
  ).toMatch(/^audio\//);
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);
  expect(said(component)).toBe("The answer is recorded.");
});

test("asked again to end a recording that is ending, the item waits until it is reported", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
  });
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  await recordASecond(component);
  void item.endRecording();
  await item.endRecording();
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);
});

test("a recorder that never says it has stopped keeps the item waiting for 5 seconds, after which it reports what the recorder has handed over", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
  });
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  await recordASecond(component);
  const stop = vi
    .spyOn(MediaRecorder.prototype, "stop")
    .mockImplementation(function (this: MediaRecorder) {
      this.requestData();
    });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
    stop.mockRestore();
  });
  const ended = item.endRecording();
  const [recorder] = stop.mock.contexts as [MediaRecorder];
  await nextEvent(recorder, "dataavailable");
  vi.advanceTimersByTime(5000);
  await ended;
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);
  const { data } = (reported[1]?.value as { base: { file: { data: string } } })
    .base.file;
  expect(data).not.toBe("");
});

test("a recording takes 32 kilobits a second, so that a slow line sends 45 seconds of it in 2", async () => {
  const start = vi.spyOn(MediaRecorder.prototype, "start");
  onTestFinished(() => start.mockRestore());
  const { item } = await placeRecording({
    preparation: 0,
    response: 45,
  });
  await expect.poll(() => start.mock.contexts.length).toBe(1);
  const [recorder] = start.mock.contexts as [MediaRecorder];
  expect(recorder.audioBitsPerSecond).toBe(32_000);
  item.remove();
});

/** player/rendering#Microphone lost while recording */
test("a microphone lost while it records ends the recording, which reports what it recorded, and lets the candidate answer again", async () => {
  const start = vi.spyOn(MediaRecorder.prototype, "start");
  onTestFinished(() => start.mockRestore());
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
  });
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  await recordASecond(component);
  // A track whose microphone is unplugged ends, as one that is stopped does.
  const [recorder] = start.mock.contexts as MediaRecorder[];
  for (const track of recorder?.stream.getTracks() ?? []) {
    track.stop();
  }
  await waitToSay(component, ENGLISH_RECORDING.cut);
  await item.readResponses();
  expect(reported.map(({ state }) => state)).toEqual([
    "recording",
    expect.stringMatching(CUT),
  ]);
  expect(
    (reported[1]?.value as { base: { file: { mime: string } } }).base.file.mime,
  ).toMatch(/^audio\//);
});

/** player/rendering#Microphone lost during the preparation */
test("a microphone lost during the preparation stops the countdown, and the interaction says that none is found, with a control that asks again", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 20,
    response: 40,
  });
  const preparing = ENGLISH_RECORDING.preparing(20, 40);
  await waitToSay(component, preparing);
  // Suspended and resumed, it asks for the microphone again.
  const asked = vi.spyOn(navigator.mediaDevices, "getUserMedia");
  onTestFinished(() => asked.mockRestore());
  item.readOnly = true;
  await item.updateComplete;
  item.readOnly = false;
  await item.updateComplete;
  await waitToSay(component, preparing);
  const stream = await (asked.mock.results[0]?.value as
    Promise<MediaStream> | undefined);
  for (const track of stream?.getTracks() ?? []) {
    track.stop();
    track.dispatchEvent(new Event("ended"));
  }
  await waitToSay(component, ENGLISH_RECORDING.missing);
  expect(timer(component)).toBeUndefined();
  const askAgain = component.shadowRoot?.querySelector("button");
  askAgain?.click();
  await waitToSay(component, preparing);
  expect(reported).toEqual([]);
  item.remove();
});

/** player/rendering#Nothing recorded */
test.each<[string, (recorder: MediaRecorder) => void]>([
  [
    "cannot start",
    () => {
      throw new DOMException("There was an error.", "NotSupportedError");
    },
  ],
  [
    "stops as it starts",
    (recorder) => {
      recorder.start();
      recorder.stop();
    },
  ],
])(
  "a recorder that %s gives no answer: the interaction says that nothing was recorded, and records once asked again",
  async (_, start) => {
    const failing = vi
      .spyOn(MediaRecorder.prototype, "start")
      .mockImplementationOnce(function (this: MediaRecorder) {
        start(this);
      });
    onTestFinished(() => failing.mockRestore());
    const { item, component, reported } = await placeRecording({
      preparation: 0,
      response: 45,
    });
    const heard = await waitToSay(component, ENGLISH_RECORDING.empty);
    expect(heard).not.toContain(ENGLISH_RECORDING.recorded);
    expect(timer(component)).toBeUndefined();
    expect(item.isRecording).toBe(false);
    component.shadowRoot?.querySelector("button")?.click();
    await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
    expect(reported.filter(({ state }) => state === "recorded")).toEqual([]);
    item.remove();
  },
);

/** player/rendering#Nothing recorded */
test.each<[string, () => { mockRestore: () => void }]>([
  [
    "for which the browser makes no recorder",
    () =>
      vi.spyOn(globalThis, "MediaRecorder").mockImplementationOnce(function () {
        throw new DOMException("There was an error.", "NotSupportedError");
      }),
  ],
  [
    "whose bytes cannot be read",
    () =>
      vi
        .spyOn(Blob.prototype, "arrayBuffer")
        .mockRejectedValueOnce(
          new DOMException("There was an error.", "NotReadableError"),
        ),
  ],
])(
  "a recording %s gives no answer and holds the item no longer: the interaction says that nothing was recorded",
  async (_, fail) => {
    const { item, component, reported } = await placeRecording({
      preparation: 1,
      response: 2,
    });
    const failing = fail();
    onTestFinished(() => {
      failing.mockRestore();
    });
    await waitToSay(component, ENGLISH_RECORDING.empty);
    expect(item.isRecording).toBe(false);
    await item.endRecording();
    expect(reported.filter(({ state }) => state === "recorded")).toEqual([]);
    item.remove();
  },
);

/** player/rendering#Test ended as the recording starts */
test("ended by its host before anything is recorded, the interaction gives no empty recording, and starts no other until it is asked", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
  });
  await nextEvent(item, ResponseChangedEvent.type);
  await item.endRecording();
  await waitToSay(component, ENGLISH_RECORDING.empty);
  component.shadowRoot?.querySelector("button")?.click();
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  await expect
    .poll(() => reported.map(({ state }) => state))
    .toEqual(["recording", "recording"]);
  item.remove();
});

/** player/rendering#Break as the recording starts */
test("taken from the page by a break as its host ends the recording, before anything is recorded, the interaction starts again once it is back", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 1,
    response: 45,
  });
  await nextEvent(item, ResponseChangedEvent.type);
  const ended = item.endRecording();
  item.remove();
  await ended;
  document.body.append(item);
  await waitToSay(component, ENGLISH_RECORDING.preparing(1, 45));
  expect(reported.map(({ state }) => state)).toEqual(["recording"]);
  item.remove();
});

/** player/rendering#Attempt suspended as the recording starts */
test("suspended before anything is recorded, the interaction gives no empty recording, and starts again with the preparation once the attempt resumes", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 1,
    response: 45,
  });
  await nextEvent(item, ResponseChangedEvent.type);
  item.readOnly = true;
  await nextEvent(item, ResponseKeptEvent.type);
  await waitToSay(component, ENGLISH_RECORDING.unrecorded);
  item.readOnly = false;
  await waitToSay(component, ENGLISH_RECORDING.preparing(1, 45));
  await waitToSay(component, "Recording. Speak now, for up to 45 seconds.");
  expect(
    component.shadowRoot?.querySelector(".notice")?.textContent.trim(),
  ).toBe(ENGLISH_RECORDING.lost);
  await expect
    .poll(() => reported.map(({ state }) => state))
    .toEqual(["recording", "recording"]);
  item.remove();
});

test("the interaction is a group named by its prompt", async () => {
  const { item } = await placeRecording({ preparation: 20 });
  expect(await accessibleNodes()).toContainEqual(
    expect.objectContaining({ role: "group", name: "Describe your town." }),
  );
  item.remove();
});

/** player/rendering#Item left during the preparation */
test("left during the preparation, the interaction reports nothing, and shown again it counts the whole preparation down again", async () => {
  const first = await placeRecording({ preparation: 20, response: 40 });
  await waitToSay(first.component, ENGLISH_RECORDING.preparing(20, 40));
  await first.component.complete();
  first.item.remove();
  expect(first.reported).toEqual([]);
  const again = await placeRecording({ preparation: 20, response: 40 });
  await waitToSay(again.component, ENGLISH_RECORDING.preparing(20, 40));
  expect(timer(again.component)).toMatch(/^Preparation left 0:(20|19)$/);
  again.item.remove();
});

/** player/rendering#Attempt suspended during the preparation */
test("suspended during the preparation, the interaction reports nothing, and resumed it counts the whole preparation down again", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 20,
    response: 40,
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  item.readOnly = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(timer(component)).toBeUndefined();
  item.readOnly = false;
  await item.updateComplete;
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  expect(timer(component)).toMatch(/^Preparation left 0:(20|19)$/);
  expect(reported).toEqual([]);
  item.remove();
});

test("taken out of the page for a break just as the attempt resumes, the interaction counts the preparation down once it is back", async () => {
  const { item, component } = await placeRecording({
    preparation: 20,
    response: 40,
  });
  const preparing = ENGLISH_RECORDING.preparing(20, 40);
  await waitToSay(component, preparing);
  item.readOnly = true;
  await waitToSay(component, "No answer was recorded.");
  item.readOnly = false;
  // Until it is drawn again, and before it asks for the microphone.
  while (component.readOnly || component.isUpdatePending) {
    await Promise.resolve();
  }
  item.remove();
  await item.updateComplete;
  document.body.append(item);
  await waitToSay(component, preparing);
});

/** player/rendering#Attempt suspended while recording */
test("suspended while it records, the interaction reports what it recorded, and lets the candidate answer again in its place once the attempt resumes", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 1,
    response: 2,
  });
  let isTold = false;
  item.addEventListener(ResponseDelayedEvent.type, () => {
    isTold = true;
  });
  await waitToSay(component, ENGLISH_RECORDING.recording(2));
  await expect.poll(() => isTold).toBe(true);
  await expect.poll(() => item.isRecording).toBe(true);
  await new Promise((resolve) => setTimeout(resolve, 500));
  item.readOnly = true;
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(await buttons()).toEqual([]);
  item.readOnly = false;
  await waitToSay(component, ENGLISH_RECORDING.cut);
  expect(reported.map(({ state }) => state)).toEqual([
    "recording",
    expect.stringMatching(CUT),
  ]);
  expect(
    (reported[1]?.value as { base: { file: { mime: string } } }).base.file.mime,
  ).toMatch(/^audio\//);
  await press(component, ENGLISH_RECORDING.answerAgain);
  await waitToSay(component, ENGLISH_RECORDING.preparing(1, 2));
  // Until another is recorded, the response holds the first.
  await waitToSay(component, ENGLISH_RECORDING.recording(2));
  expect(reported).toHaveLength(2);
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(await buttons()).toEqual([]);
  expect(reported.map(({ state }) => state)).toEqual([
    "recording",
    expect.stringMatching(CUT),
    "recorded",
  ]);
  item.remove();
});

/** player/rendering#Another answer suspended before it is recorded */
test("another answer that is suspended before it is recorded leaves the first as it is, which may be replaced once the attempt resumes", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 20,
    response: 40,
    responses: {
      RESPONSE: {
        base: {
          file: { name: "answer.webm", mime: "audio/webm", data: "AAAA" },
        },
      },
    },
    states: { RESPONSE: "cut" },
  });
  await waitToSay(component, ENGLISH_RECORDING.cut);
  await press(component, ENGLISH_RECORDING.answerAgain);
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  item.readOnly = true;
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  item.readOnly = false;
  await waitToSay(component, ENGLISH_RECORDING.cut);
  expect(await buttons()).toEqual([ENGLISH_RECORDING.answerAgain]);
  expect(reported).toEqual([]);
  item.remove();
});

/** player/rendering#Break while the microphone is asked for */
test("taken from the page by a break while the browser asks for the microphone, the interaction asks again once it is back, and frees one allowed too late", async () => {
  const microphone = new AudioContext().createMediaStreamDestination().stream;
  let allow: (stream: MediaStream) => void = () => undefined;
  const allowed = new Promise<MediaStream>((resolve) => {
    allow = resolve;
  });
  // As one that waits for the candidate.
  const asked = vi
    .spyOn(navigator.mediaDevices, "getUserMedia")
    .mockReturnValue(allowed);
  onTestFinished(() => asked.mockRestore());
  const { item, component } = await placeRecording({
    preparation: 20,
    response: 40,
  });
  await expect.poll(() => asked.mock.calls.length).toBeGreaterThan(0);
  item.remove();
  asked.mockRestore();
  document.body.append(item);
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  allow(microphone);
  await expect
    .poll(() => microphone.getTracks().map(({ readyState }) => readyState))
    .toEqual(["ended"]);
  item.remove();
});

/** player/rendering#Break during the preparation */
test("taken from the page by a break during the preparation, the interaction counts the whole preparation down again once it is back", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 20,
    response: 40,
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  await expect
    .poll(() => timer(component), { timeout: PHASE_MILLISECONDS })
    .toMatch(/^Preparation left 0:1[0-8]$/);
  expect(item.isRecording).toBe(false);
  item.remove();
  document.body.append(item);
  await expect
    .poll(() => timer(component))
    .toMatch(/^Preparation left 0:(20|19)$/);
  expect(reported).toEqual([]);
  item.remove();
});

test("asked to end the recording, the item reports what was recorded before it resolves", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 40,
  });
  await waitToSay(component, "Recording. Speak now, for up to 40 seconds.");
  await recordASecond(component);
  await expect.poll(() => item.isRecording).toBe(true);
  await item.endRecording();
  expect(item.isRecording).toBe(false);
  expect(reported.at(-1)?.state).toBe("recorded");
  expect(said(component)).toBe("The answer is recorded.");
  item.remove();
});

/** player/rendering#Page reloaded while recording */
test("shown again with the state of a recording that was not saved, the interaction announces that the recording was lost before it asks for the microphone, and starts again with the preparation", async () => {
  // What the first status of the interaction holds, as it changes, and once
  // the browser is asked.
  const announced: (string | undefined)[] = [];
  const look = () => {
    const shown = document.querySelector("provatia-item");
    const status =
      shown?.renderRoot === undefined
        ? undefined
        : bodyRoot(shown)
            .querySelector("provatia-recording-interaction")
            ?.shadowRoot?.querySelector('[role="status"]')
            ?.textContent.trim();
    if (announced.at(-1) !== status) {
      announced.push(status);
    }
  };
  const looking = setInterval(look, 5);
  const { mediaDevices } = navigator;
  const ask = mediaDevices.getUserMedia.bind(mediaDevices);
  const asked = vi
    .spyOn(mediaDevices, "getUserMedia")
    .mockImplementation((constraints) => {
      look();
      announced.push("asked");
      return ask(constraints);
    });
  onTestFinished(() => {
    clearInterval(looking);
    asked.mockRestore();
  });
  const { component, item } = await placeRecording({
    preparation: 20,
    response: 40,
    states: { RESPONSE: "recording" },
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  expect(announced.slice(announced.indexOf(""))).toEqual([
    "",
    "Your earlier recording was not saved, so you record again.",
    "asked",
    "Your earlier recording was not saved, so you record again.",
  ]);
  item.remove();
});

/**
 * player/rendering#Interaction of the content asking for the microphone
 * player/portable-custom-interactions#Microphone asked for in the sandbox
 * platform/candidate-interface#Microphone limited by the pages
 */
test("a portable custom interaction of the content that asks for a microphone the candidate allowed is refused", async () => {
  const item = placePortableItem(
    portableItemMarkup("forbidden"),
    portableInteraction("forbidden", { properties: { microphone: "asked" } }),
  );
  const { state } = await nextEvent<ResponseChangedEvent>(
    item,
    ResponseChangedEvent.type,
  );
  const outcomes = JSON.parse(state ?? "{}") as Record<
    string,
    { outcome: string }
  >;
  expect(outcomes["microphone"]?.outcome).toBe("failed");
});

/**
 * player/rendering#Module the content names for the recording interaction
 * player/rendering#Second spoken question on an iPhone
 */
test("the recording interaction loads nothing of the module the content names for it, and shows no frame, as the page asks for the microphone", async () => {
  const before = (await commands.recordedRequests()).length;
  const { item, component } = await placeRecording({ isModuleNamed: true });
  expect(component.shadowRoot?.querySelector("iframe")).toBeNull();
  expect(
    bodyRoot(item).querySelector("provatia-portable-custom-interaction"),
  ).toBeNull();
  expect((await commands.recordedRequests()).slice(before)).toEqual([]);
  item.remove();
});
