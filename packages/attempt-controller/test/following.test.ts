import {
  MAX_WAIT_SECONDS,
  ProblemError,
  REQUEST_TIMEOUT_MILLISECONDS,
  type ResponseId,
} from "@provatia/kernel-client";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

import { ControllerClosedError, memoryStore } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B, CHOICE_C } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  FIRST_ITEM,
  itemRetrievals,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
  stateRequests,
  warmUp,
} from "./scripted-kernel.ts";

takeWholePauses();

/** The response of a media interaction. */
const PLAYS = "PLAYS" as ResponseId;

test("a waiting request the kernel refuses is reported as the failure and not sent again", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.waitRefusal = {
    type: "about:blank",
    title: "Not Found",
    status: 404,
    code: "not_found",
    detail: "no attempt att_06hzp1s9q4d4m8qz7v3d5r8tvw exists",
  };
  const controller = await kernel.open(storeForEnvironment("wait-refused"));
  try {
    const { failure } = await firstSnapshot(
      controller,
      (snapshot) => snapshot.failure !== undefined,
    );
    expect(failure).toBeInstanceOf(ProblemError);
    expect(failure).toMatchObject({ status: 404, problem: kernel.waitRefusal });
    // The first pause before a request is sent again.
    await pass(1000);
    expect(kernel.waitingRequests).toBe(1);
  } finally {
    controller.close();
  }
});

test("a waiting request an intermediary answers is sent again after a pause, and the attempt is followed", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.proxy = { route: "state", status: 403 };
  const controller = await kernel.open(storeForEnvironment("wait-proxy"));
  try {
    await vi.waitFor(() => expect(kernel.routes.at(-1)).toMatch(/\/state$/), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.proxy = undefined;
    kernel.suspend();
    // The first pause before a request is sent again.
    await pass(1000);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "suspended",
    );
  } finally {
    controller.close();
  }
});

test("an hour in which nothing happens costs a waiting request each 55 seconds, and a retrieval of the item each half hour, before its asset URLs lapse", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.endsWaits = true;
  const controller = await kernel.open(memoryStore());
  try {
    await pass(3_600_000);
    expect(itemRetrievals(kernel)).toBe(3);
    expect(kernel.waitingRequests).toBe(66);
    // Beside the candidate session, read as the attempt opens.
    expect(kernel.routes).toHaveLength(1 + 3 + 66);
  } finally {
    controller.close();
  }
});

