/**
 * Answers to one question given on two devices, or in two pages of one, of
 * which the one given last is to stay.
 */
import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { expect, test, vi } from "vitest";

import type { AttemptController, SaveStore, Snapshot } from "../src/index.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B, CHOICE_C, REPORT, REPORTED_PDF } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  FILE,
  FIRST_ITEM,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
} from "./scripted-kernel.ts";

takeWholePauses();

const CHOICE_D = { base: { identifier: "ChoiceD" } };

const isHeld = ({ saves }: Snapshot) => saves[RESPONSE] === "held";
const holdsNothing = ({ isHolding }: Snapshot) => !isHolding;

/** The responses to {@link RESPONSE} that `kernel` recorded, in order. */
function recorded(kernel: ScriptedKernel): QtiValue[] {
  return kernel.applied.flatMap(({ responses }) => responses[RESPONSE] ?? []);
}

/**
 * Answers the first question with each of `given` in turn, without a
 * connection, on a device that holds its saves in `store`, whose page then
 * closes.
 */
async function answerOffline(
  kernel: ScriptedKernel,
  store: SaveStore,
  ...given: QtiValue[]
): Promise<void> {
  const page = await kernel.open(store);
  kernel.online = false;
  for (const value of given) {
    page.respond(FIRST_ITEM, RESPONSE, value);
  }
  await firstSnapshot(page, isHeld);
  page.close();
  kernel.online = true;
}

/** The snapshot once the attempt is opened again and holds nothing. */
async function openedAgain(
  kernel: ScriptedKernel,
  store: SaveStore,
): Promise<Snapshot> {
  const page = await kernel.open(store);
  try {
    const snapshot = await firstSnapshot(page, holdsNothing);
    expect((await store.list(snapshot.attempt)).saves).toEqual([]);
    return snapshot;
  } finally {
    page.close();
  }
}

/** Gives `page` its connection back, and waits until it holds nothing. */
async function reconnected(
  kernel: ScriptedKernel,
  page: AttemptController,
): Promise<Snapshot> {
  kernel.online = true;
  page.reconnect();
  return firstSnapshot(page, holdsNothing);
}

/** player/attempt-controller#Back at the first computer */
test("an answer that the first computer could not send gives way to the one saved from a second, and is told of", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("first-computer");
  await answerOffline(kernel, store, CHOICE_B, CHOICE_C);
  kernel.answerElsewhere(CHOICE_D);
  expect(await openedAgain(kernel, store)).toMatchObject({
    responses: { [RESPONSE]: CHOICE_D },
    saves: {},
    hasRefused: false,
    refusals: [
      {
        item: FIRST_ITEM,
        response: RESPONSE,
        value: CHOICE_C,
        problem: undefined,
      },
    ],
  });
  expect(recorded(kernel)).toEqual([CHOICE_D]);
});

/** player/attempt-controller#Back at the first computer */
test("an answer that goes on from one of an earlier page gives way with it, though a second page gave a state alone between them", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  kernel.isPortable = true;
  const store = storeForEnvironment("state-between");
  const first = await kernel.open(store);
  const second = await kernel.open(store);
  kernel.online = false;
  first.respond(FIRST_ITEM, REPORT, CHOICE_B);
  first.respond(FIRST_ITEM, RESPONSE, CHOICE_B, "first");
  vi.advanceTimersByTime(1000);
  second.respond(FIRST_ITEM, RESPONSE, undefined, "second");
  await expect
    .poll(async () => (await store.list(first.snapshot.attempt)).saves)
    .toHaveLength(3);
  first.close();
  second.close();
  kernel.online = true;
  kernel.answerElsewhere(CHOICE_D, { state: "third" });
  kernel.hold();
  const again = await kernel.open(store);
  try {
    await kernel.receiving(1);
    expect(again.snapshot.responses[RESPONSE]).toEqual(CHOICE_B);
    again.respond(FIRST_ITEM, RESPONSE, CHOICE_C, "fourth");
    kernel.release();
    expect((await firstSnapshot(again, holdsNothing)).refusals).toMatchObject([
      { value: CHOICE_C, problem: undefined },
    ]);
    await expect
      .poll(() => again.snapshot.responses[RESPONSE])
      .toEqual(CHOICE_D);
    expect(recorded(kernel)).toEqual([CHOICE_D]);
  } finally {
    again.close();
  }
});

