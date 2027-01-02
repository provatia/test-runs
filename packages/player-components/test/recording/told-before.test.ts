/**
 * What a screen reader is given before an answer is recorded, for a candidate
 * who starts recordings themselves, and that it is given nothing into one.
 */
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import type { ProvatiaItem } from "../../src/index.ts";
import { isSounding } from "../../src/shell/sounding.ts";
import { playControl, recordingOf, SCREEN_READER } from "../placed-recorded.ts";
import { silence } from "../silence.ts";
import {
  placeRecording,
  press,
  said,
  timer,
  told,
  waitToSay,
} from "./placed-recording.ts";

beforeAll(async () => {
  await commands.standIn();
});

/** The element that has the focus, in whatever shadow root. */
function focusedNow(): Element | null {
  let focused = document.activeElement;
  while (focused?.shadowRoot?.activeElement) {
    focused = focused.shadowRoot.activeElement;
  }
  return focused;
}

/**
 * What a screen reader is given from now until `component` says that the answer
 * is recorded: of its phases, and where the focus is, with its state.
 */
async function heardUntilRecorded(component: Element) {
  const phases = new Set<string>();
  const focuses = new Set<string>();
  await expect
    .poll(
      () => {
        if (said(component) === ENGLISH_RECORDING.recorded) {
          return true;
        }
        const focused = focusedNow();
        phases.add(told(component.shadowRoot?.querySelector(".phase")));
        focuses.add(
          [
            focused?.localName,
            told(focused),
            focused?.getAttribute("aria-disabled"),
          ]
            .filter(Boolean)
            .join(" "),
        );
        return false;
      },
      { interval: 20, timeout: 12_000 },
    )
    .toBe(true);
  return { phases: [...phases], focuses: [...focuses] };
}

/**
 * player/rendering#No time to prepare, with a screen reader
 * player/rendering#Short preparation with a screen reader
 */
test.for([
  [0, ENGLISH_RECORDING.ready(2), ENGLISH_RECORDING.begin],
  [3, ENGLISH_RECORDING.readyToPrepare(3, 2), ENGLISH_RECORDING.prepare],
] as const)(
  "with a screen reader and %i seconds to prepare, everything is told before the candidate begins, and nothing from then on until the answer is recorded",
  async ([preparation, words, control]) => {
    const { item, component, reported } = await placeRecording({
      preparation,
      response: 2,
      names: SCREEN_READER,
    });
    await waitToSay(component, words);
    expect(told(component.shadowRoot?.querySelector(".phase"))).toBe(words);
    await new Promise((resolve) => setTimeout(resolve, 1000));
    expect([reported, timer(component), isSounding(document)]).toEqual([
      [],
      undefined,
      false,
    ]);
    await press(component, control);
    await expect.poll(() => isSounding(document)).toBe(true);
    await expect.poll(() => said(component)).not.toBe(words);
    expect(await heardUntilRecorded(component)).toEqual({
      phases: [""],
      focuses: ["p"],
    });
    expect(told(component.shadowRoot?.querySelector(".phase"))).toBe(
      ENGLISH_RECORDING.recorded,
    );
    item.remove();
  },
);

/** player/rendering#Press as the preparation ends */
test("two presses in quick succession start the preparation, and do not end it", async () => {
  const { item, component } = await placeRecording({
    preparation: 10,
    response: 2,
    names: SCREEN_READER,
    attributes: ' data-begin-early="true"',
  });
  await waitToSay(component, ENGLISH_RECORDING.readyToPrepare(10, 2));
  component.shadowRoot?.querySelector("button")?.click();
  await waitToSay(component, ENGLISH_RECORDING.preparing(10, 2));
  component.shadowRoot?.querySelector("button")?.click();
  await new Promise((resolve) => setTimeout(resolve, 600));
  expect(said(component)).toBe(ENGLISH_RECORDING.preparing(10, 2));
  item.remove();
});

const mediaInteraction = (controls: string) =>
  `<qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="1" data-qti-media-player-controls="${controls}"><audio src="/question.wav"/></qti-media-interaction>`;

/** Plays by its control what `item` asks with, which is heard for a second. */
async function playQuestion(item: ProvatiaItem) {
  await userEvent.click(item);
  (await recordingOf(item)).src = silence(1);
  await expect.poll(() => playControl(item)).toBeDefined();
  playControl(item)?.focus();
  await userEvent.keyboard("{Enter}");
}

/**
 * player/rendering#Media that ends before an answer
 * player/rendering#Short preparation after a recording that waits
 */
test.for([
  ["the text", '<audio src="/question.wav" autoplay="true"/>', "span"],
  ["an interaction", mediaInteraction("play"), "button Pause"],
  [
    "an interaction that offers no pause",
    mediaInteraction("none"),
    "button Play",
  ],
] as const)(
  "with a screen reader, the audio of %s ends without a word where the focus is, as the answer is recorded after it",
  async ([, heard, focus]) => {
    for (const preparation of [0, 1]) {
      const { item, component } = await placeRecording({
        preparation,
        response: 2,
        names: SCREEN_READER,
        heard,
      });
      const words =
        preparation === 0
          ? ENGLISH_RECORDING.playFirstUnprepared(2)
          : ENGLISH_RECORDING.playFirstBriefly(1, 2);
      await waitToSay(component, words);
      await playQuestion(item);
      await expect.poll(() => said(component)).not.toBe(words);
      expect(await heardUntilRecorded(component)).toEqual({
        phases: [""],
        focuses: [focus],
      });
      item.remove();
    }
  },
);

/** player/shell#More time before a spoken answer */
test("a preparation of 20 seconds is told as it starts, and lets nothing else be said from 15 seconds before the recording", async () => {
  const now = performance.now.bind(performance);
  const clock = vi
    .spyOn(performance, "now")
    .mockImplementation(() => now() * 4);
  onTestFinished(() => clock.mockRestore());
  const { item, component } = await placeRecording({
    preparation: 20,
    response: 5,
    names: SCREEN_READER,
  });
  const words = ENGLISH_RECORDING.preparing(20, 5);
  await waitToSay(component, words);
  expect(told(component.shadowRoot?.querySelector(".phase"))).toBe(words);
  expect(isSounding(document)).toBe(false);
  await expect.poll(() => isSounding(document)).toBe(true);
  expect(timer(component)).toMatch(/^Preparation left 0:1[45]$/);
  item.remove();
});
