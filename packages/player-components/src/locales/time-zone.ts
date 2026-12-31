/** The time zone in which an interface shows times, and its name. */

/** The time zone of the browser, or of the process that runs the code. */
export function localTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/**
 * What people call `zone`, or else that of the browser, alike in summer and
 * winter: as the browser names it in `language`, but for WIB, WITA, and WIT,
 * the zones of Indonesia, which a browser names so in Indonesian alone.
 *
 * @example
 * ```ts
 * import { timeZoneName } from "@provatia/player-components/time-zone";
 *
 * console.log(timeZoneName("en", "Asia/Makassar")); // "WITA"
 * ```
 */
export function timeZoneName(language: string, zone?: string): string {
  const nameIn = (written: string) =>
    new Intl.DateTimeFormat(written, {
      timeZone: zone,
      timeZoneName: "shortGeneric",
    })
      .formatToParts()
      .find(({ type }) => type === "timeZoneName")?.value ?? "";
  const indonesian = nameIn("id");
  return indonesian.startsWith("WI") ? indonesian : nameIn(language);
}
