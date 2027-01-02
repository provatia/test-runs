/** The lines of a text, and what the first words of each say it is. */
import { answerIn, behindOptions, EXPLAINED, EXPLANATION } from "./answers.ts";
import {
  headsAnswers,
  KEY,
  keyedOf,
  keyOf,
  type Keys,
  keysAcross,
} from "./keys.ts";
import { LOST_TABLE } from "./marks.ts";
import {
  LETTERED,
  NUMBERED,
  type Options,
  optionsAt,
  type Row,
  unboxed,
  widthOf,
} from "./options.ts";
import type { PartsOf } from "./parts.ts";
import { withoutPlaces } from "./places.ts";
import { judgedPattern, type StatementTable } from "./statement-table.ts";
import { tablesIn } from "./table-rows.ts";

/** A line that holds something, and what its first words say it is. */
export interface Line {
  readonly words: string;
  /** The keys it holds, if it holds nothing else. */
  readonly keyed?: Keys | undefined;
  /** Whether an empty line stands before it. */
  readonly followsBlank: boolean;
  /** The number it begins with. */
  readonly number?: number | undefined;
  /**
   * The last number that it counts to from there, which is another where it
   * counts its sentences: `(1) One. (2) Two.`.
   */
  readonly counted?: number | undefined;
  /** The letter it begins with, as a capital. */
  readonly letter?: string | undefined;
  /** What stands after its number or its letter, or else the whole. */
  readonly rest: string;
  /** What it states as the answer, if it is the line of one. */
  readonly answer?: string | undefined;
  /** Whether it states the answer of a question beneath it, which is not read. */
  readonly isAbove?: boolean;
  /** The options whose lines it holds, if it holds those. */
  readonly options?: Options | undefined;
  /** The table of statements whose rows it holds, if it holds those. */
  readonly table?: StatementTable | undefined;
}

/** What says the number of a question without a full stop, on a line before it. */
const TITLED =
  /^(?:(?:soal|pertanyaan|question)\s+(?:(?:nomor|no\.?)\s*)?|(?:nomor|no\.?)(?:\s+soal)?\s*:?\s*)(\d{1,3})\s*(?:[:.)]\s*|$)/i;

/** A letter in the place of a tick, before that of an option. */
const MARKED = /^[vx]\s+(?=\(?[a-z][.)]\s)/i;

/** The asterisks that stand for bold where a line begins with it. */
const BOLD = /^(\*{1,2})(?=\S)(.+?)\1/;

/** The last number of those in `words` that go on counting from `number`. */
function countedTo(number: number, words: string): number {
  let last = number;
  for (const [, digits] of words.matchAll(/\((\d{1,3})\)/g)) {
    last = Number(digits) === last + 1 ? last + 1 : last;
  }
  return last;
}

/**
 * The line of `words`, which stand in one, are trimmed, and are not empty, in
 * a text whose keys `pattern` matches.
 */
export function lineOf(
  words: string,
  followsBlank = false,
  pattern = KEY,
): Line {
  const before = NUMBERED.exec(words) ?? TITLED.exec(words);
  const number = before === null ? undefined : Number(before[1]);
  const lettered = LETTERED.exec(words);
  return {
    words,
    keyed: keyedOf(words, pattern),
    followsBlank,
    number,
    counted: number === undefined ? undefined : countedTo(number, words),
    letter: lettered?.[1]?.toUpperCase(),
    rest: words.slice((before ?? lettered)?.[0].length ?? 0),
    answer: answerIn(words),
  };
}

/** A line that says which page it is on, and no more. */
const PAGE = /^(?:hal(?:aman)?|page)\.?\s+\d+(?:\s*(?:dari|of|\/)\s*\d+)?$/i;

/** What says whose a document is, in a line that names no source. */
const OWNED =
  /^(?!sumber|source).*(?:\u00a9|https?:|\bwww\.|\.(?:com|id|net|org)\b)/i;

/** How often a line stands in a text at least that is the foot of its pages. */
const PAGES = 3;

/** How often a line stands among `lines`. */
function countIn(lines: readonly string[]): (line: string) => number {
  const counts = new Map<string, number>();
  for (const line of lines.map(withoutPlaces)) {
    counts.set(line, (counts.get(line) ?? 0) + 1);
  }
  return (line) => counts.get(withoutPlaces(line)) ?? 0;
}

/**
 * `lines` without the feet of their pages, which a PDF copies among those of
 * the questions.
 */
function withoutFeet(lines: readonly string[]): readonly string[] {
  const count = countIn(lines);
  return lines.filter((line) => {
    const words = withoutPlaces(line).trim();
    return !PAGE.test(words) && !(count(line) >= PAGES && OWNED.test(words));
  });
}

/**
 * `line`, whose cells are the row `index` of `rows`. A number alone in the
 * first cell is that of the question beside it, where none stands beneath it.
 */
function numbered(
  line: string,
  rows: readonly (readonly string[])[],
  index: number,
): string {
  const { [index]: [number = "", ...cells] = [], [index + 1]: below = [] } =
    rows;
  const [words, ...others] = cells.filter((cell) => cell !== "");
  return /^\d{1,3}$/.test(number) &&
    words !== undefined &&
    others.length === 0 &&
    below.length > 1 &&
    below[0] === ""
    ? `${number}. ${words}`
    : line.trim();
}

/** Whether `line` names an explanation, and not as the first word of a text. */
export function isExplanation({ words }: Line): boolean {
  return EXPLANATION.exec(words)?.[1] !== undefined;
}