test("a move of another connection that the answer to a save tells of first is adopted by the next waiting request", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.takesItemsLeft = true;
  kernel.proxy = { route: "state", status: 502 };
  const controller = await kernel.open(storeForEnvironment("wait-behind"));
  try {
    await vi.waitFor(() => expect(kernel.proxiedAt).toHaveLength(1), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.move(SECOND_ITEM, "moved");
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    kernel.proxy = undefined;
    // The first pause before a request is sent again.
    await pass(1000);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Connection back shortly before the time ends */
test("an answer held as the connection returns 12 seconds before the time ends, of which the device says nothing, is saved in time", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(60);
  const controller = await kernel.open(storeForEnvironment("back-in-time"));
  try {
    await pass(5000);
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(43_000);
    kernel.online = true;
    kernel.remainingTimes = warmUp(12);
    await pass(11_000);
    expect(controller.snapshot.saves).toEqual({ [RESPONSE]: "saved" });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Outage across the end of the time */
test("an answer held as the time ran out by the page's clock is saved within 16 seconds of the kernel's return, in the time that it gives back", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.untilDeliveryEnd = 60;
  const controller = await kernel.open(storeForEnvironment("given-back"));
  try {
    await pass(29_000);
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(68_000);
    expect(controller.snapshot.untilDeliveryEnd).toBe(0);
    kernel.online = true;
    for (let left = 31; left > 15; left -= 1) {
      kernel.untilDeliveryEnd = left;
      await pass(1000);
    }
    expect(controller.snapshot.saves).toEqual({ [RESPONSE]: "saved" });
    expect(controller.snapshot.untilDeliveryEnd).toBeGreaterThanOrEqual(15);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Outage of 24 seconds */
test("an end that an outage of 24 seconds put off is counted as the kernel has it", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.endsWaits = true;
  kernel.untilDeliveryEnd = 90;
  const controller = await kernel.open(storeForEnvironment("put-off"));
  try {
    // The waiting request on its way is answered, and the next is lost.
    kernel.online = false;
    kernel.untilDeliveryEnd = 35;
    await pass(MAX_WAIT_SECONDS * 1000);
    await pass(24_000);
    expect(controller.snapshot.untilDeliveryEnd).toBe(11);
    kernel.online = true;
    for (let left = 35; left > 19; left -= 1) {
      kernel.untilDeliveryEnd = left;
      await pass(1000);
    }
    expect(controller.snapshot.untilDeliveryEnd).toBeGreaterThanOrEqual(19);
    expect(controller.snapshot.untilDeliveryEnd).toBeLessThanOrEqual(20);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#End put off while the candidate reads */
test("an end put off by 24 seconds is counted as the kernel has it once a wait elapses, though nothing else is sent", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.endsWaits = true;
  kernel.untilDeliveryEnd = 300;
  const controller = await kernel.open(storeForEnvironment("reads"));
  try {
    kernel.untilDeliveryEnd = 300 + 24 - MAX_WAIT_SECONDS;
    await pass(MAX_WAIT_SECONDS * 1000);
    expect(controller.snapshot.untilDeliveryEnd).toBe(269);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Connection back while nothing is sent */
test("the connection is known to be back by the first request for the state that is answered, which does not wait", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.endsWaits = true;
  const controller = await kernel.open(storeForEnvironment("back-unsaid"));
  try {
    kernel.online = false;
    // The request on its way is answered, and the next is lost.
    await pass(MAX_WAIT_SECONDS * 1000);
    expect(controller.snapshot.isConnected).toBe(false);
    await pass(20_000);
    kernel.online = true;
    // The pause by then.
    await pass(16_000);
    expect(controller.snapshot.isConnected).toBe(true);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Item whose time ended without a connection */
test("the answer that tells of the next item, as the connection returns, sends the save held before it at once", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.endsWaits = true;
  const controller = await kernel.open(storeForEnvironment("back-moved-on"));
  try {
    // The waiting request ends while the save's sixth pause, of 30 s, runs.
    await pass(15_000);
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(38_000);
    kernel.online = true;
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    await pass(1000);
    expect(controller.snapshot).toMatchObject({
      item: { item: SECOND_ITEM },
      isHolding: false,
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Save that hangs as the connection returns */
test("a save that hangs on a connection from before it was lost is sent again as soon as another request is answered", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.endsWaits = true;
  const controller = await kernel.open(storeForEnvironment("save-hangs"));
  try {
    await pass((MAX_WAIT_SECONDS - 10) * 1000);
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    // The first stays held.
    kernel.hold();
    kernel.release();
    kernel.online = false;
    await pass(10_000);
    expect(controller.snapshot.isConnected).toBe(false);
    kernel.online = true;
    await pass(1000);
    expect(controller.snapshot.saves).toEqual({ [RESPONSE]: "saved" });
    expect(kernel.received).toHaveLength(2);
    expect(new Set(kernel.received.map(({ save }) => save)).size).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Waiting request from before the connection was lost */
test("once a save is answered after the connection was lost, the waiting request, which may hang, gives way to one that asks at once", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("wait-hangs"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(REQUEST_TIMEOUT_MILLISECONDS);
    expect(controller.snapshot.isConnected).toBe(false);
    expect(stateRequests(kernel)).toEqual({ atOnce: 0, waiting: 1 });
    kernel.release();
    await pass(1000);
    expect(controller.snapshot.saves).toEqual({ [RESPONSE]: "saved" });
    expect(stateRequests(kernel)).toEqual({ atOnce: 1, waiting: 2 });
  } finally {
    controller.close();
  }
});

test("an attempt another connection moves and then ends is shown as completed, with no failure", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("ended-elsewhere"));
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    kernel.endElsewhere();
    const completed = await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "completed",
    );
    expect(completed.item).toBeUndefined();
    expect(completed.failure).toBeUndefined();
  } finally {
    controller.close();
  }
});

test("closing the controller aborts the save on its way and leaves it held on the device", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("closed-while-saving");
  const controller = await kernel.open(store);
  kernel.hold();
  controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await kernel.receiving(1);
  controller.close();
  await expect.poll(() => kernel.abortedChanges).toBe(1);
  expect((await store.list(controller.snapshot.attempt)).saves).toHaveLength(1);
});

test("closing the controller rejects its pending operations, which send nothing", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("closed-queue"));
  kernel.hold();
  controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  const moving = controller.navigate({ move: "next" });
  const ending = controller.end();
  await kernel.receiving(1);
  controller.close();
  await expect(moving).rejects.toBeInstanceOf(ControllerClosedError);
  await expect(ending).rejects.toBeInstanceOf(ControllerClosedError);
  expect(kernel.routes.filter((route) => route.startsWith("POST"))).toEqual([
    "POST /v1/attempts/att_06hzp1s9q4d4m8qz7v3d5r8tvw/items/I1/responses",
  ]);
});

/** player/attempt-controller#Section ended by the kernel */
test("the position the kernel moves the candidate to when a section's time ends is shown with that reason, and the response left behind is refused", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("section-ended"));
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    expect(controller.snapshot.positionChange).toBe("started");
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    kernel.release();
    const moved = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
    expect(moved.positionChange).toBe("time_limit_elapsed");
    expect(moved.responses).toEqual({ RESPONSE: { base: null } });
    const { refusals } = await firstSnapshot(
      controller,
      (snapshot) => snapshot.refusals.length > 0,
    );
    expect(refusals).toMatchObject([
      {
        item: FIRST_ITEM,
        response: RESPONSE,
        value: CHOICE_B,
        problem: { code: "item_not_open" },
      },
    ]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Time that ends while an answer hangs */
test("the item that the kernel moves the candidate to is shown while the save of an answer given before hangs", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("save-hanging"));
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    await firstSnapshot(controller, ({ item }) => item?.item === SECOND_ITEM);
    expect(controller.snapshot.isHolding).toBe(true);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Suspension by a client */
test("an attempt a client suspends is shown as suspended, and resumes at the same item", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(memoryStore());
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    kernel.suspend();
    const suspended = await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "suspended",
    );
    expect(suspended.item?.item).toBe(FIRST_ITEM);
    kernel.resume();
    const resumed = await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "in_progress",
    );
    expect(resumed.item).toBe(suspended.item);
    expect(kernel.received).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#End of a suspension that is lost on its way */
test.each([
  {
    what: "a suspension",
    begin: (kernel: ScriptedKernel) => kernel.suspend(),
    end: (kernel: ScriptedKernel) => kernel.resume(),
  },
  {
    what: "the wait for a stage",
    begin: (kernel: ScriptedKernel) => kernel.awaitStage(),
    end: (kernel: ScriptedKernel) => kernel.presentStage(SECOND_ITEM),
  },
])(
  "the end of $what is seen within half a minute where it is lost on its way",
  async ({ begin, end }) => {
    vi.useFakeTimers();
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(memoryStore());
    try {
      const waits = async (count: number) => {
        await vi.waitFor(() => expect(kernel.waitingRequests).toBe(count), {
          timeout: MAX_WAIT_MILLISECONDS,
        });
      };
      await waits(1);
      begin(kernel);
      await waits(2);
      kernel.loseWaits();
      end(kernel);
      await pass(32_000);
      expect(controller.snapshot.state).toBe("in_progress");
      expect(controller.snapshot.item).toBeDefined();
    } finally {
      controller.close();
    }
  },
);

/** player/attempt-controller#Answer given as a client suspends the attempt */
test("an answer, a play, and a comment given as a client suspends the attempt are saved at once, and leave it suspended", async () => {
  const kernel = new ScriptedKernel([RESPONSE, PLAYS]);
  const controller = await kernel.open(memoryStore());
  try {
    kernel.suspend();
    await firstSnapshot(controller, ({ state }) => state === "suspended");
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(controller.snapshot.isHolding).toBe(true);
    await firstSnapshot(controller, ({ saves }) => saves[RESPONSE] === "saved");
    await controller.play(FIRST_ITEM, PLAYS);
    await controller.comment(FIRST_ITEM, "Check units");
    expect(kernel.recorded).toEqual({
      [RESPONSE]: CHOICE_B,
      [PLAYS]: { base: { integer: 1 } },
    });
    expect(controller.snapshot).toMatchObject({
      state: "suspended",
      isHolding: false,
      comment: "Check units",
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Move asked for as a client suspends the attempt */
test("of an answer and a move after it that a client's suspension meets, the answer is saved, and the move is made only once it is asked for again", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(memoryStore());
  try {
    kernel.suspend();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await expect(controller.navigate({ move: "next" })).rejects.toMatchObject({
      problem: { code: "attempt_suspended" },
    });
    expect(kernel.recorded).toEqual({ [RESPONSE]: CHOICE_B });
    kernel.resume();
    const resumed = await firstSnapshot(
      controller,
      ({ state, item }) => state === "in_progress" && item !== undefined,
    );
    expect(resumed).toMatchObject({
      item: { item: FIRST_ITEM },
      responses: { [RESPONSE]: CHOICE_B },
    });
    await controller.navigate({ move: "next" });
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer given in another window before a pause */
test("an answer that was held before another window's is not sent over it as a client suspends the attempt", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(memoryStore());
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(15_000);
    kernel.answerElsewhere(CHOICE_C);
    kernel.suspend();
    kernel.online = true;
    controller.reconnect();
    const told = await firstSnapshot(
      controller,
      ({ refusals }) => refusals.length > 0,
    );
    expect(told).toMatchObject({
      state: "suspended",
      isHolding: false,
      responses: { [RESPONSE]: CHOICE_C },
      refusals: [{ item: FIRST_ITEM, value: CHOICE_B, problem: undefined }],
    });
    expect(kernel.recorded).toEqual({ [RESPONSE]: CHOICE_C });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer given too long after a suspension */
test("an answer and a comment given over 90 seconds after a client has suspended the attempt are held, the answer also as the attempt is closed, and are saved once it resumes", async () => {
  const kernel = new ScriptedKernel();
  const store = memoryStore();
  const first = await kernel.open(store);
  kernel.suspend(91);
  await firstSnapshot(first, ({ state }) => state === "suspended");
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  const held = await firstSnapshot(
    first,
    ({ saves }) => saves[RESPONSE] === "held",
  );
  expect(held.responses).toEqual({ [RESPONSE]: CHOICE_B });
  first.close();
  const second = await kernel.open(store);
  try {
    kernel.resume();
    await firstSnapshot(second, ({ item }) => item !== undefined);
    expect(second.snapshot.responses).toEqual({ [RESPONSE]: CHOICE_B });
    await firstSnapshot(second, ({ saves }) => saves[RESPONSE] === "saved");
    kernel.suspend(91);
    await firstSnapshot(second, ({ state }) => state === "suspended");
    const commented = second.comment(FIRST_ITEM, "Check units");
    kernel.resume();
    await commented;
    expect(second.snapshot.comment).toBe("Check units");
  } finally {
    second.close();
  }
});

test("the answer to a save that was sent before a suspension, and comes after it, leaves the attempt suspended", async () => {
  const kernel = new ScriptedKernel();
  const suspended = Promise.withResolvers<undefined>();
  const send = kernel.fetch;
  vi.spyOn(kernel, "fetch").mockImplementation(async (input, init) => {
    const answer = await send(input, init);
    if (init?.method === "POST") {
      await suspended.promise;
    }
    return answer;
  });
  const controller = await kernel.open(memoryStore());
  try {
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.suspend();
    await firstSnapshot(controller, ({ state }) => state === "suspended");
    suspended.resolve(undefined);
    const saved = await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(saved.state).toBe("suspended");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Long suspension */
test("a response the kernel refuses as the attempt is suspended stays held, is sent once more at most however long that lasts, and is sent again at once as the attempt resumes", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(
    storeForEnvironment("suspended-while-saving"),
  );
  try {
    await vi.waitFor(() => expect(kernel.waitingRequests).toBe(1), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.suspend(91);
    kernel.release();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "suspended",
    );
    await pass(5000);
    // A second time where the refusal arrived before the suspension did.
    const before = kernel.received.length;
    expect(before).toBeLessThanOrEqual(2);
    await pass(10 * 60_000);
    expect(kernel.received).toHaveLength(before);
    expect(controller.snapshot.saves).toEqual({ RESPONSE: "held" });
    expect(controller.snapshot.refusals).toEqual([]);
    const resumedAt = Date.now();
    kernel.resume();
    await vi.waitFor(
      () => expect(controller.snapshot.saves).toEqual({ RESPONSE: "saved" }),
      { timeout: MAX_WAIT_MILLISECONDS },
    );
    expect(kernel.received).toHaveLength(before + 1);
    expect(kernel.receivedAt.at(-1)).toBeLessThan(resumedAt + 1000);
    expect(new Set(kernel.received.map((save) => save.save)).size).toBe(1);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Item closed while the candidate stays at it */
test("an item whose time ends while the candidate stays at it is shown closed", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("item-closed"));
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    expect(controller.snapshot.item?.item_state).toBe("interacting");
    kernel.closeItem();
    const closed = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item_state === "closed",
    );
    expect(closed.item?.item).toBe(FIRST_ITEM);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Attempt put back while its page is open */
test("a page open while the kernel goes back shows the question where the attempt stands again, and the next one without the answer that is lost", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("went-back"));
  try {
    await controller.navigate({ move: "next" });
    controller.respond(SECOND_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    kernel.goBack();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === FIRST_ITEM,
    );
    await controller.navigate({ move: "next" });
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
    expect(controller.snapshot.responses).toEqual({
      [RESPONSE]: { base: null },
    });
  } finally {
    controller.close();
  }
});
