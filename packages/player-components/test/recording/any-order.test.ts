/**
 * The recording interaction where the loading of its words, suspensions of
 * the attempt, and breaks come in any order.
 */
import * as fc from "fast-check";
import { beforeAll, test, vi } from "vitest";
import { commands } from "vitest/browser";

import type { ProvatiaItem } from "../../src/index.ts";
import type { RecordingStrings } from "../../src/locales/locale.ts";
import { bodyRoot, placeItem } from "../placed-item.ts";
import { recordingItem, waitToSay } from "./placed-recording.ts";

/** The words of the interaction shown, which load once a test says so. */
const words = vi.hoisted(() => ({
  loaded: Promise.withResolvers<undefined>(),
}));

vi.mock(
  import("../../src/locales/recording-english.ts"),
  async (importOriginal) => {
    const { ENGLISH_RECORDING } = await importOriginal();
    return {
      // Read, and awaited, anew by each interaction.
      get ENGLISH_RECORDING() {
        return words.loaded.promise.then(
          () => ENGLISH_RECORDING,
        ) as unknown as RecordingStrings;
      },
    };
  },
);

beforeAll(async () => {
  await commands.standIn();
});

/** The recording interaction of `item`, which its words are not awaited for. */
function drawn(item: ProvatiaItem) {
  const component = bodyRoot(item).querySelector(
    "provatia-recording-interaction",
  );
  if (component?.hasUpdated !== true) {
    throw new Error("the interaction is not drawn yet");
  }
  return component;
}

/** What happens to the interaction, and the turns that pass after it. */
const step = fc.record({
  event: fc.constantFrom("load", "suspend or resume", "leave or return"),
  /** Microtasks, among which it is drawn and asks for the microphone. */
  turns: fc.nat({ max: 40 }),
  /** Whether the browser answers a request for the microphone meanwhile. */
  isLong: fc.boolean(),
});

/** player/rendering#Attempt suspended before the preparation */
test("in whatever order its words load, the attempt is suspended and resumes, and breaks begin and end, the interaction prepares the answer while it can be given", async () => {
  await fc.assert(
    fc.property(
      fc.array(step, { minLength: 1, maxLength: 8 }),
      fc.boolean(),
      async (steps, isSuspended) => {
        words.loaded = Promise.withResolvers();
        const item = placeItem(recordingItem(20, 40));
        const component = await vi.waitFor(() => drawn(item));
        try {
          for (const { event, turns, isLong } of steps) {
            if (event === "load") {
              words.loaded.resolve(undefined);
            } else if (event === "suspend or resume") {
              item.readOnly = !item.readOnly;
            } else if (item.isConnected) {
              item.remove();
            } else {
              document.body.append(item);
            }
            for (let turn = 0; turn < turns; turn += 1) {
              await Promise.resolve();
            }
            if (isLong) {
              await new Promise((resolve) => setTimeout(resolve, 30));
            }
          }
          words.loaded.resolve(undefined);
          item.readOnly = isSuspended;
          if (!item.isConnected) {
            document.body.append(item);
          }
          await waitToSay(
            component,
            isSuspended
              ? "No answer was recorded."
              : "Prepare your answer. Recording starts in 20 seconds, with a short tone. Then speak for up to 40 seconds.",
          );
        } finally {
          item.remove();
        }
      },
    ),
    { numRuns: 60, endOnFailure: true },
  );
});
