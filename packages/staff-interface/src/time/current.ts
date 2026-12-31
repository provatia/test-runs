/**
 * The time by the assessment platform, which a screen compares with the times
 * that the platform states: the clock of a computer in a lab may be hours off
 * (`specs/platform/staff-interface/accessibility` "Time by the assessment
 * platform").
 */

/** How far the platform's clock is ahead of the device's, in milliseconds. */
let ahead = 0;

/** The time by the platform, in milliseconds since 1970. */
export function currentTime(): number {
  return Date.now() + ahead;
}

/**
 * Takes in the `Date` of an answer that has just come. It leaves out what is
 * less than a second, and is rounded up, so that what the platform ended for
 * its time is past here too.
 */
export function takeTime(stated: string | null): void {
  const time = Date.parse(stated ?? "");
  if (!Number.isNaN(time)) {
    ahead = time + 1000 - Date.now();
  }
}
