/**
 * What the recording interaction says of what begins by itself, in the window
 * of a candidate who enlarges the page to 400%.
 */
import { beforeAll, expect, onTestFinished, test } from "vitest";
import { commands, page } from "vitest/browser";

import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import {
  cutAfter,
  placeRecording,
  recordASecond,
  waitToSay,
} from "./placed-recording.ts";

beforeAll(async () => {
  await commands.standIn();
});

/** A question longer than the window, before its recording interaction. */
const LONG = "<p>A market in the morning.</p>".repeat(20);

/** Shows the page in the window of a laptop enlarged to 400%. */
async function enlarge(): Promise<void> {
  const { innerWidth, innerHeight } = window;
  await page.viewport(320, 256);
  onTestFinished(() => page.viewport(innerWidth, innerHeight));
}

/**
 * Whether the part of `component` that `selector` finds is in the window, but
 * for a part of a pixel.
 */
function isInSight(component: Element, selector: string): boolean {
  const { top, bottom } = (
    component.shadowRoot?.querySelector(selector) ?? component
  ).getBoundingClientRect();
  return top > -1 && bottom < innerHeight + 1;
}

/** player/rendering#Preparation that starts out of sight */
test.for([
  ["a preparation", 20, ENGLISH_RECORDING.preparing(20, 45)],
  ["a recording without one", 0, ENGLISH_RECORDING.recording(45)],
] as const)(
  "%s that starts by itself below the window comes into sight with the time left, and leaves the focus where it is",
  async ([, preparation, words]) => {
    await enlarge();
    const { item, component } = await placeRecording({
      preparation,
      response: 45,
      heard: LONG,
    });
    const focused = document.activeElement;
    await waitToSay(component, words);
    await expect.poll(() => isInSight(component, ".phase")).toBe(true);
    expect(isInSight(component, "[role=timer]")).toBe(true);
    expect(document.activeElement).toBe(focused);

    // Who goes back to the question is not taken from it as the seconds pass.
    scrollTo(0, 0);
    await recordASecond(component);
    expect(scrollY).toBe(0);
    item.remove();
  },
);

/** player/rendering#Answer cut short out of sight */
test("an answer that a pause has cut short comes into sight once the pause is over", async () => {
  await enlarge();
  const { item, component } = await placeRecording({
    preparation: 0,
    response: 45,
    heard: LONG,
    ...cutAfter(20),
  });
  await waitToSay(component, ENGLISH_RECORDING.cut);
  item.readOnly = true;
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  scrollTo(0, 0);
  item.readOnly = false;
  await waitToSay(component, ENGLISH_RECORDING.cut);
  await expect.poll(() => isInSight(component, ".phase")).toBe(true);
  item.remove();
});
