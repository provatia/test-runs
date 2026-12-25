/**
 * The locale of the player's elements that a screen shows, apart from the
 * strings of the interface, since it loads with the screens of the player
 * alone.
 */
import type { Locale } from "@provatia/player-components";
import { ENGLISH, INDONESIAN } from "@provatia/player-components/locales";

import type { Language } from "../locales/locale.ts";
import { useLanguage } from "../locales/localization.tsx";

/** The locale of the player's elements in each language. */
const LOCALES: Readonly<Record<Language, Locale>> = {
  en: ENGLISH,
  id: INDONESIAN,
};

/** The locale of the player's elements, in the screen's language. */
export function useElementLocale(): Locale {
  return LOCALES[useLanguage()];
}