/** player/attempt-controller#Back at the first computer, at another question */
test("an answer to a question that the candidate has answered and left on a second computer gives way too", async () => {
  const kernel = new ScriptedKernel();
  kernel.takesItemsLeft = true;
  const store = storeForEnvironment("first-computer-moved");
  await answerOffline(kernel, store, CHOICE_B);
  kernel.answerElsewhere(CHOICE_D);
  kernel.move(SECOND_ITEM, "moved");
  expect(await openedAgain(kernel, store)).toMatchObject({
    item: { item: SECOND_ITEM },
    refusals: [{ item: FIRST_ITEM, value: CHOICE_B, problem: undefined }],
  });
  expect(recorded(kernel)).toEqual([CHOICE_D]);
});

/** player/attempt-controller#Question left unanswered on the second computer */
test("an answer that the first computer could not send is sent where the second gave none", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  kernel.takesItemsLeft = true;
  const store = storeForEnvironment("second-gave-none");
  await answerOffline(kernel, store, CHOICE_B);
  kernel.answerElsewhere(CHOICE_D, { response: REPORT });
  kernel.move(SECOND_ITEM, "moved");
  expect((await openedAgain(kernel, store)).refusals).toEqual([]);
  expect(recorded(kernel)).toEqual([CHOICE_B]);
});

/** player/attempt-controller#Page left open without a connection */
test("an answer that an open page could not send for 11 seconds gives way, with what is given on top of it, to one saved from another device", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel();
  const page = await kernel.open(storeForEnvironment("left-open"));
  try {
    kernel.online = false;
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    kernel.answerElsewhere(CHOICE_D);
    vi.advanceTimersByTime(11_000);
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    expect(await reconnected(kernel, page)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_D },
      refusals: [{ value: CHOICE_C, problem: undefined }],
    });
    expect(recorded(kernel)).toEqual([CHOICE_D]);
  } finally {
    page.close();
  }
});

/** player/attempt-controller#Page left open without a connection */
test("what is given on top of an answer that waits gives way with it, though the item has told the page of the other device's by then", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel();
  const page = await kernel.open(storeForEnvironment("on-top"));
  try {
    kernel.hold();
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.answerElsewhere(CHOICE_D);
    kernel.move(FIRST_ITEM, "moved");
    await firstSnapshot(page, ({ item }) => item?.revision === 1);
    vi.advanceTimersByTime(11_000);
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    kernel.release();
    expect(await firstSnapshot(page, holdsNothing)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_D },
      refusals: [{ value: CHOICE_C, problem: undefined }],
    });
    expect(recorded(kernel)).toEqual([CHOICE_D]);
  } finally {
    page.close();
  }
});

/** player/attempt-controller#Page left open without a connection */
test("an answer gives way to one that another device gives while the page looks whether there is any", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("while-looking");
  const looking = Promise.withResolvers<undefined>();
  const looked = Promise.withResolvers<undefined>();
  const page = await kernel.open({
    ...store,
    async list(attempt) {
      if (kernel.received.length > 0) {
        looking.resolve(undefined);
        await looked.promise;
      }
      return store.list(attempt);
    },
  });
  try {
    kernel.dropsAcknowledgments = true;
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.dropsAcknowledgments = false;
    vi.advanceTimersByTime(11_000);
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    page.reconnect();
    await looking.promise;
    kernel.answerElsewhere(CHOICE_D);
    kernel.move(FIRST_ITEM, "moved");
    await firstSnapshot(page, ({ item }) => item?.revision === 2);
    looked.resolve(undefined);
    expect(await firstSnapshot(page, holdsNothing)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_D },
      refusals: [{ value: CHOICE_C, problem: undefined }],
    });
    expect(recorded(kernel)).toEqual([CHOICE_B, CHOICE_D]);
  } finally {
    page.close();
  }
});

