/** What the browser is told of a page: its language, and its title. */
import type { Language } from "../locales/locale.ts";

/** The name of the software, the same in every language. */
export const PRODUCT = "Provatia";

/**
 * Tells the browser the `title` of the page shown in `language`, which ends
 * with `holder`, who holds the examination, once one is known.
 */
export function nameDocument(
  language: Language,
  title: string,
  holder = PRODUCT,
): void {
  document.documentElement.lang = language;
  document.title = `${title} – ${holder}`;
}
