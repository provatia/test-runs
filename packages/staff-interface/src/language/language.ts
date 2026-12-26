/**
 * The language the staff interface shows, which
 * `specs/platform/staff-interface/accessibility` "Localisation" decides, and
 * its locale, which loads when the language is first shown.
 */
import { selectLanguage } from "@provatia/player-components/languages";

import type { Language, Locale } from "../locales/locale.ts";

/** Loads the locale of each language. */
const LOCALES: Readonly<Record<Language, () => Promise<Locale>>> = {
  en: async () => ({
    language: "en",
    strings: (await import("../locales/english.ts")).ENGLISH,
  }),
  id: async () => ({
    language: "id",
    strings: (await import("../locales/indonesian.ts")).INDONESIAN,
  }),
};

/** The languages with a locale. */
const LANGUAGES = Object.keys(LOCALES) as readonly Language[];

/** Loads the locale of `language`; rejects when it does not load. */
export function loadLocale(language: Language): Promise<Locale> {
  return LOCALES[language]();
}

/**
 * The language of the staff interface: `chosen`, the one the staff member
 * chose, when they chose one; otherwise the first of the browser's
 * `languages`, BCP 47 tags such as `id-ID`, that has a locale; otherwise
 * English.
 */
export function shownLanguage(
  chosen: Language | null,
  languages: readonly string[],
): Language {
  return chosen ?? selectLanguage(languages, LANGUAGES) ?? "en";
}
