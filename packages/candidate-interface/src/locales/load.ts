/** The locales of every string, each loaded as a page first needs it. */
import { selectLanguage } from "@provatia/player-components/languages";

import type { Language, Locale } from "./locale.ts";

/** Loads the locale of each language. */
export const LOCALES: Readonly<Record<Language, () => Promise<Locale>>> = {
  en: async () => ({
    language: "en",
    strings: (await import("./english.ts")).ENGLISH,
  }),
  id: async () => ({
    language: "id",
    strings: (await import("./indonesian.ts")).INDONESIAN,
  }),
};

/** The languages with a locale. */
export const LANGUAGES = Object.keys(LOCALES) as readonly Language[];

/**
 * The first of `preferred` with a locale, otherwise English: the languages
 * a candidate's record asks for, and those of the browser.
 */
export function languageOf(preferred: readonly string[]): Language {
  return selectLanguage(preferred, LANGUAGES) ?? "en";
}
