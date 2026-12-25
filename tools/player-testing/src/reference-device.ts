/**
 * The calibration of the processor of the player's reference device
 * (`specs/player/performance`, "Reference device" and "Calibration rate"):
 * Lighthouse's BenchmarkIndex, measured in a page as Lighthouse measures
 * it, and the search for the rate of the Chrome DevTools Protocol's
 * `Emulation.setCPUThrottlingRate` at which a machine measures as a
 * high-end desktop, which the reference device slows fourfold.
 */

/**
 * Minimum BenchmarkIndex of a high-end desktop, inclusive, for which
 * Lighthouse calibrates its fourfold slowdown of a mid-tier mobile device:
 * "a constant 4x CPU multiplier which moves a typical run in the high-end
 * desktop bracket somewhere into the mid-tier mobile bracket" (Lighthouse,
 * docs/throttling.md, "Benchmarking CPU Power" and "Calibrating the CPU
 * slowdown").
 */
const MIN_CALIBRATED_INDEX = 1500;

/** Maximum BenchmarkIndex of a high-end desktop, inclusive. */
const MAX_CALIBRATED_INDEX = 2000;

/** Lighthouse's slowdown of a mid-tier mobile device, beyond the rate. */
const MOBILE_SLOWDOWN = 4;

/**
 * How many rates the search measures before it gives up: from a machine 10
 * times faster than the range, doubling and then halving the interval
 * reaches it in 6, so more means the measurements vary too much to settle.
 */
const MAX_MEASUREMENTS = 12;

/** A machine's calibration, or the report that none is made on it. */
export type Calibration =
  | {
      /** The machine's BenchmarkIndex, unthrottled. */
      readonly machineIndex: number;
      /** The calibration rate `r`. */
      readonly rate: number;
      /** The BenchmarkIndex measured at `rate`. */
      readonly rateIndex: number;
      /** The rate the budgets are measured at, `MOBILE_SLOWDOWN` times `rate`. */
      readonly slowdown: number;
    }
  | { readonly report: string };

/**
 * The BenchmarkIndex of the page it runs in, measured as Lighthouse
 * measures it (Lighthouse, docs/throttling.md, "Benchmarking CPU Power"),
 * so that the calibrated range applies: the mean of two rates, each the
 * repetitions per second, divided by 10, over at least 500 ms, of a work
 * that a processor's speed sets, one of building a string of 10,000
 * characters a character at a time, which collects garbage, and one of
 * copying 100,000 integers from one array into another, which does not.
 * Passed to a page's `evaluate`, it uses nothing outside its body.
 */
export function benchmarkIndex(): number {
  /**
   * Repeats `work` for at least 500 ms, reading the clock after each 10th
   * repetition, so that reading it weighs little, and returns the
   * repetitions per second divided by 10.
   */
  const rateOf = (work: () => number): number => {
    const started = performance.now();
    let repetitions = 0;
    let elapsed = 0;
    // The sizes the work returns are summed, so that a compiler keeps it.
    let made = 0;
    while (elapsed < 500) {
      for (let tenth = 0; tenth < 10; tenth += 1) {
        made += work();
      }
      repetitions += 10;
      elapsed = performance.now() - started;
    }
    if (made === 0) {
      throw new Error("the benchmark's work made nothing");
    }
    return Math.round(repetitions / 10 / (elapsed / 1000));
  };
  const buildText = (): number => {
    let text = "";
    while (text.length < 10_000) {
      text += "x";
    }
    return text.length;
  };
  const copies = [
    Array.from({ length: 100_000 }, (_, index) => index),
    Array.from({ length: 100_000 }, (_, index) => index),
  ];
  let copied = 0;
  const copyNumbers = (): number => {
    const from = copies[copied % 2] ?? [];
    const into = copies[(copied + 1) % 2] ?? [];
    copied += 1;
    for (let index = 0; index < from.length; index += 1) {
      into[index] = from[index] ?? 0;
    }
    return into.length;
  };
  return (rateOf(buildText) + rateOf(copyNumbers)) / 2;
}

/**
 * The calibration of the machine whose BenchmarkIndex at a rate `measure`
 * measures: its index unthrottled, and then, by bisection of the rate, a
 * rate at which the index is from `MIN_CALIBRATED_INDEX` to
 * `MAX_CALIBRATED_INDEX`, the index falling as the rate rises. The interval
 * of the search starts at 1 and doubles until its upper end measures below
 * the range. A machine below the range, or one whose measurements settle on
 * no rate in `MAX_MEASUREMENTS`, is reported, and no budget is measured on
 * it.
 */
export async function calibrate(
  measure: (rate: number) => Promise<number>,
): Promise<Calibration> {
  const machineIndex = await measure(1);
  if (machineIndex < MIN_CALIBRATED_INDEX) {
    return {
      report: `the machine's Lighthouse BenchmarkIndex, ${String(machineIndex)}, is below ${String(MIN_CALIBRATED_INDEX)}: it cannot be slowed to the reference device, and no budget is measured`,
    };
  }
  // The rates between which the one sought lies: the last measured above
  // the range, and the last below it, once one is.
  let [faster, slower] = [1, Infinity];
  let [rate, rateIndex] = [1, machineIndex];
  for (let measured = 1; ; measured += 1) {
    if (
      rateIndex >= MIN_CALIBRATED_INDEX &&
      rateIndex <= MAX_CALIBRATED_INDEX
    ) {
      return {
        machineIndex,
        rate,
        rateIndex,
        slowdown: MOBILE_SLOWDOWN * rate,
      };
    }
    if (measured === MAX_MEASUREMENTS) {
      return {
        report: `the machine's Lighthouse BenchmarkIndex, ${String(machineIndex)}, came within ${String(MIN_CALIBRATED_INDEX)} to ${String(MAX_CALIBRATED_INDEX)} at no rate of the ${String(MAX_MEASUREMENTS)} measured, the last ${String(rate)} at ${String(rateIndex)}: no budget is measured`,
      };
    }
    if (rateIndex > MAX_CALIBRATED_INDEX) {
      faster = rate;
    } else {
      slower = rate;
    }
    rate = slower === Infinity ? 2 * faster : (faster + slower) / 2;
    rateIndex = await measure(rate);
  }
}
