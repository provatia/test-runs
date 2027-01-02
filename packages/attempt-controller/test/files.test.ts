import type { ResponseId } from "@provatia/kernel-client";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

import { fileMember } from "../src/file-response.ts";
import { memoryStore, type Snapshot } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B, PDF, REPORT, REPORTED_PDF } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  FILE,
  FIRST_ITEM,
  ITEM_NOT_OPEN,
  itemRetrievals,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
  stateRequests,
} from "./scripted-kernel.ts";

takeWholePauses();

/** The response of a second upload interaction of an item. */
const SECOND_REPORT = "REPORT2" as ResponseId;

/** How often `kernel` was asked for the file {@link FILE}. */
function downloads(kernel: ScriptedKernel): number {
  return kernel.routes.filter((route) => route.endsWith(`/files/${FILE}`))
    .length;
}

test("a file a response holds is uploaded, and sent again as the same request when its acknowledgement is lost", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(storeForEnvironment("upload-again"));
  try {
    kernel.dropsAcknowledgments = true;
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await vi.waitFor(() => expect(kernel.uploads).toHaveLength(1), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.dropsAcknowledgments = false;
    // The first pause before a request is sent again.
    await pass(1000);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[REPORT] === "saved",
    );
    const [first, second] = kernel.uploads;
    expect(kernel.uploads).toHaveLength(2);
    expect(first).toMatchObject({
      response: REPORT,
      revision: 0,
      name: "report.pdf",
      type: "application/pdf",
    });
    expect({ ...second, file: undefined }).toEqual({
      ...first,
      file: undefined,
    });
    expect(await first?.file.text()).toBe(PDF);
    expect(kernel.received).toEqual([]);
    expect(kernel.recorded).toEqual({
      REPORT: {
        base: {
          file: { mime: "application/pdf", name: "report.pdf", id: FILE },
        },
      },
    });
    // The file response the kernel recorded, with the bytes given.
    expect(controller.snapshot.responses).toEqual({
      REPORT: {
        base: {
          file: {
            mime: "application/pdf",
            name: "report.pdf",
            id: FILE,
            data: btoa(PDF),
          },
        },
      },
    });
  } finally {
    controller.close();
  }
});

test("a file held while offline is uploaded when the attempt is opened again", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const store = storeForEnvironment("file-offline");
  const first = await kernel.open(store);
  kernel.online = false;
  first.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
  await firstSnapshot(first, (snapshot) => snapshot.saves[REPORT] === "held");
  first.close();

  kernel.online = true;
  const second = await kernel.open(store);
  try {
    expect(second.snapshot.responses).toEqual({ REPORT: REPORTED_PDF });
    await firstSnapshot(
      second,
      (snapshot) => snapshot.saves[REPORT] === "saved",
    );
    expect(kernel.uploads).toHaveLength(1);
    expect(await kernel.uploads[0]?.file.text()).toBe(PDF);
  } finally {
    second.close();
  }
});

