/**
 * A table of statements in a pasted text, each of which belongs in one of its
 * columns, such as "Benar" and "Salah", and what states its answers.
 */
import { asRead, MAX_OPTIONS } from "../../answers/asked.ts";
import { lettersOf } from "../plain-question.ts";

/** A statement, as its row has it. */
export interface Stated {
  /** Its number or its letter, or else its place, from 1. */
  readonly label: string;
  readonly text: string;
  /** The places of the columns that are marked for it. */
  readonly ticked: readonly number[];
}

/** A table of statements. */
export interface StatementTable {
  /** The heading of each column in which a statement may belong. */
  readonly columns: readonly string[];
  /** What the heading of the statements says of them, or nothing. */
  readonly about: string;
  readonly statements: readonly Stated[];
  /** Whether it holds nothing that is left out here, or left open. */
  readonly isWhole: boolean;
}

/** What an answer says of the statements of a table. */
export interface Judged {
  /** The places of the columns that it may name, for each statement. */
  readonly columns: readonly (readonly number[])[];
  /** The whole of it, where it says more than those. */
  readonly reason?: string;
}

/**
 * The places of the columns that each name may mean: a heading, the first
 * letters of its words, or its first letter alone.
 */
export function namesOf(
  columns: readonly string[],
): ReadonlyMap<string, readonly number[]> {
  const names = new Map<string, readonly number[]>();
  for (const [index, column] of columns.entries()) {
    const name = column.toLowerCase();
    const initials = name.match(/(?<![\p{L}\p{N}])\p{L}/gu)?.join("") ?? name;
    for (const each of new Set([name, initials, initials.slice(0, 1)])) {
      names.set(each, [...(names.get(each) ?? []), index]);
    }
  }
  return names;
}

/** What matches one of `names`, whole. */
function patternOf(names: Iterable<string>): string {
  const all = [...names]
    .sort((one, other) => other.length - one.length)
    .map((name) =>
      name
        .replaceAll(/[\\^$.*+?()[\]{}|/]/g, String.raw`\$&`)
        .replaceAll(" ", String.raw`\s+`),
    );
  return String.raw`(?:${all.join("|")})(?![\p{L}\p{N}])`;
}

/** What stands between two answers that follow one another. */
const BESIDE = String.raw`[\s.,;&+/\u2013\u2014-]+(?:(?:dan|and)\s+)?`;

/** The words of an answer that say nothing of it. */
const FILLING = /\b(?:dan|and|pernyataan|statements?|nomor|no|number)\b/gi;

/**
 * What matches the answers of a table with some of `columns` as a key has
 * them: one behind the other.
 */
export function judgedPattern(columns: Iterable<string>): string {
  const names = [...namesOf([...columns]).keys()];
  const name = patternOf(names);
  const letters = names.filter((each) => each.length === 1).join("");
  return String.raw`(?:[${letters}]{2,${String(MAX_OPTIONS)}}(?![\p{L}\p{N}])|${name}(?:${BESIDE}${name})*)[.)]*`;
}

/** An answer of a table, and what it is read by. */
interface Answer {
  /** It, with a space between letters that it states without one. */
  readonly said: string;
  readonly names: ReadonlyMap<string, readonly number[]>;
  /** A name of a column. */
  readonly alone: RegExp;
  /** The number of a statement, the name of its column, and another's. */
  readonly labelled: RegExp;
}

/** What `words` are read by as an answer of a table. */
function answerOf(
  words: string,
  { columns, statements }: StatementTable,
): Answer {
  const names = namesOf(columns);
  const name = patternOf(names.keys());
  const letters = Array.from(words.trim().toLowerCase());
  const areLetters =
    letters.length === statements.length &&
    letters.every((letter) => names.has(letter));
  return {
    said: areLetters ? letters.join(" ") : words,
    names,
    alone: new RegExp(String.raw`(?<![\p{L}\p{N}])${name}`, "giu"),
    labelled: new RegExp(
      String.raw`(?<![\p{L}\p{N}])\(?(\d{1,3}|(?:[a-z]|[ivx]{2,5})(?!\p{L}))\)?\s*[.:=\u2013-]?\s*\(?(${name})(${BESIDE}${name}(?![.)]\s*\S))?`,
      "giu",
    ),
  };
}

/** Whether each statement of `table` has a mark that answers it. */
export function isTicked({ statements }: StatementTable): boolean {
  return statements.every(({ ticked }) => ticked.length > 0);
}

/** Whether `words` name a column of `table`. */
export function namesColumn(
  words: string,
  { columns }: StatementTable,
): boolean {
  const name = patternOf(columns.map((column) => column.toLowerCase()));
  return new RegExp(String.raw`(?<![\p{L}\p{N}])${name}`, "iu").test(words);
}

/** Whether `words` begin with the answer of a statement of `table`. */
export function isJudging(words: string, table: StatementTable): boolean {
  const { said, alone, labelled } = answerOf(words, table);
  return [alone, labelled].some((pattern) => said.search(pattern) === 0);
}

/**
 * What `answer` states of the statements of `table`: their columns in their
 * order, also as letters without a space, or each behind the number of its
 * statement, where reasons may stand if no statement is left out. It is
 * `undefined` where it says anything else, such as the keys of questions.
 */
export function judgedBy(
  answer: string,
  table: StatementTable,
): Judged | undefined {
  const { statements } = table;
  const { said, names, alone, labelled } = answerOf(answer, table);
  const isBare = (words: string) =>
    lettersOf(words.replaceAll(FILLING, "")) === "";
  const meant = (name: string) => names.get(asRead(name).toLowerCase()) ?? [];
  const inOrder = said.match(alone) ?? [];
  if (isBare(said.replaceAll(alone, ""))) {
    return inOrder.length === 0 || inOrder.length > statements.length
      ? undefined
      : { columns: inOrder.map(meant) };
  }
  const labels = statements.map(({ label }) => label.toLowerCase());
  const columns = labels.map((): readonly number[] => []);
  for (const [, label = "", name = "", other] of said.matchAll(labelled)) {
    const place = labels.indexOf(label.toLowerCase());
    if (place === -1 || other !== undefined) {
      return undefined;
    }
    columns[place] = [...(columns[place] ?? []), ...meant(name)];
  }
  if (isBare(said.replaceAll(labelled, ""))) {
    return { columns };
  }
  return columns.every((places) => places.length > 0)
    ? { columns, reason: said }
    : undefined;
}

/**
 * The place of the right column of each statement: the one that its ticks and
 * `answers` name, none of which may say anything else.
 */
export function rightsOf(
  { statements }: StatementTable,
  answers: readonly (Judged | undefined)[],
): readonly (number | undefined)[] {
  return statements.map(({ ticked }, index) => {
    const named = new Set([
      ...ticked,
      ...answers.flatMap((answer) => answer?.columns[index] ?? []),
    ]);
    const [right] = named;
    return named.size === 1 && !answers.includes(undefined) ? right : undefined;
  });
}
