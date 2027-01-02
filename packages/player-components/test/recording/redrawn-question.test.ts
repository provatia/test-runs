/**
 * The recording interaction of a question that a submission leaves open, and
 * that is drawn anew with a hint.
 */
import type { ItemKey } from "@provatia/kernel-client";
import { beforeAll, expect, test, vi } from "vitest";
import { commands } from "vitest/browser";

import type { ProvatiaItem } from "../../src/index.ts";
import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import { bodyRoot } from "../placed-item.ts";
import {
  PHASE_MILLISECONDS,
  placeRecording,
  recordASecond,
  said,
  timer,
  waitToSay,
} from "./placed-recording.ts";

beforeAll(async () => {
  await commands.standIn();
});

/** The recording interactions that `item` shows. */
const recordingsIn = (item: ProvatiaItem) => [
  ...bodyRoot(item).querySelectorAll("provatia-recording-interaction"),
];

/** Has `item` show the same question with the hint `words`. */
async function hint(item: ProvatiaItem, words: string) {
  item.markup = item.markup?.replace(
    /<qti-item-body>(<p>.*?<\/p>)?/,
    `<qti-item-body><p>${words}</p>`,
  );
  await item.updateComplete;
  await expect
    .poll(() => bodyRoot(item).querySelector("p")?.textContent)
    .toBe(words);
}

/** player/rendering#Hint while an answer is recorded */
test("an answer that is being recorded as a hint is asked for twice is recorded on, and given whole", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 40,
    itemKey: "I1" as ItemKey,
  });
  const asked = vi.spyOn(navigator.mediaDevices, "getUserMedia");
  const words = ENGLISH_RECORDING.recording(40);
  await waitToSay(component, words);
  for (const given of ["Say where it lies.", "Say who lives there."]) {
    await recordASecond(component);
    await hint(item, given);
    expect(recordingsIn(item)).toEqual([component]);
    expect(said(component)).toBe(words);
  }
  await recordASecond(component);
  expect(item.isRecording).toBe(true);
  expect(reported.map(({ state }) => state)).toEqual(["recording"]);

  await item.endRecording();
  expect(reported.map(({ state }) => state)).toEqual(["recording", "recorded"]);
  expect(said(component)).toBe(ENGLISH_RECORDING.recorded);
  await hint(item, "Thank you.");
  expect(recordingsIn(item)).toEqual([component]);
  expect(said(component)).toBe(ENGLISH_RECORDING.recorded);
  expect(asked).not.toHaveBeenCalled();
  asked.mockRestore();
  item.remove();
});

/** player/rendering#Hint during the preparation */
test("the preparation counts on as a hint is shown", async () => {
  const { item, component } = await placeRecording({
    preparation: 20,
    response: 40,
    itemKey: "I1" as ItemKey,
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(20, 40));
  const atStart = timer(component);
  await expect
    .poll(() => timer(component), { timeout: PHASE_MILLISECONDS })
    .not.toBe(atStart);
  const reached = timer(component);
  await hint(item, "Say where it lies.");
  expect(recordingsIn(item)).toEqual([component]);
  expect(timer(component)).not.toBe(atStart);
  await expect
    .poll(() => timer(component), { timeout: PHASE_MILLISECONDS })
    .not.toBe(reached);
  item.remove();
});

/** player/rendering#Item left while recording */
test("the item ends a recording that it is asked to end, also while it is about to show something else", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 40,
    itemKey: "I1" as ItemKey,
  });
  await waitToSay(component, ENGLISH_RECORDING.recording(40));
  await recordASecond(component);
  item.highlights = [];
  expect(item.isUpdatePending).toBe(true);
  await item.endRecording();
  expect(reported.at(-1)?.state).toBe("recorded");
  item.remove();
});

/** player/rendering#Item left while recording */
test("the next question, which asks for the same answer, has the recording end and given", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 40,
    itemKey: "I1" as ItemKey,
  });
  await waitToSay(component, ENGLISH_RECORDING.recording(40));
  await recordASecond(component);
  item.itemKey = "I2" as ItemKey;
  await expect.poll(() => recordingsIn(item)[0]).not.toBe(component);
  expect(reported.map(({ state }) => state).slice(0, 2)).toEqual([
    "recording",
    "recorded",
  ]);
  item.remove();
});
