/**
 * The recording interaction of a question whose media the page has still to
 * load the code of, as on a slow connection.
 */
import { beforeAll, expect, test, vi } from "vitest";
import { commands } from "vitest/browser";

import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import { bodyRoot, placeItem } from "../placed-item.ts";
import { recordingItem, said, waitToSay } from "./placed-recording.ts";

const code = vi.hoisted(() => {
  let load: () => void = () => undefined;
  const loaded = new Promise<void>((resolve) => {
    load = resolve;
  });
  return { load, loaded };
});

vi.mock(import("../../src/content/media-start.ts"), async (importOriginal) => {
  await code.loaded;
  return importOriginal();
});
vi.mock(
  import("../../src/content/volume-control.ts"),
  async (importOriginal) => {
    await code.loaded;
    return importOriginal();
  },
);
vi.mock(
  import("../../src/interactions/media-interaction.ts"),
  async (importOriginal) => {
    await code.loaded;
    return importOriginal();
  },
);

beforeAll(async () => {
  await commands.standIn();
});

/** The recording interaction of an item that shows `heard` before it. */
function placeAfter(heard: string) {
  const item = placeItem(recordingItem(20, 40, heard));
  return vi.waitFor(() => {
    const component = bodyRoot(item).querySelector(
      "provatia-recording-interaction",
    );
    if (component?.hasUpdated !== true) {
      throw new Error("the interaction is not drawn yet");
    }
    return component;
  });
}

/** player/rendering#Question whose media loads late */
test("the preparation waits for media that starts by itself while the code of it still loads, and for no other", async () => {
  const placed = [];
  for (const heard of [
    '<audio src="/question.wav" autoplay="true"/>',
    '<audio src="/question.wav" autoplay="true" controls="true"/>',
    '<qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="1"><audio src="/question.wav"/></qti-media-interaction>',
  ]) {
    const component = await placeAfter(heard);
    await waitToSay(component, ENGLISH_RECORDING.listening);
    placed.push(component);
  }
  await waitToSay(
    await placeAfter('<audio src="/question.wav" controls="true"/>'),
    ENGLISH_RECORDING.preparing(20, 40),
  );
  expect(placed.map(said)).toEqual(
    placed.map(() => ENGLISH_RECORDING.listening),
  );
  code.load();
});
