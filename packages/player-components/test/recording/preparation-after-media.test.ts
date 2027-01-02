/**
 * The recording interaction of an item whose media interaction starts a
 * recording by itself, as one that asks the question.
 */
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import type { ProvatiaItem } from "../../src/index.ts";
import { bodyRoot } from "../placed-item.ts";
import { playControl, recordingOf } from "../placed-recorded.ts";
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

const PREPARING = ENGLISH_RECORDING.preparing(20, 40);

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

/** player/rendering#Spoken question without a preparation */
test("without a preparation, the interaction says before the microphone and before the media that there is no time to prepare, and records at once", async () => {
  const { item, component, audio } = await placeAfterMedia('max-plays="1"', {
    preparation: 0,
    response: 5,
  });
  const heard = await waitToSay(
    component,
    ENGLISH_RECORDING.listeningUnprepared(5),
  );
  await play(audio, 1);
  await waitToSay(component, ENGLISH_RECORDING.recording(5), heard);
  expect(heard).toEqual([
    "Your answer is recorded with the microphone. There is no time to prepare: be ready to speak after the short tone, for up to 5 seconds, then allow the microphone when the browser asks.",
    "Listen first. There is no time to prepare: speak after the short tone at its end, for up to 5 seconds.",
    "Recording. Speak now, for up to 5 seconds.",
  ]);
  item.remove();
});

