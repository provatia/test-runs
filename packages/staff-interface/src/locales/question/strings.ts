/** The strings of the question editor, which load with it. */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings of the question editor, in one language. */
export type QuestionStrings = typeof ENGLISH;

/** The strings of the question editor. */
export const questionStrings = partStrings<QuestionStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
