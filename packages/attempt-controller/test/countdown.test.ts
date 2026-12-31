import type { RemainingTime, SaveId } from "@provatia/kernel-client";
import { afterEach, expect, test, vi } from "vitest";

import { Countdown } from "../src/countdown.ts";
import { still, warmUp } from "./scripted-kernel.ts";

/** The save identifier of the request that started a break. */
const BREAK = "b7b2a2f0-2c4c-4c0a-9a35-0d8a4f6f5a11" as SaveId;

/** The time left in a section and an item, in seconds, which runs. */
function timers(section: number, item?: number): RemainingTime[] {
  const left = warmUp(section);
  return item === undefined
    ? left
    : [
        ...left,
        {
          unit: "item",
          identifier: "I1",
          title: "Nearest planet",
          seconds: item,
          running: true,
        },
      ];
}

afterEach(() => {
  vi.useRealTimers();
});

test("a countdown tells each time a timer reaches a whole second, and stops telling once every timer reaches zero", () => {
  vi.useFakeTimers();
  const told: (readonly RemainingTime[])[] = [];
  const countdown: Countdown = new Countdown(() => {
    told.push(countdown.timers);
  });
  countdown.report({ remaining_times: timers(2.5, 1) }, false, 0);
  vi.advanceTimersByTime(4000);
  expect(told).toEqual([
    timers(2, 0.5),
    timers(1.5, 0),
    timers(1, 0),
    timers(0, 0),
  ]);
});

test("a time that the kernel reports as standing still keeps its seconds, beside one that runs", () => {
  vi.useFakeTimers();
  let told = 0;
  const countdown = new Countdown(() => {
    told += 1;
  });
  const reported = [...timers(60), ...still(timers(60, 20).slice(1))];
  countdown.report({ remaining_times: reported }, false, 0);
  vi.advanceTimersByTime(30_000);
  expect(countdown.timers.map(({ seconds }) => seconds)).toEqual([30, 20]);
  countdown.report({ remaining_times: still(timers(30, 20)) }, false, 0);
  vi.advanceTimersByTime(30_000);
  expect(countdown.timers).toEqual(still(timers(30, 20)));
  expect(told).toBe(30);
});

test("the time until the delivery's end counts down while the timers stand still, and is told until the countdown stops", () => {
  vi.useFakeTimers();
  const told: (number | undefined)[] = [];
  const countdown: Countdown = new Countdown(() => {
    told.push(countdown.untilDeliveryEnd);
  });
  countdown.report(
    { remaining_times: still(timers(60)), seconds_until_delivery_end: 1200 },
    false,
    0,
  );
  vi.advanceTimersByTime(2000);
  expect(countdown.timers).toEqual(still(timers(60)));
  expect(countdown.untilDeliveryEnd).toBe(1198);
  expect(told).toEqual([1199, 1198]);
  countdown.stop();
  vi.advanceTimersByTime(5000);
  expect(told).toEqual([1199, 1198]);
});

test("the seconds left are those until the first of its times ends, to the millisecond between two whole seconds, and without end where it has none", () => {
  vi.useFakeTimers();
  const countdown = new Countdown(() => undefined);
  expect(countdown.secondsLeft).toBe(Infinity);
  countdown.report(
    { remaining_times: timers(60, 45), seconds_until_delivery_end: 50 },
    false,
    0,
  );
  vi.advanceTimersByTime(400);
  expect(countdown.secondsLeft).toBe(44.6);
  countdown.report(
    { remaining_times: timers(60), seconds_until_delivery_end: 49.5 },
    false,
    0,
  );
  vi.advanceTimersByTime(400);
  expect(countdown.secondsLeft).toBe(49.1);
  vi.advanceTimersByTime(60_000);
  expect(countdown.untilDeliveryEnd).toBe(0);
});

/** player/attempt-controller#Answer that took long to arrive */
test("of two answers under one version of the attempt, each time takes the lesser", () => {
  vi.useFakeTimers();
  const countdown = new Countdown(() => undefined);
  const reported = (section: number, breaks: number) => ({
    remaining_times: timers(section),
    breaks: { current: BREAK, seconds_left: breaks },
  });
  countdown.report(reported(60, 300), false, 0);
  vi.advanceTimersByTime(10_000);
  countdown.report(reported(58, 298), true, 0);
  expect(countdown.timers).toEqual(timers(50));
  expect(countdown.leftForBreaks).toBe(290);
  countdown.report(reported(49, 289), true, 0);
  expect(countdown.timers).toEqual(timers(49));
  expect(countdown.leftForBreaks).toBe(289);
  countdown.report(reported(660, 300), false, 0);
  expect(countdown.timers).toEqual(timers(660));
  expect(countdown.leftForBreaks).toBe(300);
});

/** player/attempt-controller#Delivery put off */
test("the times until the delivery's end and until a part opens go up only by more than their answer was on its way", () => {
  vi.useFakeTimers();
  const countdown = new Countdown(() => undefined);
  const reported = (end: number, opening: number) => ({
    remaining_times: [],
    seconds_until_delivery_end: end,
    seconds_until_opening: opening,
  });
  countdown.report(reported(1200, 600), false, 0);
  vi.advanceTimersByTime(10_000);
  countdown.report(reported(1199, 599), false, 9);
  expect(countdown.untilDeliveryEnd).toBe(1190);
  expect(countdown.untilOpening).toBe(590);
  countdown.report(reported(1214, 614), true, 24);
  expect(countdown.untilDeliveryEnd).toBe(1190);
  expect(countdown.untilOpening).toBe(590);
  countdown.report(reported(1214, 614), true, 22);
  expect(countdown.untilDeliveryEnd).toBe(1214);
  expect(countdown.untilOpening).toBe(614);
  countdown.report(reported(1490, 890), true, 0.1);
  expect(countdown.untilDeliveryEnd).toBe(1490);
  expect(countdown.untilOpening).toBe(890);
});

test("of an end that has passed, a late answer brings back nothing, and one that an outage put off is taken, however little is left", () => {
  vi.useFakeTimers();
  const countdown = new Countdown(() => undefined);
  const end = (seconds: number) => ({
    remaining_times: [],
    seconds_until_delivery_end: seconds,
  });
  countdown.report(end(10), false, 0);
  vi.advanceTimersByTime(25_000);
  countdown.report(end(5), false, 20);
  expect(countdown.untilDeliveryEnd).toBe(0);
  countdown.report(end(1), false, 0.1);
  expect(countdown.untilDeliveryEnd).toBe(1);
});

test("what the clocks of the device and the kernel are apart by puts no end off", () => {
  vi.useFakeTimers();
  const countdown = new Countdown(() => undefined);
  const end = (seconds: number) => ({
    remaining_times: [],
    seconds_until_delivery_end: seconds,
  });
  countdown.report(end(60), false, 0);
  vi.advanceTimersByTime(10_000);
  countdown.report(end(50.4), false, 0.01);
  expect(countdown.untilDeliveryEnd).toBe(50);
  countdown.report(end(62.4), false, 12);
  expect(countdown.untilDeliveryEnd).toBe(50);
});

test("a countdown without a delivery's end exposes none", () => {
  const countdown = new Countdown(() => undefined);
  countdown.report({ remaining_times: timers(60) }, false, 0);
  expect(countdown.untilDeliveryEnd).toBeUndefined();
});
