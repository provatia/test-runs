/** The strings that only the examinations show, which load with them. */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings that only the examinations show, in one language. */
export type ExaminationsStrings = typeof ENGLISH;

/** The strings that only the examinations show. */
export const examinationsStrings = partStrings<ExaminationsStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
