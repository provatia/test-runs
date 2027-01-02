/**
 * The questions of a spreadsheet, a row each, beneath a row of headings that
 * says what each column holds. Without one a topic reads as a question, and
 * the letter of a package as an answer: no question of the sheet is read.
 */
import { lettersOf } from "../plain-question.ts";
import { ANSWER_COLUMN, EXPLANATION, STATED } from "./answers.ts";
import { type Block, blockOf, unreadOf } from "./blocks.ts";
import { withoutInitials } from "./initials.ts";
import { isOfQuestion, lineOf, linesOf } from "./lines.ts";
import { LETTERED, letterOf } from "./options.ts";
import { namesOf } from "./statement-table.ts";
import { tablesIn } from "./table-rows.ts";

/** The cells of a row, of which some may have several lines. */
type Cells = readonly string[];

/**
 * The rows of cells that `text` holds, as a spreadsheet copies them: a cell
 * of several lines, or with a quotation mark, stands in quotation marks.
 */
export function rowsOf(text: string): readonly Cells[] {
  const rows: string[][] = [[]];
  for (const [, quoted, plain = "", after] of `${text}\n`.matchAll(
    /(?:"((?:[^"]|"")*)"(?=[\t\n])|([^\t\n]*))([\t\n])/g,
  )) {
    rows.at(-1)?.push((quoted?.replaceAll('""', '"') ?? plain).trim());
    if (after !== "\t") {
      rows.push([]);
    }
  }
  return rows.filter((row) => row.some((cell) => cell !== ""));
}

/** `text` with each such cell on one line, as the lines of a text are read. */
export function onLines(text: string): string {
  return text.replaceAll(
    /(?<=^|[\t\n])"((?:[^"]|"")*)"(?=[\t\n]|$)/g,
    (quoted, cell: string, at: number) =>
      /[\t\n]|""/.test(cell) &&
      (text[at - 1] === "\t" || text[at + quoted.length] === "\t")
        ? cell.replaceAll('""', '"').replaceAll(/\s+/g, " ")
        : quoted,
  );
}

/** A row of a sheet, by what its cells are. */
interface SheetRow {
  readonly number: string;
  readonly text: string;
  readonly options: Cells;
  readonly answer: string;
  readonly explanation: string;
}

/** The number of a question, alone in its cell. */
const COUNTED = /^(\d+)[.)]?$/;

function blockOfRow(row: SheetRow): Block {
  const { number, text, options, answer, explanation } = row;
  // An empty cell between two options would give those after it the letters
  // of others; the ones at the end are of rows with more options.
  const count = options.findLastIndex((cell) => cell !== "") + 1;
  if (count > 0 && answer !== "" && !STATED.test(answer)) {
    return unreadOf([text, ...options, answer]);
  }
  const counted = COUNTED.exec(number);
  const named = EXPLANATION.exec(explanation);
  const texts = options.slice(0, count);
  const lines = texts.map((cell) => lineOf(cell));
  const letters = lines.map(({ letter = "" }) =>
    letter < letterOf(count) ? letter : "",
  );
  const lettered = letters.filter(
    (letter, index) => letter === letterOf(index),
  );
  // A letter in one cell alone is an initial: `B. J. Habibie`.
  const others = new Set(letters.filter((letter) => letter !== ""));
  if (others.size > Math.max(1, lettered.length)) {
    return unreadOf([text, ...options, answer]);
  }
  const areLettered = lettered.length === count;
  const block = blockOf({
    number: counted === null ? undefined : Number(counted[1]),
    text: text.split("\n"),
    ...(count > 0 && {
      options: {
        texts: areLettered ? lines.map(({ rest }) => rest) : texts,
        isSmall: false,
      },
    }),
    answers: answer.split("\n"),
    explanation: explanation
      .slice(named?.[1] === undefined ? 0 : named[0].length)
      .split("\n"),
  });
  return block.kind === "question" && !areLettered && lettered.length > 1
    ? { ...block, lettered }
    : block;
}

/** Whether `cell` names a column of explanations. */
function headsExplanations(cell: string): boolean {
  return EXPLANATION.exec(cell)?.[0] === cell && cell !== "";
}

/** What heads a column that is of no option, each with what the column holds. */
const HEADS = {
  number: /^(?:no|nomor|number)(?:\.|(?:\.?\s+(?:soal|urut)))?$/i,
  text: /^(?:(?:(?:butir|isi|naskah|pokok|rumusan|teks|uraian)\s+)?(?:soal|pertanyaan)(?:\s+pilihan\s+ganda)?|questions?(?:\s+text)?|stem)$/i,
  explanation: { test: headsExplanations },
  answer: {
    test: (cell: string) =>
      ANSWER_COLUMN.test(cell) || /^(?:correct|solution)$/i.test(cell),
  },
} as const;

/** What heads the column of an option, by its letter or by its number. */
const OPTION_HEAD =
  /^(?:(?:answer|choice|jawaban|opsi|option|pilihan)\s+){0,2}\(?(?:([a-t])|(\d{1,2}))[.)]?$/i;