/** player/attempt-controller#Answer given just now */
test("an answer given just now takes the place of one of another device, of which the page knows nothing", async () => {
  const kernel = new ScriptedKernel();
  const page = await kernel.open(storeForEnvironment("just-now"));
  try {
    kernel.answerElsewhere(CHOICE_D);
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(await firstSnapshot(page, holdsNothing)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_B },
      refusals: [],
    });
    expect(recorded(kernel)).toEqual([CHOICE_D, CHOICE_B]);
  } finally {
    page.close();
  }
});

/** player/attempt-controller#Answer given just now after a state without a response */
test("an answer given just now takes the place of one of another device, though the page has long held a state given alone", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel();
  kernel.isPortable = true;
  const page = await kernel.open(storeForEnvironment("just-now-on-a-state"));
  try {
    kernel.online = false;
    page.respond(FIRST_ITEM, RESPONSE, undefined, "first");
    vi.advanceTimersByTime(11_000);
    kernel.answerElsewhere(CHOICE_D, { state: "second" });
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B, "third");
    expect(await reconnected(kernel, page)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_B },
      states: { [RESPONSE]: "third" },
      refusals: [],
    });
    expect(recorded(kernel)).toEqual([CHOICE_D, CHOICE_B]);
  } finally {
    page.close();
  }
});

/** player/attempt-controller#Answer given just now after a state without a response */
test("an answer given on top of one of another device takes its place, however long it waits, though the page holds a state given alone before", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  kernel.isPortable = true;
  const store = storeForEnvironment("on-top-with-a-state");
  const page = await kernel.open(store);
  const { attempt } = page.snapshot;
  kernel.online = false;
  page.respond(FIRST_ITEM, REPORT, CHOICE_B);
  page.respond(FIRST_ITEM, RESPONSE, undefined, "first");
  await expect
    .poll(async () => (await store.list(attempt)).saves)
    .toHaveLength(2);
  page.close();
  kernel.online = true;
  kernel.answerElsewhere(CHOICE_D, { state: "second" });
  kernel.hold();
  const again = await kernel.open(store);
  try {
    await kernel.receiving(1);
    expect(again.snapshot.responses[RESPONSE]).toEqual(CHOICE_D);
    vi.useFakeTimers({ toFake: ["Date"] });
    again.respond(FIRST_ITEM, RESPONSE, CHOICE_C, "third");
    vi.advanceTimersByTime(11_000);
    kernel.release();
    expect(await firstSnapshot(again, holdsNothing)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_C },
      refusals: [],
    });
    expect(recorded(kernel)).toEqual([CHOICE_D, CHOICE_C]);
  } finally {
    again.close();
  }
});

/** player/attempt-controller#Acknowledgement lost before a later answer */
test("an answer given after one that the kernel took, and whose acknowledgement was lost, is sent, however long it waits", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel();
  const page = await kernel.open(storeForEnvironment("lost-before-later"));
  try {
    kernel.dropsAcknowledgments = true;
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.dropsAcknowledgments = false;
    kernel.online = false;
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    vi.advanceTimersByTime(11_000);
    expect(await reconnected(kernel, page)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_C },
      refusals: [],
    });
    expect(recorded(kernel)).toEqual([CHOICE_B, CHOICE_C]);
  } finally {
    page.close();
  }
});

/** player/attempt-controller#Acknowledgement lost before a later answer */
test("an answer given after one that is acknowledged late is sent, though another device has changed the question since", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const page = await kernel.open(storeForEnvironment("acknowledged-late"));
  try {
    kernel.dropsAcknowledgments = true;
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    kernel.dropsAcknowledgments = false;
    kernel.answerElsewhere(CHOICE_D, { response: REPORT });
    kernel.hold();
    page.reconnect();
    await kernel.receiving(2);
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
    vi.advanceTimersByTime(11_000);
    kernel.release();
    expect(await firstSnapshot(page, holdsNothing)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_C },
      refusals: [],
    });
    expect(recorded(kernel)).toEqual([CHOICE_B, CHOICE_C]);
  } finally {
    page.close();
  }
});

