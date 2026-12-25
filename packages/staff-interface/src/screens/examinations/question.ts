/** What a question of an examination is called. */
import type { ExaminationsStrings } from "../../locales/part-strings.ts";

/**
 * The name of the question `number` of its test, of those up to
 * `last_number` where an item holds several, or its title in a test that
 * gives each candidate its questions in an order of its own.
 */
export function questionName(
  {
    number,
    last_number: last,
    title,
  }: {
    readonly number?: number;
    readonly last_number?: number;
    readonly title?: string;
  },
  strings: ExaminationsStrings,
): string {
  return number === undefined
    ? (title ?? "")
    : last === undefined
      ? strings.marking.question(number)
      : strings.marking.questions(number, last);
}