/** Whether `line` begins a question, or is one of what follows its text. */
export function isOfQuestion(line: Line): boolean {
  const { number, answer, keyed, options, table } = line;
  return (
    [number, answer, keyed, options, table].some(
      (each) => each !== undefined,
    ) || isExplanation(line)
  );
}

/** Whether `line` may name an explanation, as one behind options does. */
function namesExplanation({ words }: Line): boolean {
  return /^\p{Lu}/u.test(words) && EXPLANATION.test(words);
}

/** A number alone, as that of a page is, or the lower half of a fraction. */
const NUMBER_ALONE =
  /^(?:(?:hal(?:aman)?|page)\s*\|\s*)?[\u2013\u2014-]?\s*\d{1,3}\s*[\u2013\u2014-]?(?:\s*\|\s*(?:hal(?:aman)?|page))?$/i;

/** The letter of an option at the end of a line, whose words are in the next. */
const LETTER_LAST = /(?:^|\s)\(?[A-Za-z][.)]$/;

/**
 * What `line` is, as far as options are concerned, behind the words `before`
 * in a text that has it `count` times.
 */
function kindOf(line: Line, before: string, count: number): Row["kind"] {
  const { words, number, letter, answer, keyed, table } = line;
  if (letter !== undefined) {
    return "text";
  }
  if (
    answer !== undefined ||
    behindOptions(words) !== undefined ||
    namesExplanation(line)
  ) {
    return "closing";
  }
  if (
    keyed !== undefined ||
    table !== undefined ||
    headsAnswers(words) ||
    (!LETTER_LAST.test(before) &&
      (count >= PAGES || NUMBER_ALONE.test(withoutPlaces(words))))
  ) {
    return "other";
  }
  return number === undefined ? "text" : "counted";
}

/**
 * `lines`, those of options that stand together as one, with the marked words
 * `parts` of their sentences.
 */
function withOptions(lines: readonly Line[], parts: PartsOf): readonly Line[] {
  const count = countIn(lines.map(({ words }) => words));
  const rows = lines.map((line, index) => {
    const { words: before = "" } = lines[index - 1] ?? {};
    return { ...line, kind: kindOf(line, before, count(line.words)) };
  });
  const width = widthOf(rows);
  const found: Line[] = [];
  let from = 0;
  for (const [index, line] of lines.entries()) {
    if (index < from) {
      continue;
    }
    const isClosed = /^(?:closing|other)$/.test(rows[index]?.kind ?? "");
    const options = isClosed ? undefined : optionsAt(rows, index, width, parts);
    if (options === undefined) {
      found.push(line);
      continue;
    }
    const before = options.sentence ?? line.words.slice(0, options.at).trim();
    // Behind a number alone, nothing is asked: letters there are of a list.
    if (/^\(?\d{1,3}[.)]?$/.test(before)) {
      found.push(...lines.slice(index, options.end));
      from = options.end;
      continue;
    }
    if (before !== "") {
      found.push(lineOf(before, line.followsBlank));
    }
    const words = options.written.join("\n");
    const followsBlank = line.followsBlank && before === "";
    found.push({ words, followsBlank, rest: words, options });
    from = options.end;
  }
  return found;
}

/**
 * The lines of `text`, whose sentences have the marked words `parts`: the rows
 * of a table of statements are one, and so are the lines of options that stand
 * together.
 */
export function linesOf(text: string, parts: PartsOf): readonly Line[] {
  const written = withoutFeet(text.split("\n"));
  const rows = written.map((line) =>
    line.split("\t").map((cell) => cell.trim()),
  );
  const tables = tablesIn(rows);
  const columns = [...tables.values()].flatMap(({ table }) => table.columns);
  const pattern =
    columns.length === 0 ? KEY : keyOf(judgedPattern(new Set(columns)));
  const lines: Line[] = [];
  let followsBlank = false;
  let from = 0;
  for (const [index, line] of written.entries()) {
    if (index < from) {
      continue;
    }
    const { table, end } = tables.get(index) ?? {};
    if (table !== undefined && end !== undefined) {
      const held = rows
        .slice(index, end)
        .map((cells) => cells.filter((cell) => cell !== "").join(" "));
      const words = `${held.join("\n")} ${LOST_TABLE}`;
      lines.push({ words, followsBlank, rest: words, table });
      followsBlank = false;
      from = end;
      continue;
    }
    const keyed = keysAcross(rows[index] ?? [], rows[index + 1] ?? [], pattern);
    if (keyed !== undefined) {
      from = index + 2;
      const words = written.slice(index, from).join("\n").trim();
      lines.push({ ...lineOf(words, followsBlank), keyed });
      followsBlank = false;
      continue;
    }
    const plain = unboxed(numbered(line, rows, index))
      .replace(MARKED, "\u2713 ")
      .replace(BOLD, "$2");
    for (const piece of plain.split(EXPLAINED)) {
      const words = piece.trim();
      if (words !== "") {
        lines.push(lineOf(words, followsBlank, pattern));
      }
      followsBlank = words === "";
    }
  }
  return withOptions(lines, parts);
}

/** Whether `text` holds two keys or more, and nothing else but what heads them. */
export function areKeys(text: string): boolean {
  const lines = linesOf(text, new Map());
  return (
    lines.every(
      ({ keyed, words }) => keyed !== undefined || headsAnswers(words),
    ) && lines.flatMap(({ keyed }) => keyed?.keys ?? []).length > 1
  );
}
