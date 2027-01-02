import type { SupportStrings } from "./locale.js";
import type { ShippedWords } from "./selection.js";

/**
 * The names of the supports and the words of their cards, which only a
 * candidate given one reads.
 */
export const SUPPORT_WORDS: ShippedWords<SupportStrings> = {
  en: async () => (await import("./supports-english.js")).ENGLISH_SUPPORTS,
  id: async () =>
    (await import("./supports-indonesian.js")).INDONESIAN_SUPPORTS,
};
