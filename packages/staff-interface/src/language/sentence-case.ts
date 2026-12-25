/** A text that begins what is said, whose first letter is a capital. */
import type { Language } from "../locales/locale.ts";

/** `text` with a capital where it begins. */
export function sentenceCase(text: string, language: Language): string {
  return `${text.charAt(0).toLocaleUpperCase(language)}${text.slice(1)}`;
}
