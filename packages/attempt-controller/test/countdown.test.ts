import type { RemainingTime } from "@provatia/kernel-client";
import { afterEach, expect, test, vi } from "vitest";

import { Countdown } from "../src/countdown.ts";

/** The time left in a section and an item, in seconds. */
function timers(section: number, item?: number): RemainingTime[] {
  const left: RemainingTime[] = [
    { unit: "section", identifier: "S1", title: "Warm-up", seconds: section },
  ];
  return item === undefined
    ? left
    : [
        ...left,
        {
          unit: "item",
          identifier: "I1",
          title: "Nearest planet",
          seconds: item,
        },
      ];
}

afterEach(() => {
  vi.useRealTimers();
});

test("a running countdown tells each time a timer reaches a whole second, and stops telling once every timer reaches zero", () => {
  vi.useFakeTimers();
  const told: (readonly RemainingTime[])[] = [];
  const countdown: Countdown = new Countdown(() => {
    told.push(countdown.timers);
  });
  countdown.report(timers(2.5, 1), undefined);
  countdown.run(true);
  vi.advanceTimersByTime(4000);
  expect(told).toEqual([
    timers(2, 0.5),
    timers(1.5, 0),
    timers(1, 0),
    timers(0, 0),
  ]);
});

test("a stopped countdown keeps the seconds its timers had left, and counts on from them once it runs again", () => {
  vi.useFakeTimers();
  const countdown = new Countdown(() => undefined);
  countdown.report(timers(60), undefined);
  countdown.run(true);
  vi.advanceTimersByTime(10_000);
  countdown.run(false);
  vi.advanceTimersByTime(30_000);
  expect(countdown.timers).toEqual(timers(50));
  countdown.run(true);
  vi.advanceTimersByTime(5000);
  expect(countdown.timers).toEqual(timers(45));
});

test("the time until the delivery's end counts down while the timers stand still, until the countdown stops", () => {
  vi.useFakeTimers();
  const told: (number | undefined)[] = [];
  const countdown: Countdown = new Countdown(() => {
    told.push(countdown.untilDeliveryEnd);
  });
  countdown.report(timers(60), 1200);
  vi.advanceTimersByTime(2000);
  expect(countdown.timers).toEqual(timers(60));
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
  countdown.report(timers(60, 45), 50);
  countdown.run(true);
  vi.advanceTimersByTime(400);
  expect(countdown.secondsLeft).toBe(44.6);
  countdown.report(timers(60), 50);
  vi.advanceTimersByTime(400);
  expect(countdown.secondsLeft).toBe(49.6);
});

test("a countdown without a delivery's end exposes none", () => {
  const countdown = new Countdown(() => undefined);
  countdown.report(timers(60), undefined);
  expect(countdown.untilDeliveryEnd).toBeUndefined();
});
