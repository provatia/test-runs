/** The strings about candidates, which load with the screens that show them. */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings about candidates, in one language. */
export type CandidatesStrings = typeof ENGLISH;

/** The strings about candidates. */
export const candidatesStrings = partStrings<CandidatesStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