/** player/attempt-controller#Acknowledgement lost before a later answer */
test("such an answer is sent as the attempt is opened again, too", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("lost-before-closed");
  const page = await kernel.open(store);
  kernel.dropsAcknowledgments = true;
  page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await kernel.receiving(1);
  kernel.dropsAcknowledgments = false;
  kernel.online = false;
  page.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
  await firstSnapshot(page, isHeld);
  page.close();
  kernel.online = true;
  expect((await openedAgain(kernel, store)).refusals).toEqual([]);
  expect(recorded(kernel)).toEqual([CHOICE_B, CHOICE_C]);
});

/** player/attempt-controller#Earlier answer sent by another page */
test("an answer that the device did not take is sent by the controller opened after its own, though another page has sent the one before it", async () => {
  const kernel = new ScriptedKernel();
  const stored = storeForEnvironment("sent-by-another-page");
  let isFull = false;
  const store: SaveStore = {
    ...stored,
    put: (save) =>
      isFull
        ? Promise.reject(new Error("the device's quota is exceeded"))
        : stored.put(save),
  };
  const before = await kernel.open(store);
  kernel.online = false;
  before.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
  await firstSnapshot(before, isHeld);
  isFull = true;
  before.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
  await firstSnapshot(before, ({ hasUnstored }) => hasUnstored);
  kernel.online = true;
  await openedAgain(kernel, stored);
  expect(recorded(kernel)).toEqual([CHOICE_B]);
  before.close();

  const after = await kernel.open(store, undefined, before);
  try {
    expect(await firstSnapshot(after, holdsNothing)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_C },
      refusals: [],
    });
    expect(recorded(kernel)).toEqual([CHOICE_B, CHOICE_C]);
  } finally {
    after.close();
  }
});

/** player/attempt-controller#Hesitation between two answers */
test("of two answers hesitated between without a connection, neither takes the place of the first given on another device", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("hesitation");
  await answerOffline(kernel, store, CHOICE_B, CHOICE_C);
  kernel.answerElsewhere(CHOICE_B);
  expect(await openedAgain(kernel, store)).toMatchObject({
    responses: { [RESPONSE]: CHOICE_B },
    refusals: [{ value: CHOICE_C, problem: undefined }],
  });
  expect(recorded(kernel)).toEqual([CHOICE_B]);
});

/** player/attempt-controller#Same answer on both devices */
test("the same answer given on both devices is told of as none lost", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("same-answer");
  await answerOffline(kernel, store, CHOICE_B);
  kernel.answerElsewhere(CHOICE_B);
  expect(await openedAgain(kernel, store)).toMatchObject({
    responses: { [RESPONSE]: CHOICE_B },
    refusals: [],
  });
});

/** player/attempt-controller#File of the same name on both devices */
test("a file that the first computer could not send gives way to one of the same name and type from a second", async () => {
  const kernel = new ScriptedKernel();
  const store = storeForEnvironment("file-elsewhere");
  await answerOffline(kernel, store, REPORTED_PDF);
  const { name, mime } = REPORTED_PDF.base.file;
  const other = { base: { file: { name, mime, id: FILE } } };
  kernel.answerElsewhere(other);
  expect(await openedAgain(kernel, store)).toMatchObject({
    responses: { [RESPONSE]: other },
    refusals: [{ item: FIRST_ITEM, problem: undefined }],
  });
  expect(kernel.uploads).toEqual([]);
});

