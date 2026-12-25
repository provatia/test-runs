/**
 * The strings about any import of comma-separated values, which load with
 * the areas that have one.
 */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings about any import, in one language. */
export type CsvImportStrings = typeof ENGLISH;

/** The strings about any import. */
export const csvImportStrings = partStrings<CsvImportStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
