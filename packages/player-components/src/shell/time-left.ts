import type { Snapshot } from "@provatia/attempt-controller";
import type { RemainingTime } from "@provatia/kernel-client";

import type { QuestionNumbers, Strings } from "../locales/locale.js";

/** The seconds of a minute. */
export const MINUTE_SECONDS = 60;

/** The minutes and the seconds of an hour. */
const HOUR_MINUTES = 60;
const HOUR_SECONDS = HOUR_MINUTES * MINUTE_SECONDS;

/** The hours before the delivery's end in which the candidate is told of it. */
const TOLD_HOURS = 24;

/**
 * `seconds` as the clock shows them, with `separator` between their parts,
 * rounded up so that the clock shows 00:00 only once the time has run out:
 * minutes and seconds, as 02:00, and from an hour on hours too, as 1:05:00.
 */
export function clock(seconds: number, separator: string): string {
  const whole = Math.max(0, Math.ceil(seconds));
  const hours = Math.floor(whole / HOUR_SECONDS);
  const minutes = String(
    Math.floor((whole % HOUR_SECONDS) / MINUTE_SECONDS),
  ).padStart(2, "0");
  const rest = String(whole % MINUTE_SECONDS).padStart(2, "0");
  return [...(hours === 0 ? [] : [String(hours)]), minutes, rest].join(
    separator,
  );
}

/**
 * The duration of `minutes` and `seconds` in the words of `language`, from an
 * hour on in hours too.
 */
export function duration(
  language: string,
  minutes: number,
  seconds: number,
): string {
  return new Intl.DurationFormat(language, { style: "long" }).format({
    hours: Math.floor(minutes / HOUR_MINUTES),
    minutes: minutes % HOUR_MINUTES,
    seconds,
  });
}

/**
 * Whether `seconds` left in a time limit are within the delivery's
 * `warningMinutes`, from which the candidate is told of it and shown it
 * (`specs/player/shell` "Notices" and "Time follows the kernel").
 */
export function isWithinWarning(
  seconds: number,
  warningMinutes: number | undefined,
): boolean {
  return (
    warningMinutes !== undefined && seconds <= warningMinutes * MINUTE_SECONDS
  );
}

/**
 * What the candidate knows a question by: its numbers, or its title where it
 * stands for none.
 */
export type Place = QuestionNumbers | string;

/** What the candidate knows a timed unit by: a test part by its number. */
export type UnitPlace = Place | { readonly part: number };

/**
 * What the candidate knows `unit` by: the item on screen by its `place`, since
 * the title of a question may tell the answer, and any other by its title, or
 * a test part that has none by its number.
 */
export function unitPlace(
  { unit, title, number, identifier }: RemainingTime,
  place: Place | undefined,
): UnitPlace {
  return (
    (unit === "item" ? place : title) ??
    (number === undefined ? identifier : { part: number })
  );
}

/** What names `place` in the words of `strings`, a question by `question`. */
export function placeName(
  place: UnitPlace,
  { timers }: Strings,
  question: (numbers: QuestionNumbers) => string,
): string {
  return typeof place === "string"
    ? place
    : "part" in place
      ? timers.part(place.part)
      : question(place);
}

/** Whether the delivery's end, `seconds` away, is near enough to tell of. */
export function isDeliveryEndNear(seconds: number): boolean {
  return seconds < TOLD_HOURS * HOUR_SECONDS;
}

/**
 * The seconds until the delivery's end where the candidate can come to it: it
 * is near, and comes before the attempt's own time limits can have ended it.
 */
export function deliveryEndAhead({
  untilDeliveryEnd,
  deliveryEndComesFirst,
}: Pick<Snapshot, "untilDeliveryEnd" | "deliveryEndComesFirst">):
  number | undefined {
  return untilDeliveryEnd !== undefined &&
    deliveryEndComesFirst &&
    isDeliveryEndNear(untilDeliveryEnd)
    ? untilDeliveryEnd
    : undefined;
}

/** A time left that ends something: a part of the test, or all of it. */
export interface Limit {
  /**
   * The identifier of the part, as two may have one title, or `undefined` for
   * the whole test.
   */
  readonly identifier: string | undefined;
  /** What the candidate knows the part by, or `undefined` for the whole test. */
  readonly place: UnitPlace | undefined;
  readonly seconds: number;
}

/**
 * The times left that matter to the candidate. The attempt ends with the
 * test's time or with its delivery, whichever is first, so that the later of
 * the two never comes; and neither does that of a part that lasts longer than
 * what holds it. Those of the parts come first, the innermost before the
 * others, and that of the whole test last. The item on screen is known by its
 * `place`.
 */
export function limitsShown(
  timers: readonly RemainingTime[],
  deliveryEnd: number | undefined,
  place?: Place,
): Limit[] {
  const whole = Math.min(
    deliveryEnd ?? Infinity,
    ...timers.filter(({ unit }) => unit === "test").map((test) => test.seconds),
  );
  const limits: Limit[] =
    whole === Infinity
      ? []
      : [{ identifier: undefined, place: undefined, seconds: whole }];
  for (const timer of timers) {
    if (
      timer.unit !== "test" &&
      timer.seconds < (limits[0]?.seconds ?? Infinity)
    ) {
      const { identifier, seconds } = timer;
      limits.unshift({ identifier, place: unitPlace(timer, place), seconds });
    }
  }
  return limits;
}
