import { expect, test, vi } from "vitest";

import { benchmarkIndex, calibrate } from "../src/reference-device.ts";

/**
 * The BenchmarkIndex at each rate of a machine whose index unthrottled is
 * `index`, divided by the rate, as a processor slowed that many times runs
 * the benchmark.
 */
function machine(index: number): (rate: number) => Promise<number> {
  return (rate) => Promise.resolve(index / rate);
}

/** player/performance#Slowdown calibrated to the machine */
test("a machine of BenchmarkIndex 3000 is slowed at four times a rate at which its index is from 1500 to 2000, and each is recorded", async () => {
  const calibration = await calibrate(machine(3000));
  if ("report" in calibration) {
    throw new Error(calibration.report);
  }
  expect(calibration.machineIndex).toBe(3000);
  expect(calibration.rateIndex).toBe(3000 / calibration.rate);
  expect(calibration.rateIndex).toBeGreaterThanOrEqual(1500);
  expect(calibration.rateIndex).toBeLessThanOrEqual(2000);
  expect(calibration.slowdown).toBe(4 * calibration.rate);
});

test("a machine ten times faster than the range is calibrated by halving the interval its doubling rate found", async () => {
  const rates: number[] = [];
  const calibration = await calibrate((rate) => {
    rates.push(rate);
    return machine(20_000)(rate);
  });
  expect(rates).toEqual([1, 2, 4, 8, 16, 12]);
  expect(calibration).toEqual({
    machineIndex: 20_000,
    rate: 12,
    rateIndex: 20_000 / 12,
    slowdown: 48,
  });
});

/** player/performance#Machine in the calibrated range */
test("a machine of BenchmarkIndex 1750 is slowed fourfold", async () => {
  expect(await calibrate(machine(1750))).toEqual({
    machineIndex: 1750,
    rate: 1,
    rateIndex: 1750,
    slowdown: 4,
  });
});

/** player/performance#Machine slower than the reference device */
test("a machine of BenchmarkIndex 1200 is reported as one that cannot be slowed to the reference device, and no budget is measured on it", async () => {
  expect(await calibrate(machine(1200))).toEqual({
    report:
      "the machine's Lighthouse BenchmarkIndex, 1200, is below 1500: it cannot be slowed to the reference device, and no budget is measured",
  });
});

test("a machine whose index at each rate jumps past the range is reported after 12 measurements, and no budget is measured on it", async () => {
  let measurements = 0;
  const calibration = await calibrate((rate) => {
    measurements += 1;
    return Promise.resolve(
      rate === 1 ? 2500 : measurements % 2 === 0 ? 2100 : 1400,
    );
  });
  expect(measurements).toBe(12);
  expect(calibration).toEqual({
    report:
      "the machine's Lighthouse BenchmarkIndex, 2500, came within 1500 to 2000 at no rate of the 12 measured, the last 3.33203125 at 2100: no budget is measured",
  });
});

test("the BenchmarkIndex is the mean of each work's repetitions per second over at least 500 ms, divided by 10", () => {
  // A clock that moves 10 ms at each reading: each work is read at its
  // start and after each 10 repetitions, so it runs 500 repetitions in
  // 500 ms, a rate of 1,000 a second.
  let now = 0;
  const clock = vi.spyOn(performance, "now").mockImplementation(() => {
    now += 10;
    return now;
  });
  try {
    expect(benchmarkIndex()).toBe(100);
    expect(clock).toHaveBeenCalledTimes(2 * (1 + 50));
  } finally {
    clock.mockRestore();
  }
});

test("a measured BenchmarkIndex takes at least a second, and is a rate above zero", () => {
  const started = performance.now();
  const index = benchmarkIndex();
  expect(performance.now() - started).toBeGreaterThanOrEqual(1000);
  expect(index).toBeGreaterThan(0);
});
