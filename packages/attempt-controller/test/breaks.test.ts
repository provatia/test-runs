import type { ResponseId } from "@provatia/kernel-client";
import { expect, test, vi } from "vitest";

import { AttemptController, memoryStore } from "../src/index.ts";
import { pass } from "./clock.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B, CHOICE_C, REPORT } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  ATTEMPT,
  CANDIDATE_SESSION_TOKEN,
  FIRST_ITEM,
  itemRetrievals,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
  warmUp,
} from "./scripted-kernel.ts";

takeWholePauses();

/**
 * A stand-in that grants 600 seconds of breaks, whose items declare the
 * responses `declared`, and an attempt opened there.
 */
async function openWithBreaks(declared?: readonly ResponseId[]) {
  const kernel = new ScriptedKernel(declared);
  kernel.secondsOfBreaks = 600;
  const controller = await kernel.open(memoryStore());
  await expect.poll(() => kernel.waitingRequests).toBe(1);
  return { kernel, controller };
}

/** Takes a break in another page of the attempt at `kernel`. */
async function takeBreakElsewhere(kernel: ScriptedKernel) {
  await kernel.fetch(`https://kernel.example/v1/attempts/${ATTEMPT}/break`, {
    method: "POST",
    body: JSON.stringify({ save: "another-page" }),
  });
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
    await takeBreakElsewhere(kernel);
    await firstSnapshot(
      controller,
      ({ breaks }) => breaks?.state === "running",
    );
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
test("an answer reported once a client has suspended the attempt in a break is saved at once, and is on the item once it resumes", async () => {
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
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(controller.snapshot.state).toBe("suspended");
    expect(kernel.recorded).toEqual({ [RESPONSE]: CHOICE_B });
    kernel.resume();
    const resumed = await firstSnapshot(
      controller,
      ({ item }) => item !== undefined,
    );
    expect(resumed.responses).toEqual({ [RESPONSE]: CHOICE_B });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer given as a client suspends the attempt in a break */
test("an answer reported in a break is not sent during it, and at once as a client's suspension takes its place", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { kernel, controller } = await openWithBreaks();
  try {
    await takeBreakElsewhere(kernel);
    await firstSnapshot(
      controller,
      ({ breaks }) => breaks?.state === "running",
    );
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(60_000);
    expect(sent(kernel)).toEqual(["break"]);
    kernel.suspend();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(sent(kernel)).toEqual(["break", "responses"]);
    expect(controller.snapshot.state).toBe("suspended");
    expect(kernel.recorded).toEqual({ [RESPONSE]: CHOICE_B });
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

/**
 * An attempt opened at a stand-in that has started the break that its
 * candidate has asked for, and holds its answers back until `answer` is called.
 */
async function openAtBreakUntold() {
  const kernel = new ScriptedKernel();
  kernel.secondsOfBreaks = 600;
  const answered = Promise.withResolvers<undefined>();
  const send = kernel.fetch;
  vi.spyOn(kernel, "fetch").mockImplementation(async (input, init) => {
    const answer = await send(input, init);
    if (kernel.breaks.length === 1) {
      await answered.promise;
    }
    return answer;
  });
  const controller = await kernel.open(memoryStore());
  const asked = controller.takeBreak();
  await expect.poll(() => kernel.breaks).toHaveLength(1);
  return {
    kernel,
    controller,
    asked,
    answer: () => answered.resolve(undefined),
  };
}

/** player/attempt-controller#Break given up */
test.each([1, 2])(
  "a break that the kernel has started, asked for and taken back %i times before its answer arrives, ends as the page learns of it, and the item stays",
  async (times) => {
    const { kernel, controller, asked, answer } = await openAtBreakUntold();
    const shown = new Set<string | undefined>();
    controller.subscribe(({ state, item }) => shown.add(item && state));
    try {
      controller.takeBreakBack();
      if (times === 2) {
        void controller.takeBreak();
        controller.takeBreakBack();
      }
      controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
      answer();
      await asked;
      expect(
        await firstSnapshot(
          controller,
          ({ saves }) => saves[RESPONSE] === "saved",
        ),
      ).toMatchObject({ breaks: { state: "none" }, state: "in_progress" });
      expect(sent(kernel).filter((route) => route === "break")).toHaveLength(1);
      expect([...shown]).toEqual(["in_progress"]);
    } finally {
      controller.close();
    }
  },
);

/** player/attempt-controller#Break given up */
test("a break asked for again after one that was taken back starts", async () => {
  const { kernel, controller, answer } = await openAtBreakUntold();
  try {
    controller.takeBreakBack();
    const again = controller.takeBreak();
    answer();
    await again;
    expect(controller.snapshot.breaks?.state).toBe("running");
    expect(kernel.breaks).toHaveLength(2);
  } finally {
    controller.close();
  }
});

test("an item on its way when the page learns of a break of another page is not shown", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.secondsOfBreaks = 600;
  const controller = await kernel.open(memoryStore());
  try {
    const held = Promise.withResolvers<undefined>();
    kernel.itemsHeld = held.promise;
    // Half the time its asset URLs remain valid.
    await pass(1_800_000);
    expect(itemRetrievals(kernel)).toBe(2);
    await takeBreakElsewhere(kernel);
    await firstSnapshot(
      controller,
      ({ breaks }) => breaks?.state === "running",
    );
    held.resolve(undefined);
    await pass(0);
    expect(controller.snapshot.item).toBeUndefined();
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer acknowledged once a break has started */
test("an answer whose acknowledgement tells of a break of another page leaves the item away", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.secondsOfBreaks = 600;
  const send = kernel.fetch;
  // No waiting request tells of the break.
  vi.spyOn(kernel, "fetch").mockImplementation((input, init) =>
    input instanceof URL && input.pathname.endsWith("/state")
      ? new Promise<never>(() => undefined)
      : send(input, init),
  );
  const controller = await kernel.open(memoryStore());
  try {
    kernel.dropsAcknowledgments = true;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.dropsAcknowledgments = false;
    await takeBreakElsewhere(kernel);
    await pass(1000);
    expect(controller.snapshot).toMatchObject({
      breaks: { state: "running" },
      item: undefined,
      responses: {},
      saves: {},
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer to the break that comes after the return */
test("a break whose answer comes after the candidate has asked to return is over, and what they give is sent", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  kernel.secondsOfBreaks = 600;
  const late = Promise.withResolvers<undefined>();
  const controller = await AttemptController.open(
    {
      baseUrl: "https://kernel.example",
      candidateSessionToken: CANDIDATE_SESSION_TOKEN,
      fetch: async (input, init) => {
        const answer = await kernel.fetch(input, init);
        if (input instanceof URL && input.pathname.endsWith("/break")) {
          await late.promise;
        }
        return answer;
      },
    },
    { store: memoryStore() },
  );
  try {
    controller.takeBreak().catch(() => undefined);
    await firstSnapshot(
      controller,
      ({ breaks }) => breaks?.state === "running",
    );
    const { promise, resolve } = Promise.withResolvers<undefined>();
    kernel.itemsHeld = promise;
    const returned = controller.returnFromBreak();
    await expect.poll(() => itemRetrievals(kernel)).toBe(2);
    late.resolve(undefined);
    await pass(0);
    resolve(undefined);
    await returned;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(1000);
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      breaks: { state: "none" },
      saves: { [RESPONSE]: "saved" },
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Break that ends while an answer waits for it */
test("a break that starts as the kernel moves the candidate on ends as the kernel ends it, though an answer given before waits for that", async () => {
  vi.useFakeTimers();
  const { kernel, controller } = await openWithBreaks([RESPONSE, REPORT]);
  try {
    kernel.takesItemsLeft = true;
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    const asked = controller.takeBreak();
    controller.respond(FIRST_ITEM, REPORT, CHOICE_C);
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    await pass(0);
    kernel.release();
    await asked;
    expect(controller.snapshot.breaks?.state).toBe("running");
    // The limit of the break.
    kernel.resume();
    await pass(0);
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      breaks: { state: "none" },
      item: { item: SECOND_ITEM },
      isHolding: false,
    });
    expect(kernel.recorded).toEqual({
      [RESPONSE]: CHOICE_B,
      [REPORT]: CHOICE_C,
    });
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
