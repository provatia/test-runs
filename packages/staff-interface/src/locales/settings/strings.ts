/** The strings that only the settings show, which load with them. */
import { partStrings } from "../part-strings.ts";
import type { ENGLISH } from "./english.ts";

/** The strings that only the settings show, in one language. */
export type SettingsStrings = typeof ENGLISH;

/** The strings that only the settings show. */
export const settingsStrings = partStrings<SettingsStrings>({
  en: async () => (await import("./english.ts")).ENGLISH,
  id: async () => (await import("./indonesian.ts")).INDONESIAN,
});
