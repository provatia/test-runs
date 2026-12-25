/**
 * The wall-clock time of an instant in a time zone, and the instant of a
 * wall-clock time, as the date and time field reads and writes them: a
 * staff member enters a time as their browser's time zone shows it, and
 * the API takes the instant, in RFC 3339 in UTC.
 */

import { DAY_MILLISECONDS } from "../time-units.ts";

/** A time as a clock in a time zone shows it, to the minute. */
export interface WallClock {
  readonly year: number;
  /** From 1. */
  readonly month: number;
  /** From 1. */
  readonly day: number;
  /** From 0 to 23. */
  readonly hour: number;
  /** From 0 to 59. */
  readonly minute: number;
}

/** The parts of `instant` as a clock in `timeZone` shows them. */
function partsIn(instant: Date, timeZone: string): WallClock {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone,
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
  }).formatToParts(instant);
  const part = (type: Intl.DateTimeFormatPartTypes): number =>
    Number(parts.find((each) => each.type === type)?.value);
  return {
    year: part("year"),
    month: part("month"),
    day: part("day"),
    hour: part("hour"),
    minute: part("minute"),
  };
}

/** The milliseconds of `clock` read as if it were a time in UTC. */
function asUtc(clock: WallClock): number {
  return Date.UTC(
    clock.year,
    clock.month - 1,
    clock.day,
    clock.hour,
    clock.minute,
  );
}

/** Whether `clock` names a date and a time that exist on a calendar. */
function isValid(clock: WallClock): boolean {
  const date = new Date(asUtc(clock));
  return (
    Number.isInteger(clock.year) &&
    clock.year >= 1 &&
    clock.year <= 9999 &&
    date.getUTCFullYear() === clock.year &&
    date.getUTCMonth() === clock.month - 1 &&
    date.getUTCDate() === clock.day &&
    Number.isInteger(clock.hour) &&
    clock.hour >= 0 &&
    clock.hour <= 23 &&
    Number.isInteger(clock.minute) &&
    clock.minute >= 0 &&
    clock.minute <= 59
  );
}

/** The wall-clock time of `instant`, an RFC 3339 time, in `timeZone`. */
export function wallClockOf(instant: string, timeZone: string): WallClock {
  return partsIn(new Date(instant), timeZone);
}

/**
 * The instant, in RFC 3339 in UTC, at which a clock in `timeZone` shows
 * `clock`; `undefined` when `clock` names no date or time of the
 * calendar. As RFC 5545, section 3.3.5, reads a local time, one a clock
 * shows twice, as when it is set back, is the earlier, and one it skips,
 * as when it is set forward, is read by the offset before the change, so
 * that 02:30 on a night that skips from 02:00 to 03:00 is 03:30.
 */
export function instantOf(
  clock: WallClock,
  timeZone: string,
): string | undefined {
  if (!isValid(clock)) {
    return undefined;
  }
  const wanted = asUtc(clock);
  const offsetAt = (at: number): number =>
    asUtc(partsIn(new Date(at), timeZone)) - at;
  // The offsets a day before and a day after `clock`, which differ when a
  // change of offset falls between them; a zone changes its offset at most
  // once in two days.
  const before = offsetAt(wanted - DAY_MILLISECONDS);
  const after = offsetAt(wanted + DAY_MILLISECONDS);
  const shown = [before, after]
    .map((offset) => wanted - offset)
    .filter(
      (instant) => asUtc(partsIn(new Date(instant), timeZone)) === wanted,
    );
  const instant = shown.length === 0 ? wanted - before : Math.min(...shown);
  return new Date(instant).toISOString().replace(".000Z", "Z");
}
