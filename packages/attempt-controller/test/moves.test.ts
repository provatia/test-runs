import { expect, test, vi } from "vitest";

import { type Snapshot, UnsentResponseError } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B, CHOICE_C, REPORT, REPORTED_PDF } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  FIRST_ITEM,
  itemRetrievals,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
} from "./scripted-kernel.ts";

takeWholePauses();

/** Whether `snapshot` has a response that is no longer sent. */
function isUnsent({ unsentItems }: Snapshot): boolean {
  return unsentItems.length > 0;
}

/** player/attempt-controller#Move whose answer is lost */
test("a move whose answer is lost is sent again from the same item, and moves the candidate once", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("move-answer-lost"));
  try {
    kernel.dropsAcknowledgments = true;
    const moving = controller.navigate({ move: "next" });
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    kernel.dropsAcknowledgments = false;
    await pass(1000);
    await moving;
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
    // From the item on screen by then, the last would pass over one. A third
    // is sent where another request is answered before the pause is over.
    expect(kernel.movedFrom.slice(-2)).toEqual([FIRST_ITEM, FIRST_ITEM]);
    // By its identifier the kernel knows the last for the first.
    expect(new Set(kernel.movedAs).size).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Move overtaken by the end of an item's time */
test("a move asked for at an item that the kernel has moved the candidate on from passes over no other", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("move-overtaken"));
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    const held = Promise.withResolvers<undefined>();
    kernel.itemsHeld = held.promise;
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    await expect.poll(() => itemRetrievals(kernel)).toBe(2);
    expect(controller.snapshot.item?.item).toBe(FIRST_ITEM);
    const moving = controller.navigate({ move: "next" });
    held.resolve(undefined);
    await moving;
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
    // Which the kernel refuses, as the candidate is there no more.
    expect(kernel.movedFrom).toEqual([FIRST_ITEM]);
  } finally {
    controller.close();
  }
});

test("a move brings its item itself, which is retrieved only where the move is not answered within 3 seconds", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("move-hanging"));
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    const held = Promise.withResolvers<undefined>();
    kernel.itemsHeld = held.promise;
    const moving = controller.navigate({ move: "next" });
    // Until the waiting request has told of the move.
    await pass(0);
    await pass(2900);
    kernel.itemsHeld = undefined;
    expect(itemRetrievals(kernel)).toBe(1);
    expect(controller.snapshot.item?.item).toBe(FIRST_ITEM);
    await pass(200);
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
    held.resolve(undefined);
    await moving;
    expect(itemRetrievals(kernel)).toBe(2);
  } finally {
    controller.close();
  }
});

test("an item retrieved before a move, and arriving after its answer, does not take the place of the next", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("move-overtakes"));
  try {
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    const held = Promise.withResolvers<undefined>();
    kernel.itemsHeld = held.promise;
    // A new version at the same item, as when the candidate is given more time.
    kernel.move(FIRST_ITEM, "moved");
    await expect.poll(() => itemRetrievals(kernel)).toBe(2);
    kernel.itemsHeld = undefined;
    await controller.navigate({ move: "next" });
    const shown: (string | undefined)[] = [];
    controller.subscribe(({ item }) => {
      shown.push(item?.item);
    });
    held.resolve(undefined);
    controller.respond(SECOND_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(new Set(shown)).toEqual(new Set([SECOND_ITEM]));
  } finally {
    controller.close();
  }
});

test("a move refused as the attempt has ended since shows it completed", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("move-at-the-end"));
  try {
    kernel.completed = true;
    await controller.navigate({ move: "next" });
    expect(controller.snapshot.state).toBe("completed");
  } finally {
    controller.close();
  }
});

