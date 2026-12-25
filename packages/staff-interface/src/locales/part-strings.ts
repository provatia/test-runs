/** The strings that load with the part of the interface that alone shows them. */
import { importedOnce } from "./imported-once.ts";
import type { Language } from "./locale.ts";
import { useLanguage } from "./localization.tsx";

/** The strings that a part alone shows, in one language. */
export interface PartStrings<Strings> {
  /** The strings in the screen's language. */
  readonly useStrings: () => Strings;
  /** Loads the strings in `language`, once. */
  readonly load: (language: Language) => Promise<Strings>;
}

/** The strings that `load` imports in each language. */
export function partStrings<Strings>(
  load: Readonly<Record<Language, () => Promise<Strings>>>,
): PartStrings<Strings> {
  const strings = {
    en: importedOnce(load.en),
    id: importedOnce(load.id),
  };
  return {
    useStrings: () => strings[useLanguage()].use(),
    load: (language) => strings[language].begin(),
  };
}
