/** The languages of the pages, and the strings of the choice among them. */
import { selectLanguage } from "@provatia/player-components/languages";

import type { Language } from "./locale.ts";

/** The name of each language with a locale, in itself. */
export const LANGUAGE_NAMES: Readonly<Record<Language, string>> = {
  en: "English",
  id: "Bahasa Indonesia",
};

/** The languages with a locale. */
export const LANGUAGES = Object.keys(LANGUAGE_NAMES) as readonly Language[];

/** The label of the choice, by the language of its page. */
export const CHOICE_LABELS: Readonly<Record<Language, string>> = {
  en: "Language",
  id: "Bahasa",
};

/**
 * The first of `preferred` with a locale, otherwise English: the languages
 * a candidate's record asks for, and those of the browser.
 */
export function languageOf(preferred: readonly string[]): Language {
  return selectLanguage(preferred, LANGUAGES) ?? "en";
}
