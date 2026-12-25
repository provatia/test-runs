/** The strings that only the item bank shows, which load with it. */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings that only the item bank shows, in one language. */
export type ItemBankStrings = typeof ENGLISH;

/** The strings that only the item bank shows. */
export const itemBankStrings = partStrings<ItemBankStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
