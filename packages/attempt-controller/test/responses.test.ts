import {
  type Problem,
  type QtiValue,
  REQUEST_TIMEOUT_MILLISECONDS,
  type ResponseId,
} from "@provatia/kernel-client";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

import {
  AttemptController,
  ItemNotOnScreenError,
  memoryStore,
  type SaveStore,
  UnexpectedResponseError,
} from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B, CHOICE_C, REPORT, REPORTED_PDF } from "./given-responses.ts";
import { pauses, takeWholePauses } from "./retries.ts";
import {
  FIRST_ITEM,
  ITEM_NOT_OPEN,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
} from "./scripted-kernel.ts";

takeWholePauses();

/**
 * The refusal of a response with more choices than its interaction's
 * `max-choices`, which names the response, and another response whose
 * identifier the pointer escapes.
 */
const TOO_MANY_CHOICES: Problem = {
  type: "about:blank",
  title: "Unprocessable Content",
  status: 422,
  code: "invalid_response",
  detail: "the request has invalid responses, which errors lists",
  errors: [
    {
      pointer: "/responses/RESPONSE",
      constraint: "max_choices",
      detail: "the response to RESPONSE selects more than 1 choice",
    },
    {
      pointer: "/responses/PART~1A~0",
      constraint: "max_strings",
      detail: "the response to PART/A~ enters more than 2 strings",
    },
    {
      pointer: "/responses/RESPONSE",
      detail:
        "the response to RESPONSE names ChoiceZ, which its interaction does not offer",
    },
  ],
};

/** What each save of {@link RESPONSE} that `kernel` received holds, in order. */
function answers(kernel: ScriptedKernel): (QtiValue | undefined)[] {
  const saves = new Map(
    kernel.received.map(({ save, responses }) => [save, responses[RESPONSE]]),
  );
  return [...saves.values()];
}

/** Gives `controller` its connection back, and waits until it holds nothing. */
async function backOnline(
  kernel: ScriptedKernel,
  controller: AttemptController,
): Promise<void> {
  kernel.online = true;
  controller.reconnect();
  await firstSnapshot(controller, ({ isHolding }) => !isHolding);
}

/** A controller the kernel has moved from the first item to the second. */
async function movedOn(kernel: ScriptedKernel, store: SaveStore) {
  const controller = await kernel.open(store);
  await expect.poll(() => kernel.waitingRequests).toBe(1);
  kernel.move(SECOND_ITEM, "moved");
  await firstSnapshot(
    controller,
    (snapshot) => snapshot.item?.item === SECOND_ITEM,
  );
  return controller;
}

/** player/attempt-controller#Slow connection */
test("a response shows in the snapshot before the kernel answers", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("slow-connection"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(controller.snapshot.responses).toEqual({ RESPONSE: CHOICE_B });
    expect(controller.snapshot.saves).toEqual({ RESPONSE: "accepted" });
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "held",
    );
    await kernel.receiving(1);
    expect(controller.snapshot.saves).toEqual({ RESPONSE: "held" });
    kernel.release();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    controller.close();
  }
});

