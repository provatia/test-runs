/**
 * Keys that stand together behind the questions of a text: answers, each of
 * the question with the number before it.
 */
import { MAX_OPTIONS } from "../../answers/asked.ts";
import { lettersOf } from "../plain-question.ts";
import { GIVEN, LETTERS } from "./answers.ts";
import { unmarked } from "./marks.ts";

/** Keys that stand together: answers, each of the question with its number. */
export interface Keys {
  /** What stands before them, empty for nothing. */
  readonly heading: string;
  readonly keys: readonly {
    readonly number: number;
    readonly stated: string;
    readonly words: string;
  }[];
}

/** What a right answer is worth, in the last cell of a row: `1 A 2`. */
const WORTH = String.raw`\s+\d{1,3}(?:[.,]\d+)?(?=\s+\d|$)`;

/**
 * The number of a question and what states its answer, such as `1. A`, `1-A`,
 * or `1. A5 B4`, or what `judged` matches. The number of the next is not the
 * points of a letter.
 */
export function keyOf(judged = "(?!)"): RegExp {
  return new RegExp(
    String.raw`(?<![\p{L}\p{N}])\(?(\d{1,3})(?:\s*[.):=\u2013-])?\s*((?:${GIVEN}[\s,;]*){2,${String(MAX_OPTIONS)}}(?=\(?\d|$)|${judged}(?=[\s,;|]*(?:\(?\d|$))|${LETTERS}(?![\p{L}\p{N}]))(?:${WORTH})?[\s,;|]*`,
    "giu",
  );
}

/** Such a key in a text without a table of statements. */
export const KEY = keyOf();

/** What heads keys that stand together, such as `Kunci jawaban paket 2:`. */
const HEADING =
  /^(?:[\p{L}\p{N}.]+\s+){0,3}(?:answers?|jawaban|keys?|kunci)(?:\s+[\p{L}\p{N}/&-]+){0,6}\s*:?$/iu;

/**
 * Whether `words` head the answers of the questions before them. Columns that
 * stand beside one another repeat their headings.
 */
export function headsAnswers(words: string): boolean {
  const heading = [...new Set(words.split("\t"))].join(" ");
  return /^\p{Lu}/u.test(heading) && HEADING.test(heading);
}

/** What heads a part of a text: `B. Essays`, `II. Essays`, or `Part 2`. */
const PART = /^(?:\(?(?:[a-z]|[ivx]+)[.)]\s*\p{L}|(?:bagian|part|section)\s)/iu;

/** `words` as a heading is known by, wherever it stands again. */
export function nameOf(words: string): string {
  return lettersOf(words).toLowerCase();
}

/** The name of the part that `words` head, if they may head one. */
export function partOf(words: string): string | undefined {
  return PART.test(words) ? nameOf(words) : undefined;
}

/** What `words` hold that `pattern` matches, if nothing else but a heading. */
export function keyedOf(words: string, pattern: RegExp): Keys | undefined {
  const bare = unmarked(words, new Set());
  const heading = bare.replaceAll(pattern, "").trim();
  const keys = [...bare.matchAll(pattern)].map(
    ([key, number, stated = ""]) => ({
      number: Number(number),
      stated,
      words: key.trim(),
    }),
  );
  return keys.length > 0 && (heading === "" || HEADING.test(heading))
    ? { heading, keys }
    : undefined;
}

/** The number of a question, alone in its cell. */
const NUMBER = /^\d{1,3}[.)]?$/;

/**
 * The keys in two rows, of which `above` has the numbers of the questions, and
 * `below` the answer beneath each, as `pattern` matches it behind its number.
 */
export function keysAcross(
  above: readonly string[],
  below: readonly string[],
  pattern: RegExp,
): Keys | undefined {
  const from = above.findIndex((cell) => NUMBER.test(cell));
  const headings = [...above.slice(0, from), ...below.slice(0, from)];
  const columns = Array.from(
    { length: Math.max(above.length, below.length) - from },
    (_none, index) => [above[from + index] ?? "", below[from + index] ?? ""],
  ).filter((cells) => cells.some((cell) => cell !== ""));
  if (
    from === -1 ||
    (from === 0 && columns.length < 2) ||
    !columns.every(
      ([number = "", answer]) => NUMBER.test(number) && answer !== "",
    )
  ) {
    return undefined;
  }
  const words = [...headings, ...columns.map((cells) => cells.join(" "))];
  const keyed = keyedOf(words.join(" ").trim(), pattern);
  return keyed?.keys.length === columns.length ? keyed : undefined;
}
