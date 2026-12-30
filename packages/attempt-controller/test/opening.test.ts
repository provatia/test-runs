import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { expect, inject, test, vi } from "vitest";

import {
  AttemptController,
  ControllerClosedError,
  memoryStore,
  NoDeviceStoreError,
  type SaveStore,
  StoreUnansweredError,
  UnreadableSavesError,
} from "../src/index.ts";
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
  warmUp,
} from "./scripted-kernel.ts";

takeWholePauses();

/** player/attempt-controller#Opened without a connection */
test("an attempt asked for without a connection opens once there is one, whichever of its requests got no answer", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.online = false;
  const opened: AttemptController[] = [];
  const opening = kernel.open(memoryStore()).then((controller) => {
    opened.push(controller);
    return controller;
  });
  await pass(10_000);
  expect(kernel.routes).toEqual([]);
  // The session is answered, and the item fails.
  kernel.failsRetrievals = true;
  kernel.online = true;
  while (itemRetrievals(kernel) < 2) {
    await pass(1000);
  }
  kernel.failsRetrievals = false;
  while (opened.length === 0) {
    await pass(1000);
  }
  const controller = await opening;
  try {
    expect(controller.snapshot).toMatchObject({
      item: { item: FIRST_ITEM },
      isConnected: true,
      failure: undefined,
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Opening that an intermediary answers */
test.each([
  { answer: "refuses", status: 403, isCut: false },
  { answer: "answers with a page of its own", status: 200, isCut: false },
  { answer: "cuts short", status: 200, isCut: true },
])(
  "an attempt whose candidate session an intermediary $answer opens once the kernel answers",
  async ({ status, isCut }) => {
    vi.useFakeTimers();
    const kernel = new ScriptedKernel();
    kernel.proxy = { route: "candidate-session", status, isCut };
    const opening = kernel.open(memoryStore());
    await vi.waitFor(() => expect(kernel.proxiedAt).toHaveLength(1));
    kernel.proxy = undefined;
    await pass(1000);
    const controller = await opening;
    try {
      expect(controller.snapshot).toMatchObject({
        item: { item: FIRST_ITEM },
        failure: undefined,
      });
    } finally {
      controller.close();
    }
  },
);

test("an attempt whose signal is aborted is asked for no more while it opens, and is closed once it is open", async () => {
  const kernel = new ScriptedKernel();
  kernel.online = false;
  const asked = new AbortController();
  const opening = kernel.open(memoryStore(), asked.signal);
  asked.abort();
  await expect(opening).rejects.toBeInstanceOf(ControllerClosedError);

  kernel.online = true;
  const shown = new AbortController();
  const controller = await kernel.open(memoryStore(), shown.signal);
  shown.abort();
  await expect(controller.end()).rejects.toBeInstanceOf(ControllerClosedError);
});

test("a base URL that is none is refused at once", async () => {
  await expect(
    AttemptController.open(
      { baseUrl: "kernel", candidateSessionToken: "" },
      { store: memoryStore() },
    ),
  ).rejects.toBeInstanceOf(TypeError);
});

test("saves the store holds but cannot read are reported as the failure the attempt opens with", async () => {
  const kernel = new ScriptedKernel();
  const memory = memoryStore();
  const store: SaveStore = {
    put: (save) => memory.put(save),
    update: (attempt, change) => memory.update(attempt, change),
    list: async (attempt) => ({
      ...(await memory.list(attempt)),
      unreadable: 2,
    }),
    clear: (attempt) => memory.clear(attempt),
  };
  const controller = await kernel.open(store);
  try {
    expect(controller.snapshot.failure).toBeInstanceOf(UnreadableSavesError);
    expect(controller.snapshot.failure).toMatchObject({ count: 2 });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Store that cannot list its responses */
test("a store that cannot list its saves opens the attempt with none held, reports its failure, and the responses given are saved", async () => {
  const kernel = new ScriptedKernel();
  const failure = new DOMException(
    "the database has a later version",
    "VersionError",
  );
  const memory = memoryStore();
  const store: SaveStore = {
    put: (save) => memory.put(save),
    update: (attempt, change) => memory.update(attempt, change),
    list: () => Promise.reject(failure),
    clear: (attempt) => memory.clear(attempt),
  };
  const controller = await kernel.open(store);
  try {
    expect(controller.snapshot.failure).toBe(failure);
    expect(controller.snapshot.item?.item).toBe(FIRST_ITEM);
    expect(controller.snapshot.saves).toEqual({});
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    controller.close();
  }
});

test("an attempt in progress is opened by two requests, for the candidate session and for the item, whose view gives its state", async () => {
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(90);
  const controller = await kernel.open(memoryStore());
  try {
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      item: { item: FIRST_ITEM },
    });
    expect(controller.snapshot.timers).toHaveLength(1);
    const { attempt } = controller.snapshot;
    // The third is the request that waits for the next change.
    expect(kernel.routes).toEqual([
      "GET /v1/candidate-session",
      `GET /v1/attempts/${attempt}/item`,
      `GET /v1/attempts/${attempt}/state`,
    ]);
    expect(kernel.waitingRequests).toBe(1);
  } finally {
    controller.close();
  }
});

test("an attempt opened while suspended shows no item until it resumes", async () => {
  const kernel = new ScriptedKernel();
  kernel.suspend();
  const controller = await kernel.open(storeForEnvironment("opened-suspended"));
  try {
    expect(controller.snapshot).toMatchObject({
      state: "suspended",
      item: undefined,
    });
    // Asked for once, as the attempt opened, and refused.
    expect(itemRetrievals(kernel)).toBe(1);
    kernel.resume();
    const resumed = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item !== undefined,
    );
    expect(resumed.state).toBe("in_progress");
    expect(resumed.item?.item).toBe(FIRST_ITEM);
  } finally {
    controller.close();
  }
});

test("an attempt opened while suspended with a response held shows its item as it resumes, without waiting for the pause of that response", async () => {
  const kernel = new ScriptedKernel();
  const store = memoryStore();
  const first = await kernel.open(store);
  kernel.online = false;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await firstSnapshot(first, (snapshot) => snapshot.saves[RESPONSE] === "held");
  first.close();
  kernel.online = true;
  kernel.suspend();
  vi.useFakeTimers();
  const second = await kernel.open(store);
  try {
    await pass(31_000);
    expect(kernel.received).toEqual([]);
    kernel.resume();
    const resumed = Date.now();
    while (
      second.snapshot.item === undefined &&
      Date.now() - resumed < 60_000
    ) {
      await pass(100);
    }
    // Before the shortest pause of a request sent again, of a second.
    expect(Date.now() - resumed).toBeLessThan(1000);
    expect(second.snapshot).toMatchObject({
      state: "in_progress",
      item: { item: FIRST_ITEM },
      saves: { [RESPONSE]: "saved" },
    });
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Runtime without storage on the device */
test.runIf(inject("environment") === "node")(
  "a runtime without storage on the device opens no attempt unless the host names a store",
  async () => {
    const kernel = new ScriptedKernel();
    await expect(kernel.open()).rejects.toBeInstanceOf(NoDeviceStoreError);
    expect(kernel.routes).toEqual([]);
  },
);

test("the snapshot holds the attempt's PNP document and the supports its sets name, as the candidate session gives them", async () => {
  const kernel = new ScriptedKernel();
  kernel.pnpDocument = pnpDocument(
    "<line-reader/><magnification/><activate-at-initialization-set><line-reader/></activate-at-initialization-set><activate-as-option-set><magnification/></activate-as-option-set>",
  );
  kernel.supports = {
    active: ["line-reader"],
    offered: ["magnification"],
    prohibited: [],
  };
  const controller = await kernel.open(memoryStore());
  try {
    expect(controller.snapshot.pnpDocument).toBe(kernel.pnpDocument);
    expect(controller.snapshot.supports).toEqual(kernel.supports);
  } finally {
    controller.close();
  }
});

/** What `operation` gives, with the clock moved on until it gives it. */
async function inTime<T>(operation: Promise<T>): Promise<T> {
  let isDone = false;
  void operation.finally(() => {
    isDone = true;
  });
  await vi.waitFor(() => expect(isDone).toBe(true), {
    interval: 500,
    timeout: 20_000,
  });
  return operation;
}

/** player/attempt-controller#Store that does not answer */
test("a store that never answers lets the attempt open, responses be saved, the candidate move on, and the attempt end, and is waited for once", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const silent = () => new Promise<never>(() => undefined);
  const controller = await inTime(
    kernel.open({ put: silent, update: silent, list: silent, clear: silent }),
  );
  try {
    expect(controller.snapshot.failure).toBeInstanceOf(StoreUnansweredError);
    const given = Date.now();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await inTime(controller.navigate({ move: "next" }));
    controller.respond(SECOND_ITEM, RESPONSE, CHOICE_B);
    await inTime(controller.end());
    // It was waited for as the attempt opened, and for nothing since.
    expect(Date.now() - given).toBeLessThan(5000);
    expect(kernel.received).toHaveLength(2);
    expect(controller.snapshot).toMatchObject({
      state: "completed",
      isHolding: false,
      hasRefused: false,
    });
  } finally {
    controller.close();
    vi.useRealTimers();
  }
});

/**
 * An attempt opened while the store lists nothing, where an earlier page left
 * {@link CHOICE_C} held, what the store holds, and what has it list that.
 */
async function openUnlisted(kernel: ScriptedKernel) {
  const memory = memoryStore();
  const earlier = await kernel.open(memory);
  kernel.online = false;
  earlier.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
  await firstSnapshot(earlier, ({ saves }) => saves[RESPONSE] === "held");
  earlier.close();
  kernel.online = true;
  const listed = Promise.withResolvers<undefined>();
  vi.useFakeTimers();
  const controller = await inTime(
    kernel.open({
      ...memory,
      list: async (attempt) => {
        const held = await memory.list(attempt);
        await listed.promise;
        return held;
      },
    }),
  );
  vi.useRealTimers();
  return {
    controller,
    held: async () => (await memory.list(controller.snapshot.attempt)).saves,
    list: () => listed.resolve(undefined),
  };
}

/** player/attempt-controller#Store that answers late */
test("a response the store lists only after the wait for it is sent then, and shown", async () => {
  const kernel = new ScriptedKernel();
  const { controller, held, list } = await openUnlisted(kernel);
  try {
    expect(controller.snapshot.isHolding).toBe(false);
    list();
    await firstSnapshot(controller, ({ saves }) => saves[RESPONSE] === "saved");
    expect(controller.snapshot.responses).toEqual({ RESPONSE: CHOICE_C });
    await expect.poll(held).toEqual([]);
    expect(kernel.received).toHaveLength(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Store that answers late */
test.each(["before", "after"])(
  "a response the store lists late, %s the candidate's later answer is saved, does not take its place, now or as the attempt opens again",
  async (time) => {
    const kernel = new ScriptedKernel();
    const { controller, held, list } = await openUnlisted(kernel);
    if (time === "before") {
      kernel.hold();
    }
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    if (time === "before") {
      await kernel.receiving(1);
      list();
      await expect.poll(held).toHaveLength(2);
      kernel.release();
    }
    await firstSnapshot(controller, ({ saves }) => saves[RESPONSE] === "saved");
    list();
    await expect.poll(held).toEqual([]);
    expect(controller.snapshot.isHolding).toBe(false);
    controller.close();
    expect(kernel.received.map(({ responses }) => responses)).toEqual([
      { RESPONSE: CHOICE_B },
    ]);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  },
);

/** player/attempt-controller#State without a response before the store answers */
test("a response the store lists late is sent, though the kernel has saved a state given alone meanwhile", async () => {
  const kernel = new ScriptedKernel();
  const { controller, held, list } = await openUnlisted(kernel);
  try {
    controller.respond(FIRST_ITEM, RESPONSE, undefined, "started");
    await firstSnapshot(controller, ({ saves }) => saves[RESPONSE] === "saved");
    list();
    await expect.poll(held).toEqual([]);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_C });
  } finally {
    controller.close();
  }
});
