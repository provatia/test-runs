/** The strings of the formula editor, which load with it. */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings of the formula editor, in one language. */
export type FormulaEditorStrings = typeof ENGLISH;

/** The strings of the formula editor. */
export const formulaEditorStrings = partStrings<FormulaEditorStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
