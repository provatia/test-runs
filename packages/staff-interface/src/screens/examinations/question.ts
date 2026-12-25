/** What a question of an examination is called. */
import type { ExaminationsStrings } from "../../locales/examinations/strings.ts";

/**
 * The name of the question `number` of its test, or its title in a test
 * that gives each candidate its questions in an order of its own.
 */
export function questionName(
  { number, title }: { readonly number?: number; readonly title?: string },
  strings: ExaminationsStrings,
): string {
  return number === undefined
    ? (title ?? "")
    : strings.marking.question(number);
}