/** player/attempt-controller#Portable custom interaction answered on both devices */
test("the answer of a portable custom interaction gives way with its state", async () => {
  const kernel = new ScriptedKernel();
  kernel.isPortable = true;
  const store = storeForEnvironment("portable-elsewhere");
  const page = await kernel.open(store);
  kernel.online = false;
  page.respond(FIRST_ITEM, RESPONSE, CHOICE_B, "first");
  await firstSnapshot(page, isHeld);
  page.close();
  kernel.online = true;
  kernel.answerElsewhere(CHOICE_D, { state: "second" });
  const again = await kernel.open(store);
  try {
    expect(
      await firstSnapshot(
        again,
        (snapshot) => snapshot.states[RESPONSE] === "second",
      ),
    ).toMatchObject({
      responses: { [RESPONSE]: CHOICE_D },
      refusals: [{ value: CHOICE_B, problem: undefined }],
    });
    expect(recorded(kernel)).toEqual([CHOICE_D]);
  } finally {
    again.close();
  }
});

/** player/attempt-controller#State without a response gives way */
test("a state given alone gives way to an answer of another device, and nothing is told", async () => {
  const kernel = new ScriptedKernel();
  kernel.isPortable = true;
  const store = storeForEnvironment("state-elsewhere");
  const page = await kernel.open(store);
  const { attempt } = page.snapshot;
  kernel.online = false;
  page.respond(FIRST_ITEM, RESPONSE, undefined, "first");
  await expect
    .poll(async () => (await store.list(attempt)).saves)
    .toHaveLength(1);
  page.close();
  kernel.online = true;
  kernel.answerElsewhere(CHOICE_D, { state: "second" });
  const again = await kernel.open(store);
  try {
    await expect
      .poll(async () => (await store.list(attempt)).saves)
      .toEqual([]);
    expect(again.snapshot).toMatchObject({
      responses: { [RESPONSE]: CHOICE_D },
      states: { [RESPONSE]: "second" },
      refusals: [],
    });
    expect(recorded(kernel)).toEqual([CHOICE_D]);
  } finally {
    again.close();
  }
});

/** player/attempt-controller#Answers of two open pages of one device */
test.each([
  ["first", [CHOICE_B, CHOICE_C]],
  ["last", [CHOICE_C]],
] as const)(
  "of the answers given offline in two open pages of one device, the one given last is recorded where it is sent %s",
  async (order, expected) => {
    vi.useFakeTimers({ toFake: ["Date"] });
    const kernel = new ScriptedKernel();
    const store = storeForEnvironment(`two-open-pages-${order}`);
    const pages = [await kernel.open(store), await kernel.open(store)] as const;
    const [earlier, later] = pages;
    try {
      kernel.online = false;
      earlier.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
      await firstSnapshot(earlier, isHeld);
      vi.advanceTimersByTime(1000);
      later.respond(FIRST_ITEM, RESPONSE, CHOICE_C);
      await firstSnapshot(later, isHeld);
      vi.advanceTimersByTime(11_000);
      for (const page of order === "first" ? pages : pages.toReversed()) {
        kernel.online = true;
        expect(await reconnected(kernel, page)).toMatchObject({
          responses: {
            [RESPONSE]:
              page === earlier && order === "first" ? CHOICE_B : CHOICE_C,
          },
        });
        kernel.online = false;
      }
      expect(recorded(kernel)).toEqual(expected);
      expect((await store.list(earlier.snapshot.attempt)).saves).toEqual([]);
    } finally {
      earlier.close();
      later.close();
    }
  },
);

/** player/attempt-controller#Another response of the item changed on another device */
test("the acknowledgement of an answer shows what another device has answered beside it", async () => {
  const other = "OTHER" as ResponseId;
  const kernel = new ScriptedKernel([RESPONSE, other]);
  const page = await kernel.open(storeForEnvironment("beside"));
  try {
    kernel.answerElsewhere(CHOICE_D, { response: other });
    page.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(await firstSnapshot(page, holdsNothing)).toMatchObject({
      responses: { [RESPONSE]: CHOICE_B, [other]: CHOICE_D },
    });
  } finally {
    page.close();
  }
});