/** The kinds of columns that are of no option. */
type Kind = keyof typeof HEADS;

/** Where a sheet holds what, by its headings. */
interface Columns {
  readonly places: ReadonlyMap<Kind, number>;
  /** The place of each option in their order. */
  readonly options: readonly number[];
  /** Whether the options are counted, and an answer may be their number. */
  readonly areCounted: boolean;
  /** The headings of the columns that hold something else. */
  readonly others: Cells;
  /** The places of the columns that have no heading. */
  readonly unnamed: readonly number[];
}

/**
 * What the headings `heads` say of the columns, if they are any: one names the
 * questions, and others the options, the answers, or the explanations. They
 * say nothing where two name the same, or an option is missing, and are those
 * of keys where the row `below` has a number for a question.
 */
function columnsBy(heads: Cells, below: Cells = []): Columns | undefined {
  const places = new Map<Kind, number>();
  const options: number[] = [];
  const others: string[] = [];
  const unnamed: number[] = [];
  let areCounted = false;
  for (const [index, head] of heads.entries()) {
    const [, letter, number] = OPTION_HEAD.exec(head) ?? [];
    const kind = (Object.keys(HEADS) as Kind[]).find((each) =>
      HEADS[each].test(head),
    );
    if (letter !== undefined || number !== undefined) {
      const place = letter
        ? letter.toUpperCase().charCodeAt(0) - 65
        : Number(number) - 1;
      if (options[place] !== undefined) {
        return undefined;
      }
      options[place] = index;
      areCounted ||= number !== undefined;
    } else if (kind !== undefined) {
      if (places.has(kind)) {
        return undefined;
      }
      places.set(kind, index);
    } else if (head === "") {
      unnamed.push(index);
    } else {
      others.push(head);
    }
  }
  const count = Object.keys(options).length;
  return places.has("text") &&
    !COUNTED.test(below[places.get("text") ?? NaN] ?? "") &&
    count === options.length &&
    (count > 1 || places.has("answer") || places.has("explanation"))
    ? { places, options, areCounted, others, unnamed }
    : undefined;
}

/** The numbers of the right options, such as `3`, or `1, 3`. */
const COUNTED_RIGHT = /^\d{1,2}(?:\s*[,;&]\s*\d{1,2})*$/;

/** The place of the option of `texts` that has the words `answer`, or -1. */
function placeOf(answer: string, texts: Cells): number {
  const wordsOf = (text: string) => lettersOf(text).toLowerCase();
  return answer === ""
    ? -1
    : texts.findIndex((text) => wordsOf(lineOf(text).rest) === wordsOf(answer));
}

/** What `row` holds beneath `columns`. */
function sheetRowOf(
  { places, options, areCounted }: Columns,
  row: Cells,
): SheetRow {
  const cellOf = (kind: Kind) => row[places.get(kind) ?? NaN] ?? "";
  const answer = cellOf("answer");
  const texts = options.map((place) => row[place] ?? "");
  const own = placeOf(answer, texts);
  // "4" is the fourth option, unless it is the words of another.
  const isNumber =
    areCounted &&
    COUNTED_RIGHT.test(answer) &&
    (own === -1 || own === Number(answer) - 1);
  return {
    number: cellOf("number"),
    text: cellOf("text"),
    options: texts,
    answer: isNumber
      ? answer.replaceAll(/\d+/g, (number) => letterOf(Number(number) - 1))
      : answer,
    explanation: cellOf("explanation"),
  };
}

/** Whether the answer is the words of an option, or its first letter alone. */
function isByName({ options, answer }: SheetRow): boolean {
  const name = lettersOf(answer).toLowerCase();
  const isLetter =
    name.length === 1 && (options[name.charCodeAt(0) - 97] ?? "") !== "";
  return (
    !isLetter &&
    (placeOf(answer, options) !== -1 ||
      namesOf(options.map((cell) => lineOf(cell).rest)).has(name))
  );
}

/** Whether `row` has more than its question beneath `columns`. */
function isWhole(columns?: Columns, row: Cells = []): boolean {
  const { places, options = [] } = columns ?? {};
  return [...options, places?.get("answer"), places?.get("explanation")].some(
    (place = NaN) => (row[place] ?? "") !== "",
  );
}

/** Whether `row` has options by their letters. */
function hasOptions(row: Cells): boolean {
  return row.filter((cell) => LETTERED.test(cell)).length > 1;
}

/** Whether it is a line of a text: it ends with these, and has no answer. */
function isOfOptions(row: Cells): boolean {
  // A letter in a cell of its own is that of the words in the next.
  const cells = row
    .filter((cell) => cell !== "")
    .join("\t")
    .replaceAll(/(?<=^|\t)(\(?[a-z][.)])\t(?!\(?[a-z][.)])/gi, "$1 ")
    .split("\t");
  return (
    hasOptions(cells) &&
    LETTERED.test(cells.at(-1) ?? "") &&
    !cells.some((cell) => STATED.test(cell))
  );
}