test("a response is sent once the device holds it, so that what the kernel has is not left there", async () => {
  const kernel = new ScriptedKernel();
  const store = memoryStore();
  const written = Promise.withResolvers<undefined>();
  const put = store.put.bind(store);
  vi.spyOn(store, "put").mockImplementation(async (save) => {
    await written.promise;
    await put(save);
  });
  const controller = await kernel.open(store);
  try {
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    // What would have been sent has been by the answer to this request.
    await kernel.fetch("https://kernel.example/v1/candidate-session");
    expect(kernel.received).toEqual([]);
    written.resolve(undefined);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Browser closed while offline */
test("a response held while offline is sent when the attempt is opened again", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("closed-offline");
  const first = await kernel.open(store);
  kernel.online = false;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await firstSnapshot(first, (snapshot) => snapshot.saves[RESPONSE] === "held");
  first.close();
  expect(kernel.received).toEqual([]);

  kernel.online = true;
  const second = await kernel.open(store);
  try {
    expect(second.snapshot.responses).toEqual({ RESPONSE: CHOICE_B });
    await firstSnapshot(
      second,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
    expect(await store.list(second.snapshot.attempt)).toEqual({
      saves: [],
      unreadable: 0,
    });
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Several answers held as the page was closed */
test("the answers that the device holds are sent in the order in which they were given once the attempt is opened again", async () => {
  const given = ["R4", "R1", "R6", "R2", "R5", "R3"] as ResponseId[];
  const kernel = new ScriptedKernel(given);
  const store = storeForEnvironment("held-in-order");
  const first = await kernel.open(store);
  kernel.online = false;
  for (const response of given) {
    first.respond(FIRST_ITEM, response, CHOICE_B);
  }
  await firstSnapshot(first, ({ saves }) =>
    given.every((response) => saves[response] === "held"),
  );
  first.close();

  kernel.online = true;
  const second = await kernel.open(store);
  try {
    await firstSnapshot(second, ({ isHolding }) => !isHolding);
    expect(
      kernel.received.flatMap(({ responses }) => Object.keys(responses)),
    ).toEqual(given);
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Page opened while another writes an answer */
test("a page that opens the attempt as another writes an answer to the device shows it, and the kernel records it once", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("still-writing");
  const written = Promise.withResolvers<undefined>();
  const first = await kernel.open({
    ...store,
    put: async (save) => {
      await store.put(save);
      await written.promise;
    },
  });
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  const { attempt } = first.snapshot;
  await expect
    .poll(async () => (await store.list(attempt)).saves)
    .toHaveLength(1);
  const second = await kernel.open(store);
  written.resolve(undefined);
  try {
    for (const page of [first, second]) {
      const { responses, refusals } = await firstSnapshot(
        page,
        ({ isHolding }) => !isHolding,
      );
      expect(responses).toEqual({ RESPONSE: CHOICE_B });
      expect(refusals).toEqual([]);
    }
    expect(new Set(kernel.received.map(({ save }) => save)).size).toBe(1);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
    expect((await store.list(attempt)).saves).toEqual([]);
  } finally {
    first.close();
    second.close();
  }
});

test("the attempt controller exposes that the connection is lost while its requests get no answer, and back once one does", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("connection-lost"));
  try {
    expect(controller.snapshot.isConnected).toBe(true);
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    kernel.online = true;
    await vi.waitFor(
      async () => {
        await pass(1000);
        expect(controller.snapshot.isConnected).toBe(true);
      },
      { timeout: MAX_WAIT_MILLISECONDS },
    );
    expect(controller.snapshot.saves[RESPONSE]).toBe("saved");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Connection drops */
test("a save that gets no answer as the connection drops gives way to the answer given after it", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("connection-drops"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    // The connection drops before the acknowledgement arrives.
    kernel.online = false;
    kernel.release();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "held",
    );
    kernel.online = true;
    // Each pause before a save is sent again elapses at once.
    await vi.waitFor(
      async () => {
        await pass(1000);
        expect(controller.snapshot.saves[RESPONSE]).toBe("saved");
      },
      { timeout: MAX_WAIT_MILLISECONDS },
    );
    expect(answers(kernel)).toEqual([CHOICE_B, CHOICE_C]);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_C });
    expect(controller.snapshot.isHolding).toBe(false);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Held response arrives after the time limit */
test("a response the kernel refuses is reported with its reason and removed from the device", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("refused");
  const controller = await kernel.open(store);
  try {
    kernel.refusal = ITEM_NOT_OPEN;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    const refused = await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "refused",
    );
    expect(refused.refusals).toEqual([
      {
        item: "I1",
        response: RESPONSE,
        value: CHOICE_B,
        problem: kernel.refusal,
      },
    ]);
    expect(await store.list(refused.attempt)).toEqual({
      saves: [],
      unreadable: 0,
    });
  } finally {
    controller.close();
  }
});

test("the constraints a refused response breaks are exposed for the item on screen until the candidate gives that response again", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(
    storeForEnvironment("broken-constraints"),
  );
  try {
    kernel.refusal = TOO_MANY_CHOICES;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    const refused = await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "refused",
    );
    expect(refused.brokenConstraints).toEqual({
      RESPONSE: ["max_choices"],
      "PART/A~": ["max_strings"],
    });
    kernel.refusal = undefined;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    expect(controller.snapshot.brokenConstraints).toEqual({
      "PART/A~": ["max_strings"],
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#State without a response after a refused one */
test("a refused response stays refused, with the constraints it breaks, once a state given alone after it is saved", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(
    storeForEnvironment("state-after-refusal"),
  );
  try {
    kernel.refusal = TOO_MANY_CHOICES;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B, "first");
    const { brokenConstraints } = await firstSnapshot(
      controller,
      ({ hasRefused }) => hasRefused,
    );
    kernel.refusal = undefined;
    controller.respond(FIRST_ITEM, RESPONSE, undefined, "second");
    await expect
      .poll(() => kernel.received.at(-1))
      .toMatchObject({ responses: {}, states: { [RESPONSE]: "second" } });
    expect(controller.snapshot).toMatchObject({
      saves: { [RESPONSE]: "refused" },
      hasRefused: true,
      brokenConstraints,
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#State without a response, refused */
test.each([
  ["that nobody has answered", undefined],
  ["whose answer is saved", CHOICE_B],
])(
  "the refusal of a state given alone to a question %s is told as that of no answer",
  async (_, before) => {
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(storeForEnvironment("state-refused"));
    try {
      if (before !== undefined) {
        controller.respond(FIRST_ITEM, RESPONSE, before);
        await firstSnapshot(
          controller,
          ({ saves }) => saves[RESPONSE] === "saved",
        );
      }
      const told: unknown[] = [];
      controller.subscribe(({ saves, hasRefused, refusals }) => {
        told.push([saves[RESPONSE] === "refused", hasRefused, refusals]);
      });
      kernel.refusal = ITEM_NOT_OPEN;
      controller.respond(FIRST_ITEM, RESPONSE, undefined, "refused");
      await expect
        .poll(() => kernel.received.at(-1))
        .toMatchObject({ responses: {}, states: { [RESPONSE]: "refused" } });
      kernel.refusal = undefined;
      // Sent once the refusal is settled.
      controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
      await expect.poll(() => kernel.recorded).toEqual({ RESPONSE: CHOICE_C });
      expect(told.length).toBeGreaterThan(0);
      expect(new Set(told.map((each) => JSON.stringify(each)))).toEqual(
        new Set(["[false,false,[]]"]),
      );
    } finally {
      controller.close();
    }
  },
);

/** player/attempt-controller#Answer changed while offline */
test("of two answers given in turn while offline, the kernel receives the last alone, and the device holds neither", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("changed-offline");
  const controller = await kernel.open(store);
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    await backOnline(kernel, controller);
    expect(answers(kernel)).toEqual([CHOICE_C]);
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Connection back as the time ends */
test("the last of 360 versions typed in 30 minutes without a connection is saved within 5 seconds of its return, by one save", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("half-an-hour"));
  const typed = (version: number): QtiValue => ({
    base: { string: "typed in 5 seconds; ".repeat(version) },
  });
  try {
    kernel.online = false;
    for (let version = 1; version <= 360; version++) {
      controller.respond(FIRST_ITEM, RESPONSE, typed(version));
      await pass(5000);
    }
    kernel.online = true;
    controller.reconnect();
    await pass(5000);
    kernel.refusal = ITEM_NOT_OPEN;
    expect(controller.snapshot).toMatchObject({
      saves: { [RESPONSE]: "saved" },
      isHolding: false,
    });
    expect(kernel.received).toMatchObject([
      { responses: { [RESPONSE]: typed(360) } },
    ]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer changed while its save is on its way */
test("of two changes to an answer whose save is on its way, the last alone is sent after it", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("on-its-way"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    controller.respond(FIRST_ITEM, RESPONSE, { base: null });
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(answers(kernel)).toEqual([CHOICE_B, CHOICE_C]);
    expect(controller.snapshot.saves).toEqual({ [RESPONSE]: "saved" });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Two questions answered while offline */
test("of the answers to two questions, each changed while offline, the last to each is saved", async () => {
  const kernel = new ScriptedKernel();
  kernel.takesItemsLeft = true;
  const controller = await movedOn(
    kernel,
    storeForEnvironment("two-questions"),
  );
  try {
    kernel.online = false;
    for (const item of [FIRST_ITEM, SECOND_ITEM]) {
      controller.respond(item, RESPONSE, CHOICE_B);
      controller.respond(item, RESPONSE, CHOICE_C);
    }
    await backOnline(kernel, controller);
    expect(answers(kernel)).toEqual([CHOICE_C, CHOICE_C]);
    for (const item of [FIRST_ITEM, SECOND_ITEM]) {
      expect(kernel.routes.join()).toContain(`/items/${item}/responses`);
    }
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Portable custom interaction answered while offline */
test("of two answers of a portable custom interaction given while offline, the last is saved with its own state", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("portable-offline"));
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B, "first");
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C, "second");
    await backOnline(kernel, controller);
    expect(kernel.received).toMatchObject([
      { responses: { [RESPONSE]: CHOICE_C }, states: { [RESPONSE]: "second" } },
    ]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answers of two pages of one device */
test("of the answers given offline in two pages of one device, the one given last is sent alone once the attempt is opened again", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("two-pages");
  const first = await kernel.open(store);
  const second = await kernel.open(store);
  kernel.online = false;
  const give = async (page: AttemptController, value: QtiValue) => {
    vi.advanceTimersByTime(1000);
    page.respond(FIRST_ITEM, RESPONSE, value);
    await firstSnapshot(
      page,
      (snapshot) => snapshot.saves[RESPONSE] === "held",
    );
  };
  await give(second, CHOICE_B);
  await give(first, CHOICE_B);
  await give(second, CHOICE_C);
  await give(first, { base: null });
  await give(second, CHOICE_C);
  first.close();
  second.close();

  kernel.online = true;
  const reopened = await kernel.open(store);
  try {
    expect(reopened.snapshot.responses).toEqual({ RESPONSE: CHOICE_C });
    await firstSnapshot(reopened, (snapshot) => !snapshot.isHolding);
    expect(answers(kernel)).toEqual([CHOICE_C]);
    expect((await store.list(reopened.snapshot.attempt)).saves).toEqual([]);
  } finally {
    reopened.close();
  }
});

/**
 * Answers one question in two pages of a device while offline, with
 * {@link CHOICE_B} in the one that closes and `given` in the other, the latter
 * first where `isOtherFirst`. The connection returns, the kernel saves the
 * other's, and the attempt opened again sends what the device still holds.
 */
async function answerBesideClosedPage(
  kernel: ScriptedKernel,
  isOtherFirst: boolean,
  given: [value: QtiValue | undefined, state?: string],
): Promise<void> {
  vi.useFakeTimers({ toFake: ["Date"] });
  const store = storeForEnvironment("closed-page");
  const closing = await kernel.open(store);
  const other = await kernel.open(store);
  kernel.online = false;
  const steps = [
    () => closing.respond(FIRST_ITEM, RESPONSE, CHOICE_B),
    () => other.respond(FIRST_ITEM, RESPONSE, ...given),
  ];
  for (const step of isOtherFirst ? steps.toReversed() : steps) {
    vi.advanceTimersByTime(1000);
    step();
  }
  await firstSnapshot(closing, ({ saves }) => saves[RESPONSE] === "held");
  closing.close();
  await backOnline(kernel, other);
  await expect.poll(() => kernel.received).toHaveLength(1);
  other.close();
  expect(kernel.received).toHaveLength(1);

  const reopened = await kernel.open(store);
  await firstSnapshot(reopened, ({ isHolding }) => !isHolding);
  expect((await store.list(reopened.snapshot.attempt)).saves).toEqual([]);
  reopened.close();
}

/** player/attempt-controller#Answer of a closed page before one saved */
test("an answer held by a page that is closed is sent no more once the kernel has saved a later one of another page", async () => {
  const kernel = new ScriptedKernel();
  await answerBesideClosedPage(kernel, false, [CHOICE_C]);
  expect(answers(kernel)).toEqual([CHOICE_C]);
});

/** player/attempt-controller#Answer of a closed page after one saved */
test("an answer held by a page that is closed is sent as the attempt opens again where it was given after the one of another page that is saved", async () => {
  const kernel = new ScriptedKernel();
  await answerBesideClosedPage(kernel, true, [CHOICE_C]);
  expect(answers(kernel)).toEqual([CHOICE_C, CHOICE_B]);
});

/** player/attempt-controller#State without a response after the answer of a closed page */
test("an answer held by a page that is closed is sent as the attempt opens again, though the kernel has saved a later state of another page", async () => {
  const kernel = new ScriptedKernel();
  await answerBesideClosedPage(kernel, false, [undefined, "second"]);
  expect(kernel.received).toMatchObject([
    { responses: {}, states: { [RESPONSE]: "second" } },
    { responses: { [RESPONSE]: CHOICE_B } },
  ]);
});

/**
 * Has `store` hold {@link CHOICE_B}, given in one page of a device while
 * offline, and the state "second", given alone in another page after it.
 */
async function holdStateOfSecondPage(
  kernel: ScriptedKernel,
  store: SaveStore,
): Promise<void> {
  vi.useFakeTimers({ toFake: ["Date"] });
  const first = await kernel.open(store);
  const second = await kernel.open(store);
  kernel.online = false;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B, "first");
  vi.advanceTimersByTime(1000);
  second.respond(FIRST_ITEM, RESPONSE, undefined, "second");
  await expect
    .poll(async () => (await store.list(first.snapshot.attempt)).saves)
    .toHaveLength(2);
  first.close();
  second.close();
  kernel.online = true;
}

/** player/attempt-controller#State without a response in a second page */
test("an answer given offline in one page of a device is sent before the state that a second page gave alone after it", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("state-in-second-page");
  await holdStateOfSecondPage(kernel, store);
  const reopened = await kernel.open(store);
  try {
    expect(reopened.snapshot).toMatchObject({
      responses: { [RESPONSE]: CHOICE_B },
      states: { [RESPONSE]: "second" },
    });
    await expect
      .poll(() => kernel.received)
      .toMatchObject([
        {
          responses: { [RESPONSE]: CHOICE_B },
          states: { [RESPONSE]: "first" },
        },
        { responses: {}, states: { [RESPONSE]: "second" } },
      ]);
    await expect
      .poll(async () => (await store.list(reopened.snapshot.attempt)).saves)
      .toEqual([]);
  } finally {
    reopened.close();
  }
});

/** player/attempt-controller#Refused answer before a state without a response */
test("the refusal of an answer is told though a second page gave a state alone after it", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("refused-before-state");
  await holdStateOfSecondPage(kernel, store);
  kernel.refusal = ITEM_NOT_OPEN;
  const reopened = await kernel.open(store);
  try {
    await expect
      .poll(async () => (await store.list(reopened.snapshot.attempt)).saves)
      .toEqual([]);
    expect(reopened.snapshot).toMatchObject({
      saves: { [RESPONSE]: "refused" },
      hasRefused: true,
      refusals: [{ value: CHOICE_B, problem: ITEM_NOT_OPEN }],
    });
  } finally {
    reopened.close();
  }
});

/** player/attempt-controller#State without a response after an answer that an intermediary refuses */
test("an answer that a proxy refuses stays held once the state that a second page gave alone after it is saved", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("state-after-refused-answer");
  await holdStateOfSecondPage(kernel, store);
  kernel.proxy = { route: "responses", status: 413 };
  const refused = await kernel.open(store);
  refused.subscribe(({ failure }) => {
    if (failure !== undefined) {
      kernel.proxy = undefined;
    }
  });
  await expect
    .poll(() => kernel.received)
    .toMatchObject([{ responses: {}, states: { [RESPONSE]: "second" } }]);
  expect(refused.snapshot).toMatchObject({
    saves: { [RESPONSE]: "held" },
    unsentItems: [FIRST_ITEM],
  });
  refused.close();

  const reopened = await kernel.open(store);
  try {
    await firstSnapshot(reopened, ({ isHolding }) => !isHolding);
    expect(kernel.recorded).toEqual({ [RESPONSE]: CHOICE_B });
  } finally {
    reopened.close();
  }
});

/** player/attempt-controller#State without a response that an intermediary refuses */
test("a state given alone that a proxy refuses keeps no candidate from ending the attempt", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("state-by-proxy"));
  try {
    kernel.proxy = { route: "responses", status: 413 };
    controller.respond(FIRST_ITEM, RESPONSE, undefined, "started");
    await firstSnapshot(controller, ({ failure }) => failure !== undefined);
    expect(controller.snapshot.unsentItems).toEqual([]);
    await controller.end();
    expect(controller.snapshot.state).toBe("completed");
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Newest version refused */
test("where the kernel refuses the newest version of an answer, it records the one before, and the refusal of the newest alone is told", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("newest-refused");
  const controller = await kernel.open(store);
  try {
    kernel.hold();
    kernel.refusal = TOO_MANY_CHOICES;
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    kernel.online = true;
    controller.reconnect();
    await kernel.receiving(1);
    kernel.release();
    kernel.hold();
    await kernel.receiving(2);
    kernel.refusal = undefined;
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(answers(kernel)).toEqual([CHOICE_C, CHOICE_B]);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
    expect(controller.snapshot).toMatchObject({
      saves: { [RESPONSE]: "refused" },
      responses: { [RESPONSE]: CHOICE_C },
      refusals: [{ value: CHOICE_C, problem: TOO_MANY_CHOICES }],
    });
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Change refused before a move */
test("where the kernel refuses a change given while a move waits, it takes the answer before it, and then the move", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("change-refused"));
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    const moving = controller.navigate({ move: "next" });
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    kernel.refusal = TOO_MANY_CHOICES;
    controller.subscribe(({ refusals }) => {
      if (refusals.length > 0) {
        kernel.refusal = undefined;
      }
    });
    kernel.online = true;
    controller.reconnect();
    await moving;
    expect(answers(kernel)).toEqual([CHOICE_C, CHOICE_B]);
    expect(kernel.recorded).toEqual({ [RESPONSE]: CHOICE_B });
    expect(kernel.movedFrom).toEqual([FIRST_ITEM]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Newest version refused by an intermediary */
test("where a proxy refuses the newest version of an answer, the one before is saved, and the newest stays held", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("newest-too-large");
  const controller = await kernel.open(store);
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    // It takes the version before, which is shorter.
    kernel.proxy = { route: "responses", status: 413 };
    controller.subscribe(({ failure }) => {
      if (failure !== undefined) {
        kernel.proxy = undefined;
      }
    });
    kernel.online = true;
    controller.reconnect();
    await expect.poll(() => kernel.recorded).toEqual({ [RESPONSE]: CHOICE_B });
    expect(kernel.proxiedAt).toHaveLength(1);
    expect(answers(kernel)).toEqual([CHOICE_B]);
    expect(controller.snapshot).toMatchObject({
      saves: { [RESPONSE]: "held" },
      responses: { [RESPONSE]: CHOICE_C },
      unsentItems: [FIRST_ITEM],
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Page closed while an answer is removed from the device */
test("of an answer that a page is closed while removing from the device, the attempt opened again sends the last version alone", async () => {
  const kernel = new ScriptedKernel();
  const memory = memoryStore();
  const closing = await kernel.open({
    ...memory,
    // The browser drops what a page began and did not finish.
    update() {
      closing.close();
      return Promise.resolve();
    },
  });
  kernel.online = false;
  closing.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  closing.respond(FIRST_ITEM, RESPONSE, { base: null });
  closing.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
  await backOnline(kernel, closing);

  const reopened = await kernel.open(memory);
  try {
    await firstSnapshot(reopened, ({ isHolding }) => !isHolding);
    expect(kernel.received).toHaveLength(2);
    expect(answers(kernel)).toEqual([CHOICE_C]);
    expect((await memory.list(reopened.snapshot.attempt)).saves).toEqual([]);
  } finally {
    reopened.close();
  }
});

/** player/attempt-controller#Time over before the connection returns */
test("of three versions of an answer to a question whose time is over, the last alone is sent, told as refused, and none is held", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("time-over");
  const controller = await kernel.open(store);
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    controller.respond(FIRST_ITEM, RESPONSE, { base: null });
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    kernel.refusal = ITEM_NOT_OPEN;
    await backOnline(kernel, controller);
    expect(answers(kernel)).toEqual([CHOICE_C]);
    expect(controller.snapshot.refusals).toMatchObject([
      { value: CHOICE_C, problem: ITEM_NOT_OPEN },
    ]);
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response given again before it is refused */
test("the refusal of an answer that the candidate has given again since is not told", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("refused-late"));
  try {
    kernel.hold();
    kernel.refusal = TOO_MANY_CHOICES;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    kernel.release();
    kernel.hold();
    await kernel.receiving(2);
    kernel.refusal = undefined;
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_C });
    expect(controller.snapshot).toMatchObject({
      saves: { [RESPONSE]: "saved" },
      hasRefused: false,
      refusals: [],
      brokenConstraints: {},
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Save sent again */
test("a save whose acknowledgement is lost is sent again as the same request", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("sent-again"));
  try {
    kernel.dropsAcknowledgments = true;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.dropsAcknowledgments = false;
    // The first pause before a request is sent again.
    await pass(1000);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    const [first, second] = kernel.received;
    expect(kernel.received).toHaveLength(2);
    expect(second).toEqual(first);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Six failures in a row */
test("a save that keeps failing is sent again after pauses of 1, 2, 4, 8, 16, and 30 seconds", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("six-failures"));
  try {
    kernel.dropsAcknowledgments = true;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    await pass(61_000);
    expect(pauses(kernel.receivedAt)).toEqual([
      1000, 2000, 4000, 8000, 16_000, 30_000,
    ]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Success after a failure */
test("the save after one that succeeded is sent again after 1 second", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("after-success"));
  try {
    kernel.dropsAcknowledgments = true;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    await pass(1000);
    kernel.dropsAcknowledgments = false;
    await pass(2000);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    kernel.dropsAcknowledgments = true;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    await kernel.receiving(4);
    await pass(1000);
    // The first save failed twice; the next is sent again 1 second after
    // its first failure, and no later.
    expect(pauses(kernel.receivedAt)).toEqual([1000, 2000, 0, 1000]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Refused response removed from the device */
test("a refused response is not sent again when the attempt is opened again", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("refused-reopened");
  const first = await kernel.open(store);
  kernel.refusal = ITEM_NOT_OPEN;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await firstSnapshot(
    first,
    (snapshot) => snapshot.saves[RESPONSE] === "refused",
  );
  first.close();

  kernel.refusal = undefined;
  const second = await kernel.open(store);
  try {
    expect(second.snapshot.responses).toEqual({ RESPONSE: { base: null } });
    expect(second.snapshot.saves).toEqual({});
    expect(kernel.received).toHaveLength(1);
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Held response over the kernel's */
test("a response held on the device is shown over the kernel's and sent when the attempt is opened again", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("held-over-kernel");
  const first = await kernel.open(store);
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await firstSnapshot(
    first,
    (snapshot) => snapshot.saves[RESPONSE] === "saved",
  );
  kernel.online = false;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
  await firstSnapshot(first, (snapshot) => snapshot.saves[RESPONSE] === "held");
  first.close();

  kernel.online = true;
  kernel.hold();
  const second = await kernel.open(store);
  try {
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
    expect(second.snapshot.responses).toEqual({ RESPONSE: CHOICE_C });
    expect(second.snapshot.saves).toEqual({ RESPONSE: "held" });
    kernel.release();
    await firstSnapshot(
      second,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_C });
  } finally {
    second.close();
  }
});

test("the state an interaction reports is saved with its response, shown at once, and shown again with its item", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("reported-state"));
  try {
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B, '{"points":3}');
    expect(controller.snapshot.states).toEqual({ RESPONSE: '{"points":3}' });
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(kernel.received.at(-1)?.states).toEqual({
      RESPONSE: '{"points":3}',
    });
    kernel.move(SECOND_ITEM, "moved");
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
    expect(controller.snapshot.states).toEqual({});
    kernel.move(FIRST_ITEM, "moved");
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === FIRST_ITEM,
    );
    expect(controller.snapshot.states).toEqual({ RESPONSE: '{"points":3}' });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#State without a response */
/** player/attempt-controller#State without a response is no response held */
test("a state given alone is sent without a response, and with the one before it that the kernel does not hold yet, and is told as no response of the candidate's", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("state-alone"));
  try {
    const { responses } = controller.snapshot;
    const told: unknown[] = [];
    const unsubscribe = controller.subscribe(({ saves, isHolding }) => {
      told.push([saves, isHolding]);
    });
    controller.respond(FIRST_ITEM, RESPONSE, undefined, '{"points":0}');
    expect(controller.snapshot.responses).toEqual(responses);
    await expect
      .poll(() => kernel.received.at(-1))
      .toMatchObject({
        responses: {},
        states: { RESPONSE: '{"points":0}' },
      });
    await expect
      .poll(() => controller.snapshot.states)
      .toHaveProperty(RESPONSE);
    expect(told.length).toBeGreaterThan(0);
    expect(new Set(told.map((each) => JSON.stringify(each)))).toEqual(
      new Set(["[{},false]"]),
    );
    unsubscribe();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B, '{"points":3}');
    controller.respond(FIRST_ITEM, RESPONSE, undefined, '{"points":4}');
    await firstSnapshot(controller, ({ saves }) => saves[RESPONSE] === "saved");
    expect(kernel.received.at(-1)).toMatchObject({
      responses: { RESPONSE: CHOICE_B },
      states: { RESPONSE: '{"points":4}' },
    });
    expect(controller.snapshot.responses).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    controller.close();
  }
});

test("a state held on the device is shown over the kernel's when the attempt is opened again", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("held-state");
  const first = await kernel.open(store);
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B, '{"points":3}');
  await firstSnapshot(
    first,
    (snapshot) => snapshot.saves[RESPONSE] === "saved",
  );
  kernel.online = false;
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_C, '{"points":4}');
  await firstSnapshot(first, (snapshot) => snapshot.saves[RESPONSE] === "held");
  first.close();

  kernel.online = true;
  kernel.hold();
  const second = await kernel.open(store);
  try {
    expect(second.snapshot.states).toEqual({ RESPONSE: '{"points":4}' });
  } finally {
    kernel.release();
    second.close();
  }
});

test("a save the kernel does not answer is sent again once the request times out", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("unanswered"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    await pass(REQUEST_TIMEOUT_MILLISECONDS);
    expect(kernel.abortedChanges).toBe(1);
    // The first pause before a request is sent again is one second.
    await pass(1000);
    await kernel.receiving(2);
    expect(kernel.received[1]?.save).toBe(kernel.received[0]?.save);
    kernel.release();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response the device does not hold */
test("responses the device keeps failing to hold are reported as the failure and saved all the same", async () => {
  const kernel = new ScriptedKernel();
  const failure = new Error("the device's quota is exceeded");
  const memory = memoryStore();
  const store: SaveStore = {
    put: () => Promise.reject(failure),
    update: () => Promise.reject(failure),
    list: (attempt) => memory.list(attempt),
    clear: () => Promise.reject(failure),
  };
  const controller = await kernel.open(store);
  try {
    // The first save is on its way when the second is given, so the second
    // waits in the queue.
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    expect(
      (
        await firstSnapshot(
          controller,
          (snapshot) => snapshot.failure !== undefined,
        )
      ).failure,
    ).toBe(failure);
    expect(controller.snapshot.saves).toEqual({ RESPONSE: "accepted" });
    await firstSnapshot(controller, (snapshot) => snapshot.hasUnstored);
    kernel.release();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(controller.snapshot.hasUnstored).toBe(false);
    expect(kernel.received.map((save) => save.responses)).toEqual([
      { RESPONSE: CHOICE_B },
      { RESPONSE: CHOICE_C },
    ]);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_C });
    expect(controller.snapshot.failure).toBe(failure);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Store slow to take a response */
test("a response that the device has not taken within a second is not said to be held until it has", async () => {
  const kernel = new ScriptedKernel();
  const memory = memoryStore();
  const writing = Promise.withResolvers<undefined>();
  const controller = await kernel.open({
    ...memory,
    async put(save) {
      await writing.promise;
      return memory.put(save);
    },
  });
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(controller.snapshot.hasUnstored).toBe(false);
    await firstSnapshot(controller, (snapshot) => snapshot.hasUnstored);
    writing.resolve(undefined);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "held",
    );
    expect(controller.snapshot.hasUnstored).toBe(false);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#New candidate session token on a device that is full */
test("a response that the device did not take is saved by the controller opened after the one it was given to, and by no other", async () => {
  const kernel = new ScriptedKernel();
  const memory = memoryStore();
  const store: SaveStore = {
    ...memory,
    put: () => Promise.reject(new Error("the device's quota is exceeded")),
  };
  const before = await kernel.open(store);
  kernel.hold();
  before.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await firstSnapshot(before, (snapshot) => snapshot.hasUnstored);
  before.close();

  const alone = await kernel.open(store);
  expect(alone.snapshot.isHolding).toBe(false);
  alone.close();

  const after = await kernel.open(store, undefined, before);
  try {
    expect(after.snapshot.responses).toEqual({ RESPONSE: CHOICE_B });
    await firstSnapshot(after, (snapshot) => snapshot.hasUnstored);
    kernel.release();
    await firstSnapshot(
      after,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(after.snapshot.hasUnstored).toBe(false);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    after.close();
  }
});

/** player/attempt-controller#Response before an item is shown */
test("a response given while no item is on screen is refused, and nothing is held or sent", async () => {
  const kernel = new ScriptedKernel();
  kernel.completed = true;
  const store = memoryStore();
  const controller = await kernel.open(store);
  try {
    expect(controller.snapshot.item).toBeUndefined();
    expect(() => {
      controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    }).toThrow(ItemNotOnScreenError);
    expect(controller.snapshot.responses).toEqual({});
    expect(await store.list(controller.snapshot.attempt)).toEqual({
      saves: [],
      unreadable: 0,
    });
    expect(kernel.received).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Save refused by an intermediary */
test("a save a proxy refuses without a problem document stays held and is not sent again while the attempt is open, and the save after it is sent", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const store = storeForEnvironment("proxy-refuses");
  const controller = await kernel.open(store);
  const uploads = () =>
    kernel.routes.filter((route) => route.endsWith("/files")).length;
  try {
    kernel.proxy = { route: "files", status: 413 };
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    const failed = await firstSnapshot(
      controller,
      (snapshot) => snapshot.failure !== undefined,
    );
    expect(failed.failure).toBeInstanceOf(UnexpectedResponseError);
    expect(failed.failure).toMatchObject({ status: 413 });
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    // Ten minutes hold every pause before a request is sent again, up to
    // the longest, many times over.
    await pass(600_000);
    expect(uploads()).toBe(1);
    expect(controller.snapshot.saves[REPORT]).toBe("held");
    expect(kernel.recorded).toEqual({
      RESPONSE: CHOICE_B,
      REPORT: { base: null },
    });
  } finally {
    controller.close();
  }
  // Once the attempt reopens, the file is sent again.
  kernel.proxy = undefined;
  const reopened = await kernel.open(store);
  try {
    await firstSnapshot(
      reopened,
      (snapshot) => snapshot.saves[REPORT] === "saved",
    );
    expect(uploads()).toBe(2);
  } finally {
    reopened.close();
  }
});

/**
 * player/shell#Proxy busy for a moment
 * player/attempt-controller#Save turned away for now
 * player/attempt-controller#Save behind a captive portal
 * player/attempt-controller#Time to wait given
 */
test.each([
  {
    status: 408,
    retryAfter: undefined,
    sentAfter: [1000, 2000],
    isBusy: false,
  },
  // The page of a captive portal, whose device has no connection.
  {
    status: 200,
    retryAfter: undefined,
    sentAfter: [1000, 2000],
    isBusy: false,
  },
  { status: 429, retryAfter: undefined, sentAfter: [1000, 2000], isBusy: true },
  { status: 429, retryAfter: "5", sentAfter: [6000, 7000], isBusy: true },
  { status: 503, retryAfter: "5", sentAfter: [6000, 7000], isBusy: true },
  // No answer waits longer than a minute besides its pause.
  {
    status: 429,
    retryAfter: "3600",
    sentAfter: [61_000, 62_000],
    isBusy: true,
  },
])(
  "a save an intermediary answers with $status, and Retry-After $retryAfter, is sent again until it is saved",
  async ({ status, retryAfter, sentAfter, isBusy }) => {
    vi.useFakeTimers();
    const kernel = new ScriptedKernel();
    kernel.endsWaits = true;
    const controller = await kernel.open(storeForEnvironment("turned-away"));
    try {
      kernel.proxy = {
        route: "responses",
        status,
        ...(retryAfter === undefined ? {} : { retryAfter }),
      };
      controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
      await vi.waitFor(() => expect(kernel.proxiedAt).toHaveLength(1), {
        timeout: MAX_WAIT_MILLISECONDS,
      });
      await pass(sentAfter[0] ?? 0);
      expect(kernel.proxiedAt).toHaveLength(2);
      expect(controller.snapshot.saves).toEqual({ RESPONSE: "held" });
      expect(controller.snapshot.isUnavailable).toBe(isBusy);
      expect(controller.snapshot.isConnected).toBe(status !== 200);
      kernel.proxy = undefined;
      await pass(sentAfter[1] ?? 0);
      const { failure } = await firstSnapshot(
        controller,
        (snapshot) => snapshot.saves[RESPONSE] === "saved",
      );
      expect(pauses([...kernel.proxiedAt, ...kernel.receivedAt])).toEqual(
        sentAfter,
      );
      expect(failure).toBeUndefined();
      expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
    } finally {
      controller.close();
    }
  },
);

/**
 * player/attempt-controller#Time to wait the kernel gives
 */
test("a save the kernel cannot take for now is sent again after its Retry-After, and the snapshot says so until it is saved", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("unavailable"));
  try {
    kernel.unavailable = { route: "responses", retryAfter: "10" };
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(controller, (snapshot) => snapshot.isUnavailable);
    expect(controller.snapshot).toMatchObject({
      isConnected: true,
      saves: { RESPONSE: "held" },
    });
    await pass(11_000);
    expect(kernel.unavailableAt).toHaveLength(2);
    expect(controller.snapshot.isUnavailable).toBe(true);
    kernel.unavailable = undefined;
    await pass(12_000);
    const { isUnavailable } = await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(pauses([...kernel.unavailableAt, ...kernel.receivedAt])).toEqual([
      11_000, 12_000,
    ]);
    expect(isUnavailable).toBe(false);
  } finally {
    controller.close();
  }
});

/**
 * player/attempt-controller#Answer given while the tenant is suspended
 */
test("an answer given while the operator suspends the tenant is held, and saved once the tenant is reinstated", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("tenant-suspended"));
  try {
    kernel.isTenantSuspended = true;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await pass(300_000);
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      saves: { RESPONSE: "held" },
      isTenantSuspended: true,
      hasRefused: false,
      failure: undefined,
    });
    kernel.isTenantSuspended = false;
    await pass(30_000);
    expect(controller.snapshot).toMatchObject({
      saves: { RESPONSE: "saved" },
      isTenantSuspended: false,
      failure: undefined,
    });
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response the kernel lacks */
test("the snapshot exposes that the kernel lacks a response it refused, also once the candidate has left the item, until it is given again", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("lacks"));
  try {
    kernel.refusal = TOO_MANY_CHOICES;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    await firstSnapshot(controller, (snapshot) => snapshot.hasRefused);
    kernel.refusal = undefined;
    kernel.takesItemsLeft = true;
    await controller.navigate({ move: "next" });
    expect(controller.snapshot).toMatchObject({
      hasRefused: true,
      refusedItems: [FIRST_ITEM],
    });
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(controller, (snapshot) => !snapshot.hasRefused);
    expect(controller.snapshot.refusedItems).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response that cannot be given again */
test.each(["awaiting_opening", "awaiting_stage", "item_not_open"] as const)(
  "an item whose response the kernel refuses as %s is not exposed as one that takes it again",
  async (code) => {
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(storeForEnvironment(`over-${code}`));
    try {
      kernel.refusal = { ...ITEM_NOT_OPEN, code };
      controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
      const refused = await firstSnapshot(
        controller,
        (snapshot) => snapshot.hasRefused,
      );
      expect(refused.refusedItems).toEqual([]);
    } finally {
      controller.close();
    }
  },
);

/** player/attempt-controller#Response that cannot be given again */
test("an item left behind for good is no longer exposed as one that takes a refused response again", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("left-behind"));
  try {
    kernel.refusal = TOO_MANY_CHOICES;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    const refused = await firstSnapshot(
      controller,
      (snapshot) => snapshot.hasRefused,
    );
    expect(refused.refusedItems).toEqual([FIRST_ITEM]);
    kernel.refusal = undefined;
    kernel.closesItemsLeft = true;
    await controller.navigate({ move: "next" });
    expect(controller.snapshot).toMatchObject({
      hasRefused: true,
      refusedItems: [],
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response held for an item left */
test("the snapshot shows that a response is held for an item the candidate has left", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const controller = await kernel.open(storeForEnvironment("held-left"));
  try {
    expect(controller.snapshot.isHolding).toBe(false);
    kernel.proxy = { route: "files", status: 413 };
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.failure !== undefined,
    );
    kernel.move(SECOND_ITEM, "moved");
    const moved = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
    expect(moved.saves).toEqual({});
    expect(moved.isHolding).toBe(true);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response for another item */
test("a response given for an item the attempt controller has not shown is refused, and nothing is held or sent", async () => {
  const kernel = new ScriptedKernel();
  const store = memoryStore();
  const controller = await kernel.open(store);
  try {
    expect(() => {
      controller.respond(SECOND_ITEM, RESPONSE, CHOICE_B);
    }).toThrow(ItemNotOnScreenError);
    expect(controller.snapshot.responses).toEqual({ RESPONSE: { base: null } });
    expect(controller.snapshot.saves).toEqual({});
    expect(await store.list(controller.snapshot.attempt)).toEqual({
      saves: [],
      unreadable: 0,
    });
    expect(kernel.received).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response for an item left */
test("a response given for an item the candidate has left is held and saved, and changes nothing shown of the item on screen", async () => {
  const kernel = new ScriptedKernel();
  kernel.takesItemsLeft = true;
  const controller = await movedOn(kernel, storeForEnvironment("item-left"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(controller.snapshot).toMatchObject({
      responses: { RESPONSE: { base: null } },
      saves: {},
      isHolding: true,
    });
    kernel.release();
    await firstSnapshot(controller, (snapshot) => !snapshot.isHolding);
    expect(kernel.recorded).toEqual({ RESPONSE: CHOICE_B });
    expect(controller.snapshot.refusals).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Response for an item left and closed */
test("a response given for an item that closed as the candidate left it is refused by the kernel, and the refusal exposed", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("item-closed");
  const controller = await movedOn(kernel, store);
  try {
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    const { refusals, brokenConstraints } = await firstSnapshot(
      controller,
      (snapshot) => snapshot.refusals.length === 1,
    );
    expect(refusals).toEqual([
      {
        item: FIRST_ITEM,
        response: RESPONSE,
        value: CHOICE_B,
        problem: ITEM_NOT_OPEN,
      },
    ]);
    expect(brokenConstraints).toEqual({});
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});
