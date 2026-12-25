import type { LaterStrings } from "./locale.js";
import type { ShippedWords } from "./selection.js";

/** The words of the components that no first question needs. */
export const LATER_WORDS: ShippedWords<LaterStrings> = {
  en: async () => (await import("./later-english.js")).ENGLISH_LATER,
  id: async () => (await import("./later-indonesian.js")).INDONESIAN_LATER,
};