/** Rows beneath headings, or those above the first. */
interface Section {
  readonly columns?: Columns;
  readonly heads: Cells;
  readonly rows: Cells[];
}

/** The sections of `rows`, of which the first has no headings. */
function sectionsOf(rows: readonly Cells[]): readonly Section[] {
  const sections: Section[] = [{ heads: [""], rows: [] }];
  for (const [index, row] of rows.entries()) {
    const columns = columnsBy(row, rows[index + 1]);
    if (columns === undefined) {
      sections.at(-1)?.rows.push(row);
    } else {
      sections.push({ columns, heads: row, rows: [] });
    }
  }
  return sections;
}

/**
 * Whether a table of statements begins in a section, at its headings or
 * beneath them. What stands beneath a row with options or an answer is none,
 * and so are options that read as the headings of their columns, such as the
 * letters in a picture.
 */
function hasStatements(
  { columns, heads, rows }: Section,
  index: number,
  sections: readonly Section[],
): boolean {
  const { [index - 1]: above } = sections;
  const all = [heads, ...rows];
  return [...tablesIn(all).keys()].some((start) =>
    start === 0
      ? columns?.options.length === 0 &&
        !isWhole(above?.columns, above?.rows.at(-1))
      : !isWhole(columns, all[start - 1]),
  );
}

/** How many cells a row has at least that is no line, whatever it says. */
const MANY_CELLS = 4;

/** Whether `rows` hold a question in lines, or what follows one. */
function areOfText(rows: readonly Cells[]): boolean {
  const text = rows.map((row) => row.join("\t")).join("\n");
  return linesOf(text, new Map()).some(isOfQuestion);
}

/**
 * The rows of a section that may be lines, since its headings do not fit them:
 * those with options where these name none, and short ones.
 */
function linesIn({ columns, heads, rows }: Section): readonly Cells[] {
  if (columns === undefined) {
    return rows;
  }
  const { places, options } = columns;
  const isCounted = (kind: Kind, row: Cells) =>
    COUNTED.test(row[places.get(kind) ?? NaN] ?? "");
  return rows.filter(
    (row) =>
      (options.length === 0 && isOfOptions(row)) ||
      (row.length < MANY_CELLS &&
        !isCounted("number", row) &&
        (row.length !== heads.length || isCounted("text", row))),
  );
}

/**
 * Whether `rows` without headings are those of a table, which may have lines
 * above it, and not questions in lines, or rows of these with their options.
 */
function areOfTable(rows: readonly Cells[]): boolean {
  const lettered = rows.filter(hasOptions);
  return (
    (rows.at(-1)?.length ?? 0) > 1 &&
    (lettered.length === 0 || !lettered.every(isOfOptions)) &&
    !areOfText(rows.filter(({ length }) => length < MANY_CELLS))
  );
}

/** Whether `row` says more than a number, which may be written beforehand. */
function isFilled(row: Cells): boolean {
  return !COUNTED.test(row.join(" ").trim());
}

/**
 * The blocks of `rows` where they are a sheet of questions, or another table,
 * and not the lines of a text, of which a table may be a part. What stands
 * alone in a row above the headings is a title. Headings of which one is over
 * several columns, as "Pilihan" may be over those of all options, do not say
 * which option is which.
 */
export function blocksOfRows(
  rows: readonly Cells[],
): readonly Block[] | undefined {
  const sections = sectionsOf(rows);
  const lacksHeadings = sections.length === 1;
  if (
    sections.some(hasStatements) ||
    (lacksHeadings ? !areOfTable(rows) : sections.map(linesIn).some(areOfText))
  ) {
    return undefined;
  }
  const areUnnamed = sections.some(
    ({ columns, rows }) =>
      columns?.options.length === 0 &&
      columns.unnamed.some((place) => rows.some((row) => row[place])),
  );
  if (lacksHeadings || areUnnamed) {
    return [{ ...unreadOf(rows.flat()), lacksHeadings: true }];
  }
  let areByName = false;
  const blocks: Block[] = [];
  const leaveOut = (cells: Cells) => {
    if (cells.some((cell) => cell !== "")) {
      blocks.push(unreadOf(cells));
    }
  };
  for (const { columns, heads, rows } of sections) {
    if (columns === undefined) {
      const isTitle = (row: Cells) =>
        row.length > 1 && row.filter((cell) => cell !== "").length === 1;
      leaveOut(rows.filter((row) => !isTitle(row)).flat());
      continue;
    }
    const asked = rows.slice(0, rows.findLastIndex(isFilled) + 1);
    leaveOut(columns.others);
    for (const place of columns.unnamed) {
      leaveOut(asked.map((row) => row[place] ?? ""));
    }
    leaveOut(asked.flatMap((row) => row.slice(heads.length)));
    leaveOut(asked.filter((row) => !isFilled(row)).flat());
    for (const row of asked.filter(isFilled)) {
      const held = sheetRowOf(columns, row);
      const block = blockOfRow(held);
      areByName ||= isByName(held);
      blocks.push(block.kind === "unread" ? unreadOf(row) : block);
    }
  }
  return withoutInitials(blocks, { areByName });
}
