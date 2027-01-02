/**
 * What a recording interaction does where an answer was cut short and another
 * is recorded in its place, and where the candidate leaves as it is about to
 * record.
 */
import { beforeAll, expect, onTestFinished, test, vi } from "vitest";
import { commands } from "vitest/browser";

import { ResponseKeptEvent } from "../../src/index.ts";
import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import { isSounding } from "../../src/shell/sounding.ts";
import {
  buttons,
  cutAfter,
  placeRecording,
  press,
  recordASecond,
  said,
  timer,
  waitToSay,
} from "./placed-recording.ts";

beforeAll(async () => {
  await commands.standIn();
});

const wait = (milliseconds: number) =>
  new Promise((resolve) => setTimeout(resolve, milliseconds));

/**
 * player/rendering#Another answer cut short too
 * player/rendering#Another answer that is lost
 */
test("of two answers cut short, the longer stays, and the first stays where the second holds nothing", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
    ...cutAfter(20),
  });
  let kept = 0;
  item.addEventListener(ResponseKeptEvent.type, () => {
    kept += 1;
  });
  const answerAgain = async () => {
    await waitToSay(component, ENGLISH_RECORDING.cut);
    await press(component, ENGLISH_RECORDING.answerAgain);
    await waitToSay(component, ENGLISH_RECORDING.recording(45));
  };
  const pause = async () => {
    item.readOnly = true;
    await waitToSay(component, ENGLISH_RECORDING.recorded);
    item.readOnly = false;
  };
  await answerAgain();
  await recordASecond(component);
  await pause();
  expect(kept).toBe(1);
  expect(reported).toEqual([]);

  await answerAgain();
  // A recorder stopped as it starts hands nothing over.
  const size = vi.spyOn(Blob.prototype, "size", "get").mockReturnValue(0);
  onTestFinished(() => size.mockRestore());
  await expect.poll(() => item.isRecording && timer(component)).toBeTruthy();
  await pause();
  await waitToSay(component, ENGLISH_RECORDING.cut);
  expect(reported).toEqual([]);
  item.remove();
});

/** player/rendering#Another answer cut short too */
test("a second answer cut short after more seconds than the first takes its place", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
    ...cutAfter(0.2),
  });
  await waitToSay(component, ENGLISH_RECORDING.cut);
  await press(component, ENGLISH_RECORDING.answerAgain);
  await waitToSay(component, ENGLISH_RECORDING.recording(45));
  await recordASecond(component);
  item.readOnly = true;
  await waitToSay(component, ENGLISH_RECORDING.recorded);
  expect(reported.map(({ state }) => state)).toEqual([
    expect.stringMatching(/^cut [1-4]\.\d$/),
  ]);
  item.remove();
});

/** player/rendering#Another answer left before its end */
test.for([
  [20, []],
  [0.2, ["recorded"]],
] as const)(
  "a second answer that the candidate leaves for the next question takes the place of one of %i seconds only where it is longer",
  async ([seconds, states]) => {
    const { item, component, reported } = await placeRecording({
      preparation: 0,
      response: 45,
      ...cutAfter(seconds),
    });
    await waitToSay(component, ENGLISH_RECORDING.cut);
    await press(component, ENGLISH_RECORDING.answerAgain);
    await waitToSay(component, ENGLISH_RECORDING.recording(45));
    await recordASecond(component);
    await item.endRecording();
    expect(reported.map(({ state }) => state)).toEqual(states);
    await waitToSay(
      component,
      states.length === 0 ? ENGLISH_RECORDING.cut : ENGLISH_RECORDING.recorded,
    );
    item.remove();
  },
);

/** player/rendering#Another answer that is lost */
test("a second answer in which the microphone gave nothing leaves the first, and says that it is still recorded", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
    ...cutAfter(20),
  });
  await waitToSay(component, ENGLISH_RECORDING.cut);
  const start = vi
    .spyOn(MediaRecorder.prototype, "start")
    .mockImplementation(() => {
      throw new DOMException("", "NotSupportedError");
    });
  onTestFinished(() => start.mockRestore());
  await press(component, ENGLISH_RECORDING.answerAgain);
  await waitToSay(
    component,
    `${ENGLISH_RECORDING.empty} ${ENGLISH_RECORDING.kept}`,
  );
  expect(await buttons()).toEqual([ENGLISH_RECORDING.askAgain]);
  expect(reported).toEqual([]);
  item.remove();
});

/** player/rendering#Microphone refused for another answer */
test("where no microphone is found for a second answer, the interaction says that the first is still recorded", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
    ...cutAfter(20),
  });
  await waitToSay(component, ENGLISH_RECORDING.cut);
  const asked = vi
    .spyOn(navigator.mediaDevices, "getUserMedia")
    .mockRejectedValue(new DOMException("", "NotFoundError"));
  onTestFinished(() => asked.mockRestore());
  await press(component, ENGLISH_RECORDING.answerAgain);
  await waitToSay(
    component,
    `${ENGLISH_RECORDING.missing} ${ENGLISH_RECORDING.kept}`,
  );
  expect(reported).toEqual([]);
  item.remove();
});

/** player/rendering#Another answer before a time limit */
test("beside the control for another answer stands how long it could be before a time limit, and no control once it could not be a second", async () => {
  let left = 28;
  const { item, component } = await placeRecording({
    preparation: 12,
    response: 45,
    secondsLeft: () => left,
    ...cutAfter(20),
  });
  await waitToSay(component, ENGLISH_RECORDING.cut);
  const beside = () => component.shadowRoot?.querySelector("#again");
  expect(beside()?.textContent).toBe(ENGLISH_RECORDING.leftAgain(12));
  const control = component.shadowRoot?.querySelector("button");
  await expect
    .element(control ?? null)
    .toHaveAccessibleDescription(ENGLISH_RECORDING.leftAgain(12));
  left = 3.5;
  await expect.poll(buttons).toEqual([]);
  expect(beside()?.textContent).toBe(ENGLISH_RECORDING.leftAgain(0));
  left = Infinity;
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.answerAgain]);
  expect(beside()).toBeNull();
  item.remove();
});

