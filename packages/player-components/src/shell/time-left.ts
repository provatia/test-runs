import type { RemainingTime } from "@provatia/kernel-client";

/** The seconds of a minute. */
export const MINUTE_SECONDS = 60;

/** The seconds of an hour. */
const HOUR_SECONDS = 60 * MINUTE_SECONDS;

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

/** The name the candidate knows `unit` by: its title, else its identifier. */
export function unitName(unit: RemainingTime): string {
  return unit.title ?? unit.identifier;
}
