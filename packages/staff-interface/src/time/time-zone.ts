/**
 * The time zone times are shown in, apart from what computes with one, which
 * the first screen has no use for.
 */

import type { Language } from "../locales/locale.ts";

/** The time zone of the browser, or of the process that runs the code. */
export function localTimeZone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/**
 * What people call `zone`, alike in summer and winter: as the browser names it
 * in `language`, but for WIB, WITA, and WIT, the zones of Indonesia, which a
 * browser names so in Indonesian alone.
 */
export function timeZoneName(
  language: Language,
  zone = localTimeZone(),
): string {
  const nameIn = (written: Language) =>
    new Intl.DateTimeFormat(written, {
      timeZone: zone,
      timeZoneName: "shortGeneric",
    })
      .formatToParts()
      .find(({ type }) => type === "timeZoneName")?.value ?? zone;
  const indonesian = nameIn("id");
  return indonesian.startsWith("WI") ? indonesian : nameIn(language);
}
