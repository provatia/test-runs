/**
 * The time zone times are shown in, apart from what computes with one, which
 * the first screen has no use for.
 */

/** The time zone of the browser, or of the process that runs the code. */
export function localTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}