test("a move retrieves no item beside the one its answer brings, though a waiting request reports it first", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("move-once"));
  try {
    const held = Promise.withResolvers<undefined>();
    kernel.itemsHeld = held.promise;
    const moving = controller.navigate({ move: "next" });
    await pass(0);
    held.resolve(undefined);
    await moving;
    await pass(0);
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
    expect(itemRetrievals(kernel)).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer given while a move waits */
test("an answer given while a move waits for the connection is sent before the move", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("move-waits"));
  try {
    kernel.online = false;
    const moving = controller.navigate({ move: "next" });
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "held",
    );
    kernel.online = true;
    controller.reconnect();
    await pass(0);
    await moving;
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
    expect(kernel.routes.filter((route) => route.startsWith("POST"))).toEqual([
      expect.stringMatching(/\/items\/I1\/responses$/),
      expect.stringMatching(/\/moves$/),
    ]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#End whose answer is lost */
test("a submission and an end whose answers are lost are each carried out once", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("end-answer-lost"));
  const lost = async (asked: Promise<unknown>) => {
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    kernel.dropsAcknowledgments = false;
    await pass(1000);
    return asked;
  };
  try {
    kernel.dropsAcknowledgments = true;
    expect(await lost(controller.submit())).toBe(true);
    expect(controller.snapshot.isConnected).toBe(true);
    kernel.dropsAcknowledgments = true;
    await lost(controller.end());
    expect(controller.snapshot.state).toBe("completed");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Move that an intermediary answers */
test.each([403, 200])(
  "a move and an end that an intermediary answers with %s and a page of its own are carried out once the kernel answers",
  async (status) => {
    vi.useFakeTimers();
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(storeForEnvironment("move-proxied"));
    const proxied = async (route: string, ask: () => Promise<void>) => {
      const before = kernel.proxiedAt.length;
      kernel.proxy = { route, status };
      const asked = ask();
      await vi.waitFor(() => expect(kernel.proxiedAt).toHaveLength(before + 1));
      kernel.proxy = undefined;
      await pass(1000);
      await asked;
    };
    try {
      await proxied("moves", () => controller.navigate({ move: "next" }));
      expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
      await proxied("end", () => controller.end());
      expect(controller.snapshot.state).toBe("completed");
    } finally {
      controller.close();
    }
  },
);

test("a submission whose answer is lost is not made again for a response given since", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(
    storeForEnvironment("submission-answer-lost"),
  );
  try {
    kernel.dropsAcknowledgments = true;
    const submitting = controller.submit();
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    kernel.dropsAcknowledgments = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    await pass(1000);
    expect(await submitting).toBe(false);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_C });
    expect(kernel.submissions.size).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response given during a submission */
test("a submission resolves with whether the response that stands is the one submitted, also where it was changed while the submission waited for the connection", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("submission-which"));
  try {
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(await controller.submit()).toBe(true);
    const submitting = controller.submit();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    expect(await submitting).toBe(false);

    kernel.online = false;
    const waiting = controller.submit();
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    kernel.online = true;
    controller.reconnect();
    await pass(1000);
    expect(await waiting).toBe(true);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Submission that a pause follows */
test("a submission that the kernel made just before a pause resolves once the attempt goes on, with the item as it then stands", async () => {
  const kernel = new ScriptedKernel();
  const { fetch } = kernel;
  vi.spyOn(kernel, "fetch").mockImplementation(async (input, init) => {
    const response = await fetch(input, init);
    if (kernel.routes.at(-1)?.endsWith("/submission") === true) {
      kernel.suspend();
    }
    return response;
  });
  const controller = await kernel.open(storeForEnvironment("submission-pause"));
  try {
    const settled = vi.fn();
    const submitting = controller.submit().finally(settled);
    await firstSnapshot(controller, ({ state }) => state === "suspended");
    await expect.poll(() => itemRetrievals(kernel)).toBe(2);
    expect(settled).not.toHaveBeenCalled();
    kernel.resume();
    expect(await submitting).toBe(true);
    expect(controller.snapshot.item?.revision).toBe(1);
    expect(kernel.submissions.size).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#End asked for as a client suspends the attempt */
test("an end that a pause reaches the kernel before is made as the attempt goes on", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("end-pause"));
  try {
    kernel.suspend();
    const ending = controller.end();
    await expect.poll(() => kernel.routes.at(-1)).toMatch(/^POST .*\/end$/);
    await firstSnapshot(controller, ({ state }) => state === "suspended");
    kernel.resume();
    await ending;
    expect(controller.snapshot).toMatchObject({
      state: "completed",
      failure: undefined,
    });
  } finally {
    controller.close();
  }
});

test("a submission that waits for the connection submits the item it was asked for, not the one the candidate was moved to", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.takesItemsLeft = true;
  const controller = await kernel.open(storeForEnvironment("submission-waits"));
  try {
    kernel.online = false;
    const submitting = controller.submit();
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    kernel.online = true;
    kernel.move(SECOND_ITEM, "moved");
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
    controller.reconnect();
    await pass(1000);
    await submitting;
    expect(
      kernel.routes.filter((route) => route.endsWith("/submission")),
    ).toEqual([expect.stringMatching(/\/items\/I1\/submission$/)]);
  } finally {
    controller.close();
  }
});

test("a submission refused the first time it is sent, as another page changed the item, rejects", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(
    storeForEnvironment("submission-refused"),
  );
  try {
    const { attempt } = controller.snapshot;
    await kernel.fetch(
      `https://kernel.example/v1/attempts/${attempt}/items/${FIRST_ITEM}/submission`,
      {
        method: "POST",
        body: JSON.stringify({ save: "elsewhere", revision: 0 }),
      },
    );
    await expect(controller.submit()).rejects.toMatchObject({
      problem: { code: "stale_revision" },
    });
  } finally {
    controller.close();
  }
});

/**
 * player/attempt-controller#Move past a response no longer sent
 * player/attempt-controller#Response given again after a proxy refused it
 */
test("a move, a submission, and the end of the attempt are refused while a response to the item is no longer sent, and go ahead once it is given again", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const store = storeForEnvironment("proxy-moves");
  const controller = await kernel.open(store);
  try {
    kernel.proxy = { route: "files", status: 413 };
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.failure !== undefined,
    );
    expect(controller.snapshot.unsentItems).toEqual([FIRST_ITEM]);
    const sent = kernel.routes.length;
    await expect(controller.navigate({ move: "next" })).rejects.toBeInstanceOf(
      UnsentResponseError,
    );
    await expect(controller.submit()).rejects.toBeInstanceOf(
      UnsentResponseError,
    );
    await expect(controller.end()).rejects.toBeInstanceOf(UnsentResponseError);
    expect(kernel.routes.length).toBe(sent);
    expect(controller.snapshot.isConnected).toBe(true);
    expect(controller.snapshot.saves[REPORT]).toBe("held");
    kernel.proxy = undefined;
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await controller.navigate({ move: "next" });
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
    expect(kernel.uploads).toHaveLength(1);
    // Sent as the attempt opens again, the one refused before would replace it.
    expect(controller.snapshot.unsentItems).toEqual([]);
    expect(controller.snapshot.isHolding).toBe(false);
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
    expect(kernel.movedFrom).toEqual([FIRST_ITEM]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Attempt that ends past a response no longer sent */
test("an attempt that ends while a response is no longer sent holds none, and exposes that the kernel lacks one", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const store = storeForEnvironment("proxy-ends");
  const controller = await kernel.open(store);
  try {
    kernel.proxy = { route: "files", status: 413 };
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await firstSnapshot(controller, isUnsent);
    expect(controller.snapshot.hasRefused).toBe(false);
    kernel.endElsewhere();
    const ended = await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "completed" && !snapshot.isHolding,
    );
    expect(ended).toMatchObject({ unsentItems: [], hasRefused: true });
    // So does one given as the attempt ended.
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    expect(controller.snapshot.isHolding).toBe(true);
    await firstSnapshot(controller, (snapshot) => !snapshot.isHolding);
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#End past an item that has closed */
test("a response no longer sent to an item the candidate cannot open again does not keep them from ending", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const controller = await kernel.open(storeForEnvironment("proxy-closes"));
  try {
    kernel.proxy = { route: "files", status: 413 };
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await firstSnapshot(controller, isUnsent);
    kernel.closesItemsLeft = true;
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    await firstSnapshot(controller, (snapshot) => !isUnsent(snapshot));
    expect(controller.snapshot.hasRefused).toBe(true);
    await controller.end();
    expect(controller.snapshot.state).toBe("completed");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Move past an item that closed on screen */
test.each([
  { given: "before the item closed", isLate: false },
  { given: "after the item closed", isLate: true },
])(
  "a response no longer sent, given $given on screen, keeps the candidate neither from moving on nor from ending",
  async ({ isLate }) => {
    const kernel = new ScriptedKernel([RESPONSE, REPORT]);
    const controller = await kernel.open(
      storeForEnvironment(`proxy-closed-${String(isLate)}`),
    );
    const isClosed = () =>
      firstSnapshot(controller, ({ item }) => item?.item_state === "closed");
    try {
      kernel.proxy = { route: "files", status: 413 };
      if (isLate) {
        kernel.closeItem();
        await isClosed();
      }
      controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
      await expect.poll(() => kernel.proxiedAt).toHaveLength(1);
      if (!isLate) {
        kernel.closeItem();
        await isClosed();
      }
      await controller.navigate({ move: "next" });
      expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
      expect(controller.snapshot).toMatchObject({
        unsentItems: [],
        hasRefused: true,
      });
      await controller.end();
      expect(controller.snapshot.state).toBe("completed");
    } finally {
      controller.close();
    }
  },
);
