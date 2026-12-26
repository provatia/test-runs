import type { CandidateBreaks, RemainingTime } from "@provatia/kernel-client";

/** `seconds`, rounded to the millisecond the kernel reports times to. */
function toMillisecond(seconds: number): number {
  return Math.round(seconds * 1000) / 1000;
}

/**
 * The seconds left in each active timed unit, with the unit's identifier
 * and title, until the delivery's end, and until the opening of an awaited
 * test part, where the kernel reports them: those the kernel last reported,
 * counted down by the device's monotonic clock, `performance.now()`. The
 * timers count while the countdown runs; the times until the delivery's end
 * and until the opening count whether or not it runs, as no suspension
 * stops them; and the time left for breaks counts during one. A counting
 * countdown calls its listener each time a time above zero reaches a whole
 * second, so that a time shown in whole seconds, rounded up, changes when
 * the time left does, whenever the report arrived.
 */
export class Countdown {
  readonly #listener: () => void;
  /** The seconds left as the kernel last reported them, or as stopped. */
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
  #isRunning = false;
  #isStopped = false;
  /** The timer of the next call of the listener, while one is due. */
  #tick: ReturnType<typeof setTimeout> | undefined;

  /** A countdown with no time, which calls `listener` as it counts. */
  constructor(listener: () => void) {
    this.#listener = listener;
  }

  /** The seconds left in each timed unit now, none below zero. */
  get timers(): readonly RemainingTime[] {
    const elapsed = this.#isRunning ? this.#elapsed() : 0;
    return this.#reported.map((unit) => ({
      ...unit,
      seconds: Math.max(0, toMillisecond(unit.seconds - elapsed)),
    }));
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
   * Sets each timer to the seconds left `remaining` reports, the time until
   * the delivery's end to `untilEnd`, that until the awaited test part opens
   * to `untilOpening`, and that left for breaks to what `breaks` reports,
   * from now.
   */
  report(
    remaining: readonly RemainingTime[],
    untilEnd: number | undefined,
    untilOpening?: number,
    breaks?: CandidateBreaks,
  ): void {
    this.#reported = remaining;
    this.#untilEnd = untilEnd;
    this.#untilOpening = untilOpening;
    this.#leftForBreaks = breaks?.seconds_left;
    this.#isOnBreak = breaks?.current !== undefined;
    this.#reportedAt = performance.now();
    this.#schedule();
  }

  /**
   * Counts the timers down while `running` is true; stopped, they keep the
   * seconds they had left.
   */
  run(running: boolean): void {
    if (running === this.#isRunning) {
      return;
    }
    this.#reported = this.timers;
    this.#untilEnd = this.untilDeliveryEnd;
    this.#untilOpening = this.untilOpening;
    this.#leftForBreaks = this.leftForBreaks;
    this.#reportedAt = performance.now();
    this.#isRunning = running;
    this.#schedule();
  }

  /** Stops every count, which the countdown never resumes. */
  stop(): void {
    this.run(false);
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
      ...(this.#isRunning ? this.timers.map(({ seconds }) => seconds) : []),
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
