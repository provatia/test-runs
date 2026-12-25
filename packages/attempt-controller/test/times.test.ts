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
  warmUp,
} from "./scripted-kernel.ts";

takeWholePauses();

/** player/attempt-controller#Countdown corrected by the kernel */
test("each timer counts down by the device's clock between responses, and takes the remaining time of each response", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(120);
  const controller = await kernel.open(storeForEnvironment("countdown"));
  try {
    expect(controller.snapshot.timers).toEqual(warmUp(120));
    await pass(1000);
    expect(controller.snapshot.timers).toEqual(warmUp(119));
    await pass(29_000);
    kernel.remainingTimes = warmUp(95);
    kernel.hold();
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await kernel.receiving(1);
    expect(controller.snapshot.timers).toEqual(warmUp(90));
    kernel.release();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    expect(controller.snapshot.timers).toEqual(warmUp(95));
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
    const asked = () =>
      kernel.routes.filter((route) => /\/state(\?|$)/.test(route)).length;
    const before = asked();
    controller.reconnect();
    controller.reconnect();
    await firstSnapshot(
      controller,
      ({ timers }) => (timers[0]?.seconds ?? Infinity) <= 20,
    );
    expect(controller.snapshot.timers).toEqual(warmUp(20));
    expect(asked()).toBe(before + 1);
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

test("the timers stand still while the attempt is suspended", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  kernel.remainingTimes = warmUp(120);
  const controller = await kernel.open(storeForEnvironment("timers-suspended"));
  try {
    await vi.waitFor(
      () => {
        expect(kernel.waitingRequests).toBe(1);
      },
      { timeout: MAX_WAIT_MILLISECONDS },
    );
    await pass(10_000);
    kernel.suspend();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.state === "suspended",
    );
    expect(controller.snapshot.timers).toEqual(warmUp(120));
    await pass(60_000);
    expect(controller.snapshot.timers).toEqual(warmUp(120));
  } finally {
    controller.close();
  }
});
