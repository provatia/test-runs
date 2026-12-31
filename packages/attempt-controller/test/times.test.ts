import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test, vi } from "vitest";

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
  stateRequests,
  still,
  warmUp,
} from "./scripted-kernel.ts";

takeWholePauses();

/** player/attempt-controller#Countdown corrected by the kernel */
test("each timer counts down by the device's clock between responses, and takes the lesser time that a response reports", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(120);
  const controller = await kernel.open(storeForEnvironment("countdown"));
  try {
    expect(controller.snapshot.timers).toEqual(warmUp(120));
    await pass(1000);
    expect(controller.snapshot.timers).toEqual(warmUp(119));
    await pass(29_000);
    kernel.remainingTimes = warmUp(85);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    expect(controller.snapshot.timers).toEqual(warmUp(90));
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(controller.snapshot.timers).toEqual(warmUp(85));
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answer that took long to arrive */
test("an acknowledgement that arrives late leaves the time as it was counted, and time granted since sets it up", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(50);
  const controller = await kernel.open(storeForEnvironment("late-answer"));
  try {
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    await pass(8000);
    kernel.release();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(controller.snapshot.timers).toEqual(warmUp(42));
    kernel.grant(warmUp(642));
    expect(
      (
        await firstSnapshot(
          controller,
          ({ timers }) => (timers[0]?.seconds ?? 0) > 42,
        )
      ).timers,
    ).toEqual(warmUp(642));
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Device that slept */
test("a device whose clock stood still is given the time left at the host's word, once however often it asks", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(120);
  const controller = await kernel.open(storeForEnvironment("slept"));
  try {
    kernel.remainingTimes = warmUp(20);
    controller.reconnect();
    controller.reconnect();
    await firstSnapshot(
      controller,
      ({ timers }) => (timers[0]?.seconds ?? Infinity) <= 20,
    );
    expect(controller.snapshot.timers).toEqual(warmUp(20));
    await pass(0);
    expect(stateRequests(kernel)).toEqual({ atOnce: 1, waiting: 2 });
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Time until the delivery's end */
test("the time until the delivery's end counts down by the device's clock between responses", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.untilDeliveryEnd = 1200;
  const controller = await kernel.open(storeForEnvironment("delivery-end"));
  try {
    expect(controller.snapshot.untilDeliveryEnd).toBe(1200);
    await pass(60_000);
    expect(controller.snapshot.untilDeliveryEnd).toBe(1140);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Time limits that end the attempt before the delivery's end */
test("whether the delivery's end comes first is what the last answer says", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.untilDeliveryEnd = 36_000;
  kernel.deliveryEndComesFirst = false;
  const controller = await kernel.open(storeForEnvironment("comes-first"));
  try {
    expect(controller.snapshot.deliveryEndComesFirst).toBe(false);
    kernel.deliveryEndComesFirst = true;
    kernel.grant(warmUp(36_600));
    await firstSnapshot(controller, ({ timers }) => timers.length > 0);
    expect(controller.snapshot.deliveryEndComesFirst).toBe(true);
  } finally {
    controller.close();
  }
});

test("the snapshot carries the warning minutes the kernel states for the delivery", async () => {
  const kernel = new ScriptedKernel();
  kernel.timeWarningMinutes = 1;
  const controller = await kernel.open(storeForEnvironment("warning"));
  try {
    expect(controller.snapshot.timeWarningMinutes).toBe(1);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Delivery without an end */
test("a delivery without an end exposes no time until one", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("no-delivery-end"));
  try {
    expect(controller.snapshot.untilDeliveryEnd).toBeUndefined();
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Time while a stage is awaited */
test("the timers stand still while the attempt is suspended or awaits a stage, and run on with its question", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(120);
  const controller = await kernel.open(storeForEnvironment("timers-still"));
  try {
    await vi.waitFor(() => expect(kernel.waitingRequests).toBe(1), {
      timeout: MAX_WAIT_MILLISECONDS,
    });
    kernel.suspend();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "suspended",
    );
    await pass(60_000);
    expect(controller.snapshot.timers).toEqual(still(warmUp(120)));
    kernel.resume();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "in_progress",
    );
    kernel.awaitStage();
    await firstSnapshot(controller, (snapshot) => snapshot.isAwaitingStage);
    await pass(60_000);
    expect(controller.snapshot.timers).toEqual(still(warmUp(120)));
    kernel.presentStage(SECOND_ITEM);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.item?.item === SECOND_ITEM,
    );
    await pass(60_000);
    expect(controller.snapshot.timers).toEqual(warmUp(60));
  } finally {
    controller.close();
  }
});
