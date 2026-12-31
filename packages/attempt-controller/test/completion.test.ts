import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

import { memoryStore } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B, CHOICE_C } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  FIRST_ITEM,
  itemRetrievals,
  NOT_IN_PROGRESS,
  RESPONSE,
  ScriptedKernel,
} from "./scripted-kernel.ts";

takeWholePauses();

/** How many retrievals of the review reached `kernel`. */
function reviewRetrievals(kernel: ScriptedKernel): number {
  return kernel.routes.filter((route) => route.endsWith("/review")).length;
}

test("an attempt opened once it is completed shows its review", async () => {
  const kernel = new ScriptedKernel();
  kernel.completed = true;
  const controller = await kernel.open(storeForEnvironment("opened-review"));
  try {
    expect(controller.snapshot.state).toBe("completed");
    const reviewed = await firstSnapshot(
      controller,
      (snapshot) => snapshot.review !== undefined,
    );
    expect(reviewed).toMatchObject({
      state: "completed",
      item: undefined,
      review: {
        review_policy: "responses",
        items: [{ item: "I1", responses: { RESPONSE: { base: null } } }],
      },
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Attempt completed */
test("the saves held for an attempt opened once it is completed are cleared from the device", async () => {
  const kernel = new ScriptedKernel();
  kernel.completed = true;
  const store = memoryStore();
  const clear = vi.spyOn(store, "clear");
  const controller = await kernel.open(store);
  try {
    expect(clear).toHaveBeenCalledExactlyOnceWith(controller.snapshot.attempt);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Held responses of a completed attempt */
test("a save held for an attempt opened once it is completed is sent, and the kernel's refusal of it is exposed", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("completed-held");
  const first = await kernel.open(store);
  kernel.online = false;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await firstSnapshot(first, (snapshot) => snapshot.saves[RESPONSE] === "held");
  first.close();

  kernel.online = true;
  kernel.completed = true;
  const second = await kernel.open(store);
  try {
    const refused = await firstSnapshot(
      second,
      (snapshot) => snapshot.refusals.length === 1,
    );
    expect(refused.refusals).toEqual([
      {
        item: "I1",
        response: RESPONSE,
        value: CHOICE_B,
        problem: NOT_IN_PROGRESS,
      },
    ]);
    expect(kernel.received.map((save) => save.responses)).toEqual([
      { RESPONSE: CHOICE_B },
    ]);
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Held responses of a completed attempt without a session */
test("no version of an answer held for a completed attempt outlasts the candidate session", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("completed-without-session");
  const first = await kernel.open(store);
  kernel.online = false;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
  await firstSnapshot(first, ({ saves }) => saves[RESPONSE] === "held");
  first.close();

  kernel.online = true;
  kernel.completed = true;
  const problem = {
    ...NOT_IN_PROGRESS,
    status: 401,
    code: "unauthenticated",
  } as const;
  kernel.refusal = problem;
  const second = await kernel.open(store);
  try {
    const { failure } = await firstSnapshot(
      second,
      ({ isHolding }) => !isHolding,
    );
    expect(failure).toMatchObject({ problem });
    expect(kernel.received).toMatchObject([
      { responses: { [RESPONSE]: CHOICE_C } },
    ]);
    expect((await store.list(second.snapshot.attempt)).saves).toEqual([]);
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Attempt completed */
test("the saves held for an attempt another connection ends are cleared from the device", async () => {
  const kernel = new ScriptedKernel();
  const store = memoryStore();
  const clear = vi.spyOn(store, "clear");
  const controller = await kernel.open(store);
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    expect(clear).not.toHaveBeenCalled();
    kernel.endElsewhere();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "completed",
    );
    expect(clear).toHaveBeenCalledExactlyOnceWith(controller.snapshot.attempt);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Held response refused because the attempt ended */
test("a save refused because the attempt is not in progress shows the attempt completed and clears the device", async () => {
  const kernel = new ScriptedKernel();
  const store = memoryStore();
  const clear = vi.spyOn(store, "clear");
  const controller = await kernel.open(store);
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    kernel.completed = true;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    const refused = await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "completed",
    );
    expect(refused).toMatchObject({ positionChange: "ended", item: undefined });
    expect(refused.refusals[0]?.problem).toEqual(NOT_IN_PROGRESS);
    expect(clear).toHaveBeenCalledExactlyOnceWith(controller.snapshot.attempt);
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

test("the review of an attempt another connection ends is retrieved, again after the kernel fails it", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("review-again"));
  try {
    await vi.waitFor(() => expect(kernel.waitingRequests).toBe(1), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.failsRetrievals = true;
    kernel.endElsewhere();
    // The item the move reported is refused, as the attempt has ended since;
    // the state is asked for again after the first pause.
    await vi.waitFor(
      async () => {
        await pass(100);
        expect(reviewRetrievals(kernel)).toBe(1);
      },
      { timeout: MAX_WAIT_MILLISECONDS },
    );
    expect(controller.snapshot.review).toBeUndefined();
    kernel.failsRetrievals = false;
    // The first pause before a request is sent again.
    await pass(1000);
    const { review, failure } = await firstSnapshot(
      controller,
      (snapshot) => snapshot.review !== undefined,
    );
    expect(review?.items.map((reviewed) => reviewed.item)).toEqual(["I1"]);
    expect(failure).toBeUndefined();
    expect(reviewRetrievals(kernel)).toBe(2);
  } finally {
    controller.close();
  }
});

test("an item whose answer arrives after the attempt's end is not shown", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("item-too-late"));
  try {
    const held = Promise.withResolvers<undefined>();
    kernel.itemsHeld = held.promise;
    await pass(1_800_000);
    expect(itemRetrievals(kernel)).toBe(2);
    // The waiting request reports the end, in a later version.
    kernel.completed = true;
    kernel.move(FIRST_ITEM, "moved");
    await firstSnapshot(controller, ({ state }) => state === "completed");
    held.resolve(undefined);
    await pass(0);
    expect(controller.snapshot.item).toBeUndefined();
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response as the attempt ends */
test("a response given as the attempt ended is sent and its refusal exposed, and the device holds nothing of it", async () => {
  const kernel = new ScriptedKernel();
  const store = memoryStore();
  const put = vi.spyOn(store, "put");
  const controller = await kernel.open(store);
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    kernel.endElsewhere();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "completed",
    );
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    const { refusals } = await firstSnapshot(
      controller,
      (snapshot) => snapshot.refusals.length === 1,
    );
    expect(refusals[0]?.problem).toEqual(NOT_IN_PROGRESS);
    expect(put).not.toHaveBeenCalled();
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Attempt that the host knows to be completed */
test("an attempt that the kernel completed gives the item of the response it refused for that", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("left-completed"));
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    kernel.endElsewhere();
    kernel.online = true;
    controller.reconnect();
    await firstSnapshot(
      controller,
      ({ state, isHolding }) => state === "completed" && !isHolding,
    );
    expect(await controller.leaveEnded()).toEqual([FIRST_ITEM]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Attempt that the host knows to be completed */
test("an attempt that its host knows to be over leaves no response on the device, and gives the item of the one the kernel did not answer for", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("left-ended");
  const controller = await kernel.open(store);
  const { attempt } = controller.snapshot;
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "held",
    );
    expect(await controller.leaveEnded()).toEqual([FIRST_ITEM]);
    const { saves } = await store.list(attempt);
    expect(saves.map(({ item, value }) => [item, value])).toEqual([
      [FIRST_ITEM, undefined],
    ]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Attempt left with a state without a response */
test("an attempt left with a state given alone gives no item, and leaves nothing on the device", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("left-with-state");
  const controller = await kernel.open(store);
  const { attempt } = controller.snapshot;
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, undefined, "started");
    await expect
      .poll(async () => (await store.list(attempt)).saves)
      .toHaveLength(1);
    expect(await controller.leaveEnded()).toEqual([]);
    expect((await store.list(attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});