/** player/rendering#Question for the microphone over a recording */
test("media that starts by itself waits until the browser has answered for the microphone, however it does", async () => {
  const autoplay = '<audio src="/question.wav" autoplay="true"/>';
  const interaction =
    '<qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="1"><audio src="/question.wav"/></qti-media-interaction>';
  for (const heard of [autoplay, interaction]) {
    for (const isGranted of [true, false]) {
      let answer: () => void = () => undefined;
      const answered = new Promise<void>((resolve) => (answer = resolve));
      const ask = navigator.mediaDevices.getUserMedia.bind(
        navigator.mediaDevices,
      );
      const asked = vi
        .spyOn(navigator.mediaDevices, "getUserMedia")
        .mockImplementation(async (constraints) => {
          await answered;
          if (!isGranted) {
            throw new DOMException("", "NotAllowedError");
          }
          return ask(constraints);
        });
      onTestFinished(() => asked.mockRestore());
      const { item, component } = await placeRecording({
        preparation: 20,
        response: 40,
        heard,
      });
      await expect.poll(() => asked.mock.calls.length).toBe(1);
      // Pressed in, the page may start media by itself.
      await userEvent.click(item);
      const audio = bodyRoot(item).querySelector("audio");
      if (audio === null) {
        throw new Error("the item shows no audio");
      }
      audio.src = silence(1);
      const stood = () => [audio.paused, audio.currentTime];
      await expect.poll(stood).toEqual([true, 0]);
      // Longer than it takes to begin.
      await new Promise((resolve) => setTimeout(resolve, 300));
      expect(stood()).toEqual([true, 0]);

      answer();
      await expect.poll(() => audio.currentTime).toBeGreaterThan(0);
      await waitToSay(
        component,
        isGranted ? PREPARING : ENGLISH_RECORDING.refused,
      );
      item.remove();
      asked.mockRestore();
    }
  }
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

/** The audio of the text that asks the question, with further `attributes`. */
const textAudio = (attributes = "") =>
  `<audio src="/question.wav" autoplay="true" ${attributes}/>`;

/** The places of a question's text for an audio that asks it. */
const TEXT_PLACES: readonly (readonly [string, Recording])[] = [
  ["the body", { heard: textAudio() }],
  [
    "the body, with the browser's controls",
    { heard: textAudio('controls="true"') },
  ],
  ["a passage of the test", { stimulus: textAudio() }],
];

/** Plays the audio that `item` shows, of `seconds`, as the browser does. */
async function hearText(item: ProvatiaItem, seconds: number) {
  await userEvent.click(item);
  const audio = await recordingOf(item);
  audio.src = silence(seconds);
  return audio;
}

/** player/rendering#Question asked in the text */
test.for(TEXT_PLACES)(
  "the preparation starts once an audio in %s has been heard",
  async ([, shown]) => {
    const { item, component } = await placeRecording({
      preparation: 20,
      response: 40,
      ...shown,
    });
    await waitToSay(component, ENGLISH_RECORDING.listening);
    const audio = await hearText(item, 1.5);
    await audio.play();
    await expect.poll(() => audio.currentTime).toBeGreaterThan(0.5);
    expect(said(component)).toBe(ENGLISH_RECORDING.listening);
    await waitToSay(component, PREPARING);
    expect(audio.ended).toBe(true);
    item.remove();
  },
);

/** player/rendering#Question asked in the text */
test("an audio of the text that repeats itself holds the preparation until it has been heard once", async () => {
  const { item, component } = await placeRecording({
    preparation: 20,
    response: 40,
    heard: textAudio('controls="true" loop="true"'),
  });
  await waitToSay(component, ENGLISH_RECORDING.listening);
  const audio = await hearText(item, 1.5);
  await audio.play();
  await expect.poll(() => audio.currentTime).toBeGreaterThan(1);
  expect(said(component)).toBe(ENGLISH_RECORDING.listening);
  await waitToSay(component, PREPARING);
  expect(audio.paused).toBe(false);
  item.remove();
});

/** player/rendering#Question that waits for a screen reader */
test.for(TEXT_PLACES)(
  "with a screen reader, nothing begins until the candidate has played the audio in %s",
  async ([, shown]) => {
    hurryClock();
    const { item, component } = await placeRecording({
      preparation: 20,
      response: 40,
      names: ["spoken"],
      ...shown,
    });
    await waitToSay(component, ENGLISH_RECORDING.playFirst);
    // 30 seconds of the clock that the interaction reads.
    await new Promise((resolve) => setTimeout(resolve, 3000));
    const audio = await hearText(item, 1);
    expect([said(component), audio.paused]).toEqual([
      ENGLISH_RECORDING.playFirst,
      true,
    ]);
    const control = playControl(item);
    if (control === undefined) {
      await audio.play();
    } else {
      await userEvent.click(control);
    }
    await waitToSay(component, PREPARING);
    expect(audio.ended).toBe(true);
    item.remove();
  },
);

/** player/rendering#Question that the candidate may play */
test("the preparation waits for no audio that does not start by itself", async () => {
  const { item, component } = await placeRecording({
    preparation: 20,
    response: 40,
    heard: '<audio src="/question.wav" controls="true"/>',
  });
  const heard = await waitToSay(component, PREPARING);
  expect(heard).not.toContain(ENGLISH_RECORDING.listening);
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

/** player/rendering#Question that waits for a screen reader */
test.for([
  [20, ENGLISH_RECORDING.playFirst, PREPARING],
  [
    0,
    ENGLISH_RECORDING.playFirstUnprepared(40),
    ENGLISH_RECORDING.recording(40),
  ],
] as const)(
  "with a screen reader and %i seconds to prepare, nothing begins until the candidate has played the media, however long that takes",
  async ([preparation, words, next]) => {
    hurryClock();
    const { item, component, audio, plays } = await placeAfterMedia(
      'max-plays="1"',
      { names: ["spoken"], preparation },
    );
    const heard = await waitToSay(component, words);
    // 30 seconds of the clock that the interaction reads.
    await new Promise((resolve) => setTimeout(resolve, 3000));
    expect([said(component), audio.paused]).toEqual([words, true]);
    await play(audio, 1);
    await waitToSay(component, next, heard);
    expect(plays.ended).toBe(1);
    // Nothing is said over the recording.
    expect(heard.slice(heard.indexOf(words))).toEqual([words, next]);
    item.remove();
  },
);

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
  const asked = vi.spyOn(navigator.mediaDevices, "getUserMedia");
  onTestFinished(() => asked.mockRestore());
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