/** player/attempt-controller#State with a file */
test("the state of the interaction that gives a file is sent with it", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(storeForEnvironment("file-state"));
  try {
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF, "cut 5.0");
    await expect
      .poll(() => kernel.uploads.map(({ state }) => state))
      .toEqual(["cut 5.0"]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Other question answered while a file is sent */
test("an answer to another question does not end the upload of a file", async () => {
  const kernel = new ScriptedKernel([REPORT, RESPONSE]);
  const controller = await kernel.open(storeForEnvironment("other-question"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await expect.poll(() => kernel.uploads).toHaveLength(1);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(kernel.abortedChanges).toBe(0);
    expect(kernel.uploads).toHaveLength(1);
    expect(kernel.recorded).toMatchObject({
      [REPORT]: { base: { file: { name: "report.pdf" } } },
      [RESPONSE]: CHOICE_B,
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#File on its way as the page is shown again */
test("a file on its way to the kernel, or from it, as the page is shown again goes on, and is not sent from its start again", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(storeForEnvironment("file-goes-on"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await expect.poll(() => kernel.uploads).toHaveLength(1);
    controller.reconnect();
    await expect.poll(() => stateRequests(kernel).waiting).toBe(2);
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(kernel.uploads).toHaveLength(1);

    const shown = Promise.withResolvers<undefined>();
    const send = kernel.fetch;
    vi.spyOn(kernel, "fetch").mockImplementation(async (input, init) => {
      const answer = await send(input, init);
      await shown.promise;
      init?.signal?.throwIfAborted();
      return answer;
    });
    const bytes = controller.file(FILE);
    await expect.poll(() => downloads(kernel)).toBe(1);
    controller.reconnect();
    shown.resolve(undefined);
    await bytes;
    expect(downloads(kernel)).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#File taken back while it is sent */
test("a file taken back while it is sent is sent no more, and the kernel records that the response is empty", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const store = storeForEnvironment("file-taken-back");
  const controller = await kernel.open(store);
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await expect.poll(() => kernel.uploads).toHaveLength(1);
    controller.respond(FIRST_ITEM, REPORT, { base: null });
    await kernel.receiving(1);
    expect(kernel.abortedChanges).toBe(1);
    kernel.release();
    await firstSnapshot(controller, (snapshot) => !snapshot.isHolding);
    expect(kernel.recorded).toEqual({ REPORT: { base: null } });
    expect(controller.snapshot).toMatchObject({
      saves: { [REPORT]: "saved" },
      hasRefused: false,
      failure: undefined,
    });
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Two files given without a connection */
test("of two files given in turn without a connection, the second alone is sent once it returns", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(storeForEnvironment("file-replaced"));
  try {
    kernel.online = false;
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    const later = { mime: "text/plain", name: "later.txt", data: btoa("2") };
    controller.respond(FIRST_ITEM, REPORT, { base: { file: later } });
    kernel.online = true;
    controller.reconnect();
    await firstSnapshot(controller, (snapshot) => !snapshot.isHolding);
    expect(kernel.uploads.map(({ name }) => name)).toEqual(["later.txt"]);
  } finally {
    controller.close();
  }
});

test("a file whose write to the device ends once the controller is closed is not sent, and stays held", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([REPORT]);
  const memory = memoryStore();
  let write: () => void = () => undefined;
  const controller = await kernel.open({
    ...memory,
    async put(save) {
      await memory.put(save);
      await new Promise<void>((resolve) => {
        write = resolve;
      });
    },
  });
  const { attempt } = controller.snapshot;
  kernel.suspend(91);
  await firstSnapshot(controller, ({ state }) => state === "suspended");
  controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
  await expect
    .poll(async () => (await memory.list(attempt)).saves)
    .toHaveLength(1);
  controller.close();
  kernel.resume();
  write();
  await pass(100);
  expect(kernel.uploads).toEqual([]);
  expect((await memory.list(attempt)).saves).toHaveLength(1);
});

/** player/attempt-controller#Question whose time ends while its file is sent */
test("a question whose time ends while its file is sent gives way at once to the next, whose answers do not wait for the file", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const store = storeForEnvironment("file-out-of-time");
  const controller = await kernel.open(store);
  try {
    kernel.closesItemsLeft = true;
    kernel.hold();
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await expect.poll(() => kernel.uploads).toHaveLength(1);
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    await firstSnapshot(controller, ({ item }) => item?.item === SECOND_ITEM);
    expect(kernel.abortedChanges).toBe(1);
    controller.respond(SECOND_ITEM, REPORT, { base: null });
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(controller.snapshot).toMatchObject({
      saves: { [REPORT]: "saved" },
      refusals: [
        {
          item: FIRST_ITEM,
          response: REPORT,
          problem: { code: "item_not_open" },
        },
      ],
      failure: undefined,
    });
    expect(kernel.uploads).toHaveLength(1);
    expect((await store.list(controller.snapshot.attempt)).saves).toEqual([]);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Files that wait as the time ends */
test("files that wait behind an answer as the time of their question ends are not sent, and neither the next question nor its answers wait for them", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT, SECOND_REPORT]);
  const store = storeForEnvironment("files-waiting");
  const controller = await kernel.open(store);
  try {
    kernel.closesItemsLeft = true;
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    controller.respond(FIRST_ITEM, SECOND_REPORT, REPORTED_PDF);
    await kernel.receiving(1);
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    kernel.release();
    // An upload would take minutes.
    kernel.hold();
    await firstSnapshot(controller, ({ item }) => item?.item === SECOND_ITEM);
    controller.respond(SECOND_ITEM, RESPONSE, CHOICE_B);
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    expect(kernel.uploads).toEqual([]);
    expect(controller.snapshot).toMatchObject({
      saves: { [RESPONSE]: "saved" },
      refusals: [
        { response: RESPONSE, problem: { code: "item_not_open" } },
        { response: REPORT, problem: { code: "item_not_open" } },
        { response: SECOND_REPORT, problem: { code: "item_not_open" } },
      ],
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Files that wait as the time ends */
test("a file behind an answer that is refused as its question has closed is not sent, though the page has not learned of a move", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const controller = await kernel.open(storeForEnvironment("files-refused"));
  try {
    kernel.refusal = ITEM_NOT_OPEN;
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    const { refusals } = await firstSnapshot(
      controller,
      ({ isHolding }) => !isHolding,
    );
    expect(refusals.map(({ response }) => response)).toEqual([
      RESPONSE,
      REPORT,
    ]);
    expect(kernel.uploads).toEqual([]);
  } finally {
    controller.close();
  }
});

test("a file that waits as the time of another section ends is sent, where its question may still be answered", async () => {
  const kernel = new ScriptedKernel([RESPONSE, REPORT]);
  const controller = await kernel.open(storeForEnvironment("file-still-open"));
  try {
    kernel.takesItemsLeft = true;
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await kernel.receiving(1);
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    await firstSnapshot(controller, ({ item }) => item?.item === SECOND_ITEM);
    kernel.release();
    const { refusals } = await firstSnapshot(
      controller,
      ({ isHolding }) => !isHolding,
    );
    expect(refusals).toEqual([]);
    expect(kernel.uploads).toHaveLength(1);
  } finally {
    controller.close();
  }
});

test("an item retrieved before the kernel has saved the file being sent, and arriving after it, is retrieved again", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(memoryStore());
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await expect.poll(() => kernel.uploads).toHaveLength(1);
    const { promise, resolve } = Promise.withResolvers<undefined>();
    kernel.itemsHeld = promise;
    // A new version at the same item, as when the candidate is given more time.
    kernel.move(FIRST_ITEM, "moved");
    await expect.poll(() => itemRetrievals(kernel)).toBe(2);
    kernel.release();
    await firstSnapshot(controller, ({ isHolding }) => !isHolding);
    resolve(undefined);
    await expect.poll(() => itemRetrievals(kernel)).toBe(3);
    await firstSnapshot(controller, ({ item }) => item?.version === 2);
    expect(fileMember(controller.snapshot.responses[REPORT], "id")).toBe(FILE);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Files that nobody asks for */
test("no file is retrieved until the host asks for its bytes, which the attempt opened again gives too", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const first = await kernel.open(memoryStore());
  first.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
  await firstSnapshot(first, (snapshot) => snapshot.saves[REPORT] === "saved");
  first.close();

  const second = await kernel.open(memoryStore());
  try {
    const held = { mime: "application/pdf", name: "report.pdf", id: FILE };
    expect(second.snapshot.responses).toEqual({
      REPORT: { base: { file: held } },
    });
    expect(downloads(kernel)).toBe(0);
    expect(await (await second.file(FILE)).text()).toBe(PDF);
    expect(downloads(kernel)).toBe(1);
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Item with a file retrieved again */
/** player/attempt-controller#File of an item left */
test("the bytes of a file given are kept while the item is on screen, and those of one asked for with the attempt", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(memoryStore());
  const shownBytes = (snapshot: Snapshot) => {
    const value = snapshot.responses[REPORT];
    return fileMember(value, "data");
  };
  const returned = async () => {
    kernel.move(SECOND_ITEM, "moved");
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
    kernel.move(FIRST_ITEM, "moved");
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === FIRST_ITEM,
    );
  };
  try {
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[REPORT] === "saved",
    );
    await pass(1_800_000);
    expect(itemRetrievals(kernel)).toBe(2);
    expect(shownBytes(controller.snapshot)).toBe(btoa(PDF));
    for (let time = 0; time < 2; time++) {
      await returned();
      expect(shownBytes(controller.snapshot)).toBeUndefined();
      expect(await (await controller.file(FILE)).text()).toBe(PDF);
    }
    expect(downloads(kernel)).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#File the kernel refuses */
test("a file that the kernel refuses, or a proxy in its place, is asked for again as the host asks again", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(memoryStore());
  try {
    await expect(controller.file(FILE)).rejects.toMatchObject({ status: 404 });
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[REPORT] === "saved",
    );
    kernel.proxy = { route: `files/${FILE}`, status: 403 };
    await expect(controller.file(FILE)).rejects.toMatchObject({ status: 403 });
    kernel.proxy = undefined;
    expect(await (await controller.file(FILE)).text()).toBe(PDF);
    expect(downloads(kernel)).toBe(3);
    expect(controller.snapshot.failure).toBeUndefined();
  } finally {
    controller.close();
  }
});
