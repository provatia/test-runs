/** The strings of the access needs, which load with the areas that show them. */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings of the access needs, in one language. */
export type AccessNeedsStrings = typeof ENGLISH;

/** The strings of the access needs. */
export const accessNeedsStrings = partStrings<AccessNeedsStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