/** player/rendering#Time up as the tone sounds */
test("a tone that ends with less than a second left starts no recording, and a first answer stays", async () => {
  let left = 20;
  const { item, component, reported } = await placeRecording({
    preparation: 0,
    response: 45,
    secondsLeft: () => left,
    ...cutAfter(20),
  });
  await waitToSay(component, ENGLISH_RECORDING.cut);
  const start = vi.spyOn(MediaRecorder.prototype, "start");
  onTestFinished(() => start.mockRestore());
  await press(component, ENGLISH_RECORDING.answerAgain);
  await expect.poll(() => item.isRecording).toBe(true);
  left = 3.5;
  await waitToSay(component, ENGLISH_RECORDING.cut);
  await wait(1000);
  expect(start).not.toHaveBeenCalled();
  expect(reported).toEqual([]);
  item.remove();
});

/** player/rendering#Seconds told before the preparation */
test("before the preparation the interaction says for how long a time limit lets the candidate speak", async () => {
  const endsAt = performance.now() + 40_000;
  const { item, component } = await placeRecording({
    preparation: 15,
    response: 45,
    secondsLeft: () => (endsAt - performance.now()) / 1000,
  });
  await expect
    .poll(() => said(component))
    .toMatch(/^Prepare your answer\..* Then speak for up to 2[01] seconds\.$/);
  const first = said(component);
  await wait(1500);
  expect(said(component)).toBe(first);
  item.remove();
});

/** player/rendering#Time left too short for the preparation */
test.for(["", ' data-begin-early="true"'])(
  "where a time limit leaves too few seconds for the preparation and the answer, they are divided, with the attributes '%s'",
  async (attributes) => {
    const endsAt = performance.now() + 14_000;
    const { item, component, reported } = await placeRecording({
      preparation: 12,
      response: 45,
      attributes,
      secondsLeft: () => (endsAt - performance.now()) / 1000,
    });
    await waitToSay(component, ENGLISH_RECORDING.preparing(5, 5));
    await expect
      .poll(() => said(component), { timeout: 8000 })
      .toMatch(/^Recording\. Speak now, for up to [56] seconds\.$/);
    await waitToSay(component, ENGLISH_RECORDING.recorded);
    expect(reported.map(({ state }) => state)).toEqual([
      "recording",
      "recorded",
    ]);
    item.remove();
  },
);

/** player/rendering#Answer begun while a move waits */
test("an answer asked for anew while the host waits to go on is cut short as the question leaves, and may be given again", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 1,
    response: 45,
  });
  await waitToSay(component, ENGLISH_RECORDING.preparing(1, 45));
  await item.endRecording();
  await press(component, ENGLISH_RECORDING.askAgain);
  await waitToSay(component, ENGLISH_RECORDING.recording(45));
  await expect.poll(() => reported.at(-1)?.state).toBe("recording");
  await wait(1200);
  item.remove();
  await expect.poll(() => reported.at(-1)?.state).toMatch(/^cut \d/);
  document.body.append(item);
  await waitToSay(component, ENGLISH_RECORDING.cut);
  expect(await buttons()).toEqual([ENGLISH_RECORDING.answerAgain]);
  item.remove();
});

/**
 * player/rendering#Question left as the tone sounds
 * player/rendering#Break during the preparation
 */
test.for([
  ["the tone sounds", 1, ENGLISH_RECORDING.recording(45)],
  ["the preparation ends", 2, ENGLISH_RECORDING.preparing(2, 45)],
] as const)(
  "left as %s, a question records nothing while the kernel takes its time, and starts from the preparation once it is back",
  async ([, preparation, leftAt]) => {
    const start = vi.spyOn(MediaRecorder.prototype, "start");
    onTestFinished(() => start.mockRestore());
    const { item, component, reported } = await placeRecording({
      preparation,
      response: 45,
    });
    await waitToSay(component, leftAt);
    expect(isSounding(document)).toBe(true);
    await item.endRecording();
    expect(item.isRecording).toBe(false);
    await wait(2500);
    expect(start).not.toHaveBeenCalled();
    expect(said(component)).toBe(ENGLISH_RECORDING.unrecorded);
    expect(await buttons()).toEqual([ENGLISH_RECORDING.askAgain]);
    item.remove();
    document.body.append(item);
    await waitToSay(component, ENGLISH_RECORDING.preparing(preparation, 45));
    expect(reported).toEqual([]);
    item.remove();
  },
);

/** player/rendering#Press as the preparation ends */
test("two presses in quick succession begin the recording, and do not end it", async () => {
  const { item, component, reported } = await placeRecording({
    preparation: 20,
    response: 45,
    attributes: ' data-begin-early="true" data-playback="true"',
  });
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.begin]);
  component.shadowRoot?.querySelector("button")?.click();
  await expect.poll(buttons).toEqual([ENGLISH_RECORDING.end]);
  component.shadowRoot?.querySelector("button")?.click();
  await recordASecond(component);
  expect(await buttons()).toEqual([ENGLISH_RECORDING.end]);
  expect(reported.map(({ state }) => state)).toEqual(["recording"]);
  item.remove();
});
