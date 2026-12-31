import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

import { type Snapshot } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B } from "./given-responses.ts";
import { takeWholePauses } from "./retries.ts";
import {
  FIRST_ITEM,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
} from "./scripted-kernel.ts";

takeWholePauses();

test("an attempt that awaits a stage shows no item and no interaction state, and presents the stage's first item once it arrives", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("awaiting-stage"));
  try {
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B, '{"points":3}');
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    await expect.poll(() => kernel.waitingRequests).toBe(1);
    kernel.awaitStage();
    const awaiting = await firstSnapshot(
      controller,
      (snapshot) => snapshot.isAwaitingStage,
    );
    expect(awaiting).toMatchObject({ state: "in_progress", item: undefined });
    expect(awaiting.states).toEqual({});
    kernel.presentStage(SECOND_ITEM);
    const presented = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item !== undefined,
    );
    expect(presented.isAwaitingStage).toBe(false);
    expect(presented.item?.item).toBe(SECOND_ITEM);
  } finally {
    controller.close();
  }
});

/** The test part the attempts of the tests below await, as it opens. */
const ENGLISH = {
  identifier: "english",
  number: 2,
  title: "Bahasa Inggris",
  opens_at: "2026-12-19T02:25:00Z",
};

test("an attempt whose test part closes before the next opens shows no item, the part awaited, and the seconds until it opens counted down by the device's clock, and presents the part's first item as it opens", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("awaiting-part"));
  try {
    await vi.waitFor(() => expect(kernel.waitingRequests).toBe(1), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.awaitTestPart(ENGLISH, 900);
    const awaiting = await firstSnapshot(
      controller,
      (snapshot) => snapshot.status?.awaiting_test_part !== undefined,
    );
    expect(awaiting).toMatchObject({
      state: "in_progress",
      item: undefined,
      status: { awaiting_test_part: ENGLISH },
      untilOpening: 900,
      failure: undefined,
    });
    await pass(15_000);
    expect(controller.snapshot.untilOpening).toBe(885);
    kernel.openTestPart(SECOND_ITEM);
    const opened = await firstSnapshot(
      controller,
      (snapshot) => snapshot.item !== undefined,
    );
    expect(opened).toMatchObject({
      positionChange: "test_part_opened",
      untilOpening: undefined,
      failure: undefined,
    });
    expect(opened.status?.awaiting_test_part).toBeUndefined();
    expect(opened.item?.item).toBe(SECOND_ITEM);
  } finally {
    controller.close();
  }
});

test("a move that ends a test part before the next opens has the attempt await that part, in progress", async () => {
  const kernel = new ScriptedKernel();
  kernel.awaitedAfterMove = { part: ENGLISH, seconds: 900 };
  const controller = await kernel.open(storeForEnvironment("part-ended"));
  const states: Snapshot["state"][] = [];
  controller.subscribe(({ state }) => {
    states.push(state);
  });
  try {
    await controller.navigate({ move: "end_test_part" });
    expect(states).not.toContain("completed");
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      item: undefined,
      status: { awaiting_test_part: ENGLISH },
    });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Move whose answer is lost */
test("a move whose lost answer ended a test part before the next opens is carried out once, and the attempt awaits that part", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.awaitedAfterMove = { part: ENGLISH, seconds: 900 };
  const controller = await kernel.open(storeForEnvironment("move-awaits-lost"));
  try {
    kernel.dropsAcknowledgments = true;
    const moving = controller.navigate({ move: "end_test_part" });
    await firstSnapshot(controller, (snapshot) => !snapshot.isConnected);
    kernel.dropsAcknowledgments = false;
    await pass(1000);
    await moving;
    expect(kernel.movedFrom.slice(-2)).toEqual([FIRST_ITEM, FIRST_ITEM]);
    expect(controller.snapshot).toMatchObject({
      state: "in_progress",
      item: undefined,
      status: { awaiting_test_part: ENGLISH },
      failure: undefined,
    });
  } finally {
    controller.close();
  }
});

test("the snapshot names the test parts that closed before the attempt started", async () => {
  const kernel = new ScriptedKernel();
  kernel.closedBeforeStart = [
    { identifier: "math", title: "Matematika Dasar", number: 1 },
  ];
  const controller = await kernel.open(storeForEnvironment("parts-closed"));
  try {
    expect(controller.snapshot.status?.test_parts_closed_before_start).toEqual([
      { identifier: "math", title: "Matematika Dasar", number: 1 },
    ]);
  } finally {
    controller.close();
  }
});
