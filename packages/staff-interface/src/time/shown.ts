/**
 * Times as the staff interface shows them: as a clock of 24 hours in the
 * browser's time zone shows them, which the frame of every screen names
 * (`specs/platform/staff-interface/accessibility` "Times in the browser's time
 * zone").
 */

import {
  localTimeZone,
  timeZoneName,
} from "@provatia/player-components/time-zone";

import type { Language } from "../locales/locale.ts";
import { currentTime } from "./current.ts";
import {
  DAY_MILLISECONDS,
  HOUR_SECONDS,
  MINUTE_MILLISECONDS,
  MINUTE_SECONDS,
} from "./units.ts";
import { wallClockOf } from "./wall-clock.ts";

/** How each language writes a date: English as in Britain. */
const FORMATS: Readonly<Record<Language, string>> = { en: "en-GB", id: "id" };

/** What each language says before a time within a sentence. */
const AT: Readonly<Record<Language, string>> = { en: "at", id: "pukul" };

/** `part` of a date or a time, in two digits. */
const two = (part: number) => String(part).padStart(2, "0");

/** `instant` with the parts `options` name, in `language`. */
function formatted(
  instant: string,
  language: Language,
  options: Intl.DateTimeFormatOptions,
): string {
  return new Intl.DateTimeFormat(FORMATS[language], {
    ...options,
    hourCycle: "h23",
    timeZone: localTimeZone(),
  }).format(new Date(instant));
}

/** `instant` as a date and a time. */
export function shownTime(
  instant: string,
  language: Language,
  precision: "minute" | "second" = "minute",
): string {
  return formatted(instant, language, {
    dateStyle: "medium",
    timeStyle: precision === "minute" ? "short" : "medium",
  });
}

/** `instant` as a date alone, whose year may be another, such as `30 May 2027`. */
export function shownDate(instant: string, language: Language): string {
  return formatted(instant, language, { dateStyle: "long" });
}

/** `instant` as a time alone, such as `08:00`. */
export function shownClock(instant: string, language: Language): string {
  return formatted(instant, language, { timeStyle: "short" });
}

/** The days from today to the day of `instant`, by the calendar. */
function daysUntil(instant: string): number {
  const dayOf = (time: string) => {
    const { year, month, day } = wallClockOf(time, localTimeZone());
    return Date.UTC(year, month - 1, day);
  };
  return (
    (dayOf(instant) - dayOf(new Date(currentTime()).toISOString())) /
    DAY_MILLISECONDS
  );
}

/**
 * The day of `instant`: `yesterday`, `today`, `tomorrow`, or `Wed 16 Dec`. What
 * begins with a day, a moment, or a window is written with `sentenceCase`.
 */
export function shownDay(instant: string, language: Language): string {
  const days = daysUntil(instant);
  if (Math.abs(days) <= 1) {
    return new Intl.RelativeTimeFormat(language, { numeric: "auto" }).format(
      days,
      "day",
    );
  }
  const isThisYear =
    new Date(instant).getFullYear() === new Date(currentTime()).getFullYear();
  return formatted(instant, language, {
    weekday: "short",
    day: "numeric",
    month: "short",
    ...(isThisYear ? {} : { year: "numeric" }),
  });
}

/** `instant` as its day and its time, such as `tomorrow, 08:00`. */
export function shownMoment(instant: string, language: Language): string {
  return `${shownDay(instant, language)}, ${shownClock(instant, language)}`;
}

/** `instant` as its time, with its day unless it is today. */
export function shownEnd(instant: string, language: Language): string {
  return daysUntil(instant) === 0
    ? shownClock(instant, language)
    : shownMoment(instant, language);
}

/** The same after a verb, such as `at 16:10`, or `tomorrow at 01:18`. */
export function shownAt(instant: string, language: Language): string {
  const time = `${AT[language]} ${shownClock(instant, language)}`;
  return daysUntil(instant) === 0
    ? time
    : `${shownDay(instant, language)} ${time}`;
}

/** The time from `from` to `to`, its day once when it is the same. */
export function shownWindow(
  from: string,
  to: string,
  language: Language,
): string {
  const end =
    shownDay(from, language) === shownDay(to, language)
      ? shownClock(to, language)
      : shownMoment(to, language);
  return `${shownMoment(from, language)} – ${end}`;
}

/** The day of `instant` as it is printed, with its weekday and its year. */
function printedDay(instant: string, language: Language): string {
  return formatted(instant, language, {
    weekday: "short",
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}

/** A window as it is printed, and read on another day. */
interface PrintedWindow {
  /** What its two times share: their day, if it is one, and the time zone. */
  readonly day: string;
  readonly from: string;
  readonly to: string;
}

/** The time from `from` to `to` as it is printed, each day with its weekday. */
export function printedWindow(
  from: string,
  to: string,
  language: Language,
): PrintedWindow {
  const day = printedDay(from, language);
  const isOneDay = day === printedDay(to, language);
  const printed = (instant: string) =>
    isOneDay
      ? shownClock(instant, language)
      : `${printedDay(instant, language)}, ${shownClock(instant, language)}`;
  const zone = timeZoneName(language);
  return {
    day: isOneDay ? `${day}, ${zone}` : zone,
    from: printed(from),
    to: printed(to),
  };
}

/**
 * The moment `instant` for what is printed and read on another day, with
 * its weekday, its date, and the time zone.
 */
export function printedMoment(instant: string, language: Language): string {
  return `${printedDay(instant, language)}, ${shownClock(instant, language)} ${timeZoneName(language)}`;
}

/** `instant` for the name of a file, such as `2027-01-11 16.41`. */
export function fileMoment(instant: string): string {
  const clock = wallClockOf(instant, localTimeZone());
  return `${String(clock.year)}-${two(clock.month)}-${two(clock.day)} ${two(clock.hour)}.${two(clock.minute)}`;
}

/**
 * `minutes` in words, such as `4 minutes`, or in hours where they are whole or
 * a half.
 */
export function shownMinutes(minutes: number, language: Language): string {
  const isHours = minutes >= 60 && minutes % 30 === 0;
  return new Intl.NumberFormat(language, {
    style: "unit",
    unit: isHours ? "hour" : "minute",
    unitDisplay: "long",
  }).format(isHours ? minutes / 60 : minutes);
}

/** The whole minutes since `instant`. */
export function minutesSince(instant: string): number {
  return Math.max(
    0,
    Math.floor((currentTime() - Date.parse(instant)) / MINUTE_MILLISECONDS),
  );
}

/** `seconds` left as hours, minutes, and seconds, such as `1:29:57`. */
export function shownRemaining(seconds: number): string {
  const whole = Math.floor(seconds);
  return [
    String(Math.floor(whole / HOUR_SECONDS)),
    two(Math.floor((whole % HOUR_SECONDS) / MINUTE_SECONDS)),
    two(whole % MINUTE_SECONDS),
  ].join(":");
}

/**
 * A time limit of `seconds` in minutes and seconds, such as `42 minutes 30
 * seconds`, or in minutes alone where they are whole.
 */
export function shownDuration(seconds: number, language: Language): string {
  const whole = Math.round(seconds);
  const unit = (value: number, name: "minute" | "second") =>
    new Intl.NumberFormat(language, {
      style: "unit",
      unit: name,
      unitDisplay: "long",
    }).format(value);
  const minutes = Math.floor(whole / MINUTE_SECONDS);
  const rest = whole % MINUTE_SECONDS;
  return [
    ...(minutes > 0 || rest === 0 ? [unit(minutes, "minute")] : []),
    ...(rest > 0 ? [unit(rest, "second")] : []),
  ].join(" ");
}
