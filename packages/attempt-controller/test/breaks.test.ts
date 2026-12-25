import { expect, test, vi } from "vitest";

import { AttemptController, memoryStore } from "../src/index.ts";
import { pass } from "./clock.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  ATTEMPT,
  CANDIDATE_SESSION_TOKEN,
  FIRST_ITEM,
  RESPONSE,
  ScriptedKernel,
  warmUp,
} from "./scripted-kernel.ts";

takeWholePauses();

/** A stand-in that grants 600 seconds of breaks, and an attempt opened there. */
async function openWithBreaks() {
  const kernel = new ScriptedKernel();
  kernel.secondsOfBreaks = 600;
  const controller = await kernel.open(memoryStore());
  await expect.poll(() => kernel.waitingRequests).toBe(1);
  return { kernel, controller };
}

/** The changes and breaks that reached `kernel`, in order. */
function sent(kernel: ScriptedKernel): (string | undefined)[] {
  return kernel.routes
    .filter((route) => route.startsWith("POST"))
    .map((route) => route.split("/").at(-1));
}

test("a candidate who is granted no breaks is told of none", async () => {
  const controller = await new ScriptedKernel().open(memoryStore());
  try {
    expect(controller.snapshot.breaks).toBeUndefined();
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer held when the break is asked for */
test("a break starts after the answer given before it is saved, and the answer and the highlights are back after it", async () => {
  const { kernel, controller } = await openWithBreaks();
  try {
    const highlighting = await controller.highlights();
    highlighting.highlight(
      { kind: "item", identifier: FIRST_ITEM },
      0,
      4,
      "Mars",
    );
    const { highlights } = controller.snapshot;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await controller.takeBreak();
    expect(controller.snapshot).toMatchObject({
      state: "suspended",
      breaks: { state: "running" },
      item: undefined,
      responses: {},
      highlights: [],
    });
    expect(sent(kernel)).toEqual(["responses", "break"]);

    await controller.returnFromBreak();
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      breaks: { state: "none" },
      item: { item: FIRST_ITEM },
      responses: { [RESPONSE]: CHOICE_B },
      highlights,
    });
    expect(highlights).toHaveLength(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer reported as a break starts */
test("an answer reported once a break of another page has started is held, and is on the item and in the kernel on return", async () => {
  const { kernel, controller } = await openWithBreaks();
  try {
    await controller.takeBreak();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(controller.snapshot).toMatchObject({
      state: "suspended",
      item: undefined,
      responses: {},
    });
    await controller.returnFromBreak();
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      item: { item: FIRST_ITEM },
      responses: { [RESPONSE]: CHOICE_B },
    });
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(sent(kernel).at(-1)).toBe("responses");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer given as a client suspends the attempt in a break */
test("an answer reported once a client has suspended the attempt in a break is held, and is on the item and in the kernel once it resumes", async () => {
  const { kernel, controller } = await openWithBreaks();
  try {
    await controller.takeBreak();
    kernel.suspend();
    await firstSnapshot(controller, ({ breaks }) => breaks?.state === "none");
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(controller.snapshot).toMatchObject({
      state: "suspended",
      item: undefined,
      isHolding: true,
    });
    kernel.resume();
    const resumed = await firstSnapshot(
      controller,
      ({ item }) => item !== undefined,
    );
    expect(resumed.responses).toEqual({ [RESPONSE]: CHOICE_B });
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(sent(kernel).at(-1)).toBe("responses");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Break without a connection */
test("a break asked for without a connection starts once there is one, and until then the time runs", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { kernel, controller } = await openWithBreaks();
  try {
    kernel.remainingTimes = warmUp(60);
    controller.reconnect();
    await firstSnapshot(controller, ({ timers }) => timers.length === 1);
    kernel.online = false;
    const started = controller.takeBreak();
    await pass(10_000);
    const { breaks, state, item, timers } = controller.snapshot;
    expect({ breaks, state, item: item?.item }).toEqual({
      breaks: { state: "asked_for", secondsLeft: 600 },
      state: "in_progress",
      item: FIRST_ITEM,
    });
    expect(timers[0]?.seconds).toBeLessThan(51);

    kernel.online = true;
    await pass(30_000);
    await started;
    expect(controller.snapshot.breaks?.state).toBe("running");
    expect(kernel.breaks).toHaveLength(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Break given up */
test("a break taken back before the kernel answers does not start", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { kernel, controller } = await openWithBreaks();
  try {
    kernel.online = false;
    const asked = controller.takeBreak();
    await pass(5000);
    controller.takeBreakBack();
    expect(controller.snapshot.breaks?.state).toBe("none");
    kernel.online = true;
    await pass(60_000);
    await asked;
    expect(kernel.breaks).toEqual([]);
    expect(controller.snapshot.state).toBe("in_progress");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Break given up */
test("a break taken back that the kernel has started, its answer lost, ends as the page learns of it", async () => {
  const kernel = new ScriptedKernel();
  kernel.secondsOfBreaks = 600;
  const takenBack = Promise.withResolvers<undefined>();
  const controller = await AttemptController.open(
    {
      baseUrl: "https://kernel.example",
      candidateSessionToken: CANDIDATE_SESSION_TOKEN,
      fetch: async (input, init) => {
        const answer = await kernel.fetch(input, init);
        if (kernel.breaks.length > 0) {
          await takenBack.promise;
        }
        return answer;
      },
    },
    { store: memoryStore() },
  );
  try {
    const asked = controller.takeBreak();
    await expect.poll(() => kernel.breaks).toHaveLength(1);
    controller.takeBreakBack();
    takenBack.resolve(undefined);
    await asked;
    await expect.poll(() => sent(kernel)).toEqual(["break", "return"]);
    const back = await firstSnapshot(
      controller,
      ({ item }) => item !== undefined,
    );
    expect(back).toMatchObject({
      state: "in_progress",
      breaks: { state: "none" },
      item: { item: FIRST_ITEM },
    });
  } finally {
    controller.close();
  }
});

test("an item on its way when the page learns of a break of another page is not shown", async () => {
  const { kernel, controller } = await openWithBreaks();
  try {
    const held = Promise.withResolvers<undefined>();
    kernel.itemsHeld = held.promise;
    const moved = controller.navigate({ move: "next" });
    await expect.poll(() => kernel.movedAs).toHaveLength(1);
    await kernel.fetch(`https://kernel.example/v1/attempts/${ATTEMPT}/break`, {
      method: "POST",
      body: JSON.stringify({ save: "another-page" }),
    });
    controller.reconnect();
    await firstSnapshot(
      controller,
      ({ breaks }) => breaks?.state === "running",
    );
    held.resolve(undefined);
    await moved;
    expect(controller.snapshot.item).toBeUndefined();
  } finally {
    controller.close();
  }
});

test("a break asked for once the time of breaks is used up is refused, and none is asked for then", async () => {
  const { kernel, controller } = await openWithBreaks();
  try {
    kernel.secondsOfBreaks = 0;
    await expect(controller.takeBreak()).rejects.toMatchObject({
      problem: { code: "breaks_used_up" },
    });
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      breaks: { state: "none" },
    });
  } finally {
    controller.close();
  }
});

test("the time of breaks counts down during a break, and stands still outside it", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { kernel, controller } = await openWithBreaks();
  try {
    await pass(5000);
    expect(controller.snapshot.breaks?.secondsLeft).toBe(600);
    await controller.takeBreak();
    // The stand-in, which counts nothing, has answered the waiting request.
    await expect.poll(() => kernel.waitingRequests).toBe(2);
    const seen: number[] = [];
    controller.subscribe(({ breaks }) => {
      seen.push(Math.round(breaks?.secondsLeft ?? 0));
    });
    await pass(3500);
    expect(seen).toEqual([599, 598, 597]);
  } finally {
    controller.close();
  }
});

test("a client that suspends the attempt during a break leaves no break to return from, and its item is back once it resumes", async () => {
  const { kernel, controller } = await openWithBreaks();
  try {
    await controller.takeBreak();
    kernel.suspend();
    const held = await firstSnapshot(
      controller,
      ({ breaks }) => breaks?.state === "none",
    );
    expect(held).toMatchObject({ state: "suspended", item: undefined });
    await controller.returnFromBreak();
    expect(sent(kernel)).toEqual(["break"]);
    kernel.resume();
    const resumed = await firstSnapshot(
      controller,
      ({ item }) => item !== undefined,
    );
    expect(resumed.state).toBe("in_progress");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Suspended before the break starts */
test("a break asked for before a client suspends the attempt does not start once it is resumed", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { kernel, controller } = await openWithBreaks();
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    const asked = controller.takeBreak();
    kernel.suspend();
    await firstSnapshot(controller, ({ state }) => state === "suspended");
    kernel.release();
    kernel.resume();
    await pass(60_000);
    await asked;
    expect(kernel.breaks).toEqual([]);
    expect(controller.snapshot.state).toBe("in_progress");
  } finally {
    controller.close();
  }
});

/** player/shell#Comment typed as a break of another page starts */
test("a comment given to the item left for a break waits for its end, and is then saved and shown", async () => {
  const { kernel, controller } = await openWithBreaks();
  try {
    await controller.takeBreak();
    const commented = controller.comment(FIRST_ITEM, "Check units");
    await controller.returnFromBreak();
    await commented;
    expect(controller.snapshot).toMatchObject({
      item: { item: FIRST_ITEM },
      comment: "Check units",
    });
    expect(sent(kernel).at(-1)).toBe("comment");
  } finally {
    controller.close();
  }
});
