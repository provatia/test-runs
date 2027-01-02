import type { AttemptStatus, RemainingTime } from "@provatia/kernel-client";

/** The times that every answer of the kernel about an attempt reports. */
export type ReportedTimes = Pick<
  AttemptStatus,
  | "remaining_times"
  | "seconds_until_delivery_end"
  | "seconds_until_opening"
  | "breaks"
>;

/** `seconds`, rounded to the millisecond the kernel reports times to. */
function toMillisecond(seconds: number): number {
  return Math.round(seconds * 1000) / 1000;
}

/**
 * The seconds by which the clocks of the device and the kernel may come apart
 * before a moment counts as put off. An outage puts it off by 15 or more.
 */
const CLOCKS_APART = 1;

/**
 * The seconds until a moment of the delivery, of which an answer that was on
 * its way for at most `onWay` seconds reports `reported`, and an earlier one,
 * `elapsed` seconds ago, `earlier`. An answer reports as many more than there
 * are as it was on its way; one that reports still more tells that the moment
 * was put off. Once it has passed the seconds are fewer than none, by which one
 * put off by an outage is told from an answer that comes late.
 */
function untilMoment(
  reported: number | undefined,
  earlier: number | undefined,
  elapsed: number,
  onWay: number,
): number | undefined {
  if (reported === undefined || earlier === undefined) {
    return reported;
  }
  const counted = earlier - elapsed;
  return reported - counted <= onWay + CLOCKS_APART
    ? Math.min(reported, counted)
    : reported;
}

/**
 * The seconds left in each active timed unit, with the unit's identifier
 * and title, until the delivery's end, and until the opening of an awaited
 * test part, where the kernel reports them: those the kernel last reported,
 * counted down by the device's monotonic clock, `performance.now()`. A timer
 * counts where the kernel reports it as running, as it does not while the
 * attempt is suspended or awaits a stage of an adaptive section; the times
 * until the delivery's end and until the opening always count; and the time
 * left for breaks counts during one. The countdown calls its listener each
 * time a time above zero that counts reaches a whole second, so that a time
 * shown in whole seconds, rounded up, changes when the time left does,
 * whenever the report arrived.
 */
export class Countdown {
  readonly #listener: () => void;
  /** The seconds left as the kernel last reported them. */
  #reported: readonly RemainingTime[] = [];
  /**
   * The seconds until the delivery's end as the kernel last reported them,
   * `undefined` while it reports none.
   */
  #untilEnd: number | undefined;
  /**
   * The seconds until the awaited test part opens as the kernel last
   * reported them, `undefined` while it reports none.
   */
  #untilOpening: number | undefined;
  /**
   * The seconds left for breaks as the kernel last reported them, `undefined`
   * while it reports none, and whether the candidate is on one.
   */
  #leftForBreaks: number | undefined;
  #isOnBreak = false;
  /** When the times were last set, by `performance.now()`. */
  #reportedAt = performance.now();
  #isStopped = false;
  /** The timer of the next call of the listener, while one is due. */
  #tick: ReturnType<typeof setTimeout> | undefined;

  /** A countdown with no time, which calls `listener` as it counts. */
  constructor(listener: () => void) {
    this.#listener = listener;
  }

  /** The seconds left in each timed unit now, none below zero. */
  get timers(): readonly RemainingTime[] {
    const elapsed = this.#elapsed();
    return this.#reported.map((unit) =>
      unit.running
        ? {
            ...unit,
            seconds: Math.max(0, toMillisecond(unit.seconds - elapsed)),
          }
        : unit,
    );
  }

  /**
   * The seconds until the delivery's end now, not below zero, or
   * `undefined` while the kernel reports none.
   */
  get untilDeliveryEnd(): number | undefined {
    return this.#left(this.#untilEnd);
  }

  /**
   * The seconds until the first timer or the delivery's end reaches zero now,
   * `Infinity` while the kernel reports neither.
   */
  get secondsLeft(): number {
    return Math.min(
      ...this.timers.map(({ seconds }) => seconds),
      this.untilDeliveryEnd ?? Infinity,
    );
  }

  /**
   * The seconds until the next of the times that count now reaches zero,
   * `Infinity` while none counts.
   */
  get untilNextZero(): number {
    return Math.min(...this.#counting);
  }

  /**
   * The seconds until the awaited test part opens now, not below zero, or
   * `undefined` while the kernel reports none.
   */
  get untilOpening(): number | undefined {
    return this.#left(this.#untilOpening);
  }

  /**
   * The seconds left for breaks now, not below zero, or `undefined` while the
   * kernel reports none.
   */
  get leftForBreaks(): number | undefined {
    return this.#isOnBreak
      ? this.#left(this.#leftForBreaks)
      : this.#leftForBreaks;
  }

  /**
   * Sets each time to what `times`, an answer of the kernel that has just
   * arrived, after at most `onWay` seconds, reports. Where `isKnown`, the
   * attempt's version is that of an earlier answer: its times have then only
   * become less since, and one that is greater is of an answer that took longer
   * to arrive.
   */
  report(times: ReportedTimes, isKnown: boolean, onWay: number): void {
    const { timers, leftForBreaks } = this;
    const elapsed = this.#elapsed();
    const left = (reported: number, counted: number | undefined) =>
      Math.min(reported, (isKnown ? counted : undefined) ?? Infinity);
    this.#reported = times.remaining_times.map((unit, index) => ({
      ...unit,
      seconds: left(unit.seconds, timers[index]?.seconds),
    }));
    this.#untilEnd = untilMoment(
      times.seconds_until_delivery_end,
      this.#untilEnd,
      elapsed,
      onWay,
    );
    this.#untilOpening = untilMoment(
      times.seconds_until_opening,
      this.#untilOpening,
      elapsed,
      onWay,
    );
    const forBreaks = times.breaks?.seconds_left;
    this.#leftForBreaks =
      forBreaks === undefined ? undefined : left(forBreaks, leftForBreaks);
    this.#isOnBreak = times.breaks?.current !== undefined;
    this.#reportedAt = performance.now();
    this.#schedule();
  }

  /** Calls the listener no more. */
  stop(): void {
    this.#isStopped = true;
    this.#schedule();
  }

  /** `reported` seconds less those since they were set, not below zero. */
  #left(reported: number | undefined): number | undefined {
    return reported === undefined
      ? undefined
      : Math.max(0, toMillisecond(reported - this.#elapsed()));
  }

  /** The seconds since the times were last set. */
  #elapsed(): number {
    return (performance.now() - this.#reportedAt) / 1000;
  }

  /** The seconds left now of each time above zero that counts. */
  get #counting(): readonly number[] {
    return [
      ...this.timers.map(({ running, seconds }) => (running ? seconds : 0)),
      this.untilDeliveryEnd ?? 0,
      this.untilOpening ?? 0,
      (this.#isOnBreak ? this.leftForBreaks : 0) ?? 0,
    ].filter((seconds) => seconds > 0);
  }

  /**
   * Schedules the next call of the listener for when the first time above
   * zero that counts reaches a whole second.
   */
  #schedule(): void {
    clearTimeout(this.#tick);
    this.#tick = undefined;
    const counting = this.#isStopped ? [] : this.#counting;
    if (counting.length === 0) {
      return;
    }
    const untilWholeSecond = Math.min(
      ...counting.map((seconds) => seconds - Math.ceil(seconds) + 1),
    );
    this.#tick = setTimeout(
      () => {
        this.#listener();
        this.#schedule();
      },
      toMillisecond(untilWholeSecond) * 1000,
    );
  }
}
