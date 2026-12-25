/** The locales of a candidate's pages, each loaded as a page first needs it. */
import type { FirstStrings, Language, Locale } from "./locale.ts";

/** Loads the strings of the pages that the first load shows, in a language. */
export const FIRST_LOCALES: Readonly<
  Record<Language, () => Promise<Locale<FirstStrings>>>
> = {
  en: async () => ({
    language: "en",
    strings: (await import("./first/english.ts")).ENGLISH,
  }),
  id: async () => ({
    language: "id",
    strings: (await import("./first/indonesian.ts")).INDONESIAN,
  }),
};

/** Loads the strings of every page, in a language. */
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
