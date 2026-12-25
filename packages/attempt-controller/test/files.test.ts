import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

import { fileData } from "../src/file-response.ts";
import { memoryStore, type Snapshot } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { PDF, REPORT, REPORTED_PDF } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  FILE,
  FIRST_ITEM,
  itemRetrievals,
  ScriptedKernel,
  SECOND_ITEM,
} from "./scripted-kernel.ts";

takeWholePauses();

test("a file a response holds is uploaded, and sent again as the same request when its acknowledgement is lost", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(storeForEnvironment("upload-again"));
  try {
    kernel.dropsAcknowledgments = true;
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await vi.waitFor(
      () => {
        expect(kernel.uploads).toHaveLength(1);
      },
      { timeout: MAX_WAIT_MILLISECONDS },
    );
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

test("a file the kernel holds is shown with its bytes, which are retrieved from the kernel when the attempt is opened again", async () => {
  const kernel = new ScriptedKernel([REPORT]);
  const first = await kernel.open(memoryStore());
  first.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
  await firstSnapshot(first, (snapshot) => snapshot.saves[REPORT] === "saved");
  first.close();

  const second = await kernel.open(memoryStore());
  try {
    await expect
      .poll(() => second.snapshot.responses)
      .toEqual({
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
    expect(kernel.routes).toContain(
      `GET /v1/attempts/${second.snapshot.attempt}/files/${FILE}`,
    );
  } finally {
    second.close();
  }
});

/** player/attempt-controller#Item with a file retrieved again */
/** player/attempt-controller#File of an item left */
test("the bytes of a file are kept while the item that shows it is on screen, and retrieved again when the candidate returns to it", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel([REPORT]);
  const controller = await kernel.open(memoryStore());
  const shownBytes = (snapshot: Snapshot) => {
    const value = snapshot.responses[REPORT];
    return value === undefined ? undefined : fileData(value);
  };
  const downloads = () =>
    kernel.routes.filter((route) => route.endsWith(`/files/${FILE}`)).length;
  try {
    controller.respond(FIRST_ITEM, REPORT, REPORTED_PDF);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[REPORT] === "saved",
    );
    await pass(1_800_000);
    expect(itemRetrievals(kernel)).toBe(2);
    expect(shownBytes(controller.snapshot)).toBe(btoa(PDF));
    expect(downloads()).toBe(0);
    kernel.move(SECOND_ITEM, "moved");
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
    kernel.move(FIRST_ITEM, "moved");
    await firstSnapshot(
      controller,
      (snapshot) => shownBytes(snapshot) === btoa(PDF),
    );
    expect(downloads()).toBe(1);
  } finally {
    controller.close();
  }
});
