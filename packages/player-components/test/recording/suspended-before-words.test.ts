/**
 * The recording interaction where the attempt is suspended before its words
 * have loaded, as on a slow connection.
 */
import { beforeAll, test, vi } from "vitest";
import { commands } from "vitest/browser";

import type { ProvatiaItem } from "../../src/index.ts";
import { bodyRoot, placeItem } from "../placed-item.ts";
import { recordingItem, waitToSay } from "./placed-recording.ts";

const words = vi.hoisted(() => {
  let load: () => void = () => undefined;
  const loaded = new Promise<void>((resolve) => {
    load = resolve;
  });
  return { load, loaded };
});

vi.mock(
  import("../../src/locales/recording-english.ts"),
  async (importOriginal) => {
    await words.loaded;
    return importOriginal();
  },
);

beforeAll(async () => {
  await commands.standIn();
});

/** The recording interaction of `item`, once drawn with `readOnly`. */
function drawn(item: ProvatiaItem, readOnly: boolean) {
  return vi.waitFor(() => {
    const component = bodyRoot(item).querySelector(
      "provatia-recording-interaction",
    );
    if (component?.hasUpdated !== true || component.readOnly !== readOnly) {
      throw new Error("the interaction is not drawn yet");
    }
    return component;
  });
}

/** player/rendering#Attempt suspended before the preparation */
test("suspended before its words have loaded, the interaction counts the preparation down once the attempt resumes, before they load or after", async () => {
  const short = placeItem(recordingItem(20, 40));
  short.readOnly = true;
  await drawn(short, true);
  short.readOnly = false;
  const long = placeItem(recordingItem(20, 40));
  await drawn(long, false);
  long.readOnly = true;

  const resumed = await drawn(short, false);
  const suspended = await drawn(long, true);
  words.load();
  const preparing =
    "Prepare your answer. Recording starts in 20 seconds, with a short tone. Then speak for up to 40 seconds.";
  await waitToSay(resumed, preparing);
  await waitToSay(suspended, "No answer was recorded.");
  long.readOnly = false;
  await waitToSay(suspended, preparing);
});
