/**
 * The strings that only the ways to a new test and its templates show, which
 * load with them.
 */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings of a new test and its templates, in one language. */
export type NewTestStrings = typeof ENGLISH;

/** The strings of a new test and its templates. */
export const newTestStrings = partStrings<NewTestStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
