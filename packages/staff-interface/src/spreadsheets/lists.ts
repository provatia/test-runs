/**
 * Lists that a person fills in, or has already, and hands over, as a workbook
 * or as separated values: their columns, found by their headings, their rows,
 * and each fault by its place in the spreadsheet, what stands there, and what
 * may.
 */
import { asSeen, plain } from "../language/entered-text.ts";
import { readSeparatedValues, RowError } from "./separated-values.ts";
import {
  type CellValue,
  letters,
  readWorkbook,
  type SheetRow,
  type Workbook,
  writeWorkbook,
} from "./workbook.ts";

/** What a field that takes a list accepts. */
export const LIST_TYPES = [".xlsx", ".csv", ".tsv", ".txt"];

export interface ListColumn {
  /** The identifier of the column, by which the API names it. */
  readonly id: string;
  /**
   * What a file may call it, whatever the case and the spaces: first the
   * heading of an empty list.
   */
  readonly headings: readonly [string, ...string[]];
  /**
   * What else lists call it, however they punctuate that: a file is searched
   * for the first of them first.
   */
  readonly otherHeadings?: readonly string[];
  /** What may stand in it, as a refused list says it. */
  readonly rule: string;
  /** Whether `content` may, for what is known without the platform. */
  readonly isAccepted?: (content: string) => boolean;
  /** Whether a list must have it. */
  readonly isRequired?: boolean;
  /** Whether what is typed in it is a number. */
  readonly isNumber?: boolean;
  /** Whether it holds several names, with a semicolon between two. */
  readonly isOfSeveral?: boolean;
}

export interface ListRow {
  /** The number beside it in the spreadsheet. */
  readonly number: number;
  /**
   * What stands in it as a reader sees it, by the identifier of the column:
   * nothing in a column that the file does not have.
   */
  readonly cells: Readonly<Record<string, string>>;
  /** Whether the spreadsheet hides it, as a filter does. */
  readonly isHidden?: boolean;
}

/** Why a list is refused. */
export interface ListFault {
  /** The number beside the row in the spreadsheet. */
  readonly row: number;
  /** What the file calls the column. */
  readonly column: string;
  /** What stands there. */
  readonly content: string;
  /** What may stand there. */
  readonly accepted: string;
}

/** What is said of a fault that is of no one column's rule. */
export interface ListWords {
  /** Of a heading that is missing. */
  readonly missing: string;
  /** Of a heading that stands above two columns. */
  readonly once: string;
  /** Of a value that stands in row `row` too. */
  readonly alsoAt: (row: number) => string;
  /** Of a number whose last digits a spreadsheet did not keep. */
  readonly shortened: string;
  /** Of a cell whose formula gives an error. */
  readonly formulaError: string;
  /** Of a cell that a spreadsheet took for a date. */
  readonly date: string;
  /** Of names between which a line breaks without a semicolon. */
  readonly broken: string;
  /** Of a row with a double quote out of its place. */
  readonly quote: string;
}

/** A column of a list, with what a file calls it. */
export interface ReadColumn extends ListColumn {
  readonly heading: string;
}

/** A part of a file that is not read, though something stands in it. */
export interface UnreadPart {
  /** A column that has a heading, another one, or a sheet. */
  readonly kind: "column" | "heading" | "sheet";
  /** The heading, the letters a spreadsheet gives the column, or the name. */
  readonly name: string;
}

/** A list as a file holds it. */
export interface ReadList {
  /**
   * The columns it has, but for one that a list may do without and in which
   * nothing stands.
   */
  readonly columns: readonly ReadColumn[];
  readonly unread: readonly UnreadPart[];
  /**
   * The rows that hold anything in those columns, or none where the headings
   * are at fault.
   */
  readonly rows: readonly ListRow[];
  /** Why it is refused, in the order of the rows, or nothing. */
  readonly faults: readonly ListFault[];
}

/** `name`, of a column or of what one lists, as names are compared. */
export function compared(name: string): string {
  return asSeen(name.replaceAll(/\s+/g, " ")).toLowerCase();
}

/** The workbook of a list of `rows`, or an empty one to fill in. */
export function writeList(
  columns: readonly ListColumn[],
  rows: readonly (readonly CellValue[])[] = [],
): Promise<Blob> {
  return writeWorkbook(
    columns.map(({ headings: [heading] }) => heading),
    rows,
    columns.map(({ isNumber = false }) => isNumber),
  );
}

/**
 * The fault of `row` in the column `column`, by what the file calls it if it
 * has it, where `accepted` may stand.
 */
export function faultAt(
  row: ListRow,
  {
    id,
    headings,
    heading = headings[0],
    rule,
  }: ListColumn & Partial<ReadColumn>,
  accepted: string = rule,
): ListFault {
  return {
    row: row.number,
    column: heading,
    content: row.cells[id] ?? "",
    accepted,
  };
}

/** What `file` holds, as that says and not its name. */
async function workbookOf(file: Blob): Promise<Workbook> {
  // A workbook is a ZIP archive, which starts so.
  if ((await file.slice(0, 2).text()) === "PK") {
    return readWorkbook(file);
  }
  const text = new TextDecoder("utf-8", { fatal: true });
  const rows = readSeparatedValues(text.decode(await file.arrayBuffer()));
  return { rows, otherSheets: [] };
}

/**
 * A number of more digits than a spreadsheet keeps of one, as it shows and
 * saves that: `3.27301E+15`.
 */
const SHORTENED = /^\d([.,]\d+)?E\+\d{2,}$/i;

/**
 * What a cell shows, and separated values hold, where a formula fails, in
 * Excel, Google Sheets (`#ERROR!`), or LibreOffice (`Err:502`).
 */
const FORMULA_ERROR =
  /^(?:#(?:N\/A|GETTING_DATA|NAME\?|(?:BLOCKED|BUSY|CALC|CONNECT|DIV\/0|ERROR|EXTERNAL|FIELD|NULL|NUM|PYTHON|REF|SPILL|TIMEOUT|VALUE)!)|Err:\d{3})$/i;

/** Where a line of a cell breaks, or a tab stands. */
const BREAKS = /[\t-\r]+/g;

/** Whether a line breaks within one of the names `text` holds. */
function isBroken(text: string): boolean {
  return text.split(";").some((name) => asSeen(name).search(BREAKS) !== -1);
}

/** The rows among which the headings are: a title may stand above them. */
const FIRST_ROWS = 20;

/** What a heading names. */
interface Named {
  readonly column: ListColumn;
  /** How many other names of the column a file is searched for first. */
  readonly rank: number;
}

/** `name` as names are compared that each file punctuates otherwise. */
export function spelled(name: string): string {
  return compared(name.replaceAll(/[^\p{L}\p{N}]+/gu, " ")).replaceAll(
    /\b(?:nomor|number)\b/g,
    "no",
  );
}

/** What names a column of `columns`: a heading of its own, then any other. */
function namesOf(
  columns: readonly ListColumn[],
): (heading: string) => Named | undefined {
  const own = new Map<string, Named>();
  const others = new Map<string, Named>();
  for (const column of columns) {
    for (const name of [column.id, ...column.headings]) {
      own.set(compared(name), { column, rank: 0 });
    }
    for (const [before, name] of (column.otherHeadings ?? []).entries()) {
      others.set(spelled(name), { column, rank: before + 1 });
    }
  }
  return (heading) =>
    own.get(compared(heading)) ?? others.get(spelled(heading));
}

/** Whether anything stands in `cells`. */
function isFilled(cells: readonly string[]): boolean {
  return cells.some((text) => text !== "");
}

/**
 * Whether more stands in `cells`, a column, than numbers that count it: none
 * greater than the lines there are, or each from 1 on above the one before,
 * as where lines were taken out, and from 1 again for each class.
 */
function isTelling(cells: readonly string[]): boolean {
  const numbers = cells.filter((text) => text !== "").map(Number);
  const isCounting =
    numbers.every((number) => number <= cells.length) ||
    numbers.every(
      (number, place) =>
        number === 1 || number > (numbers[place - 1] ?? Infinity),
    );
  return (
    !isCounting ||
    !numbers.every((number) => Number.isInteger(number) && number >= 0)
  );
}

/** The greatest of the numbers that count `cells`, or `NaN` for a column of others. */
function lastCounted(cells: readonly string[]): number {
  return isTelling(cells) || !isFilled(cells)
    ? NaN
    : cells.map(Number).reduce((one, other) => Math.max(one, other));
}

/** What {@link readColumns} finds. */
interface FoundColumns {
  /** Each column that the file has, with its place in it, from 0. */
  readonly columns: readonly (ReadColumn & { readonly place: number })[];
  readonly unread: readonly UnreadPart[];
  /** The rows below the headings. */
  readonly below: readonly SheetRow[];
  readonly faults: readonly ListFault[];
}

/**
 * The columns of `columns` that `rows` have, whose headings are the row among
 * the first that names the most of them. Of several that name one, that is
 * read in which more stands, where `key` is the column that tells the rows
 * apart. Of two that count them it is the one that counts further, as the
 * numbers from 1 do of candidates of whom some are in another room, and
 * otherwise the first by its names.
 */
function readColumns(
  rows: readonly SheetRow[],
  columns: readonly ListColumn[],
  key: string | undefined,
  words: ListWords,
): FoundColumns {
  const named = namesOf(columns);
  const counts = rows
    .slice(0, FIRST_ROWS)
    .map(
      ({ cells }) =>
        new Set(cells.flatMap((text) => named(text)?.column ?? [])).size,
    );
  const at = counts.indexOf(Math.max(...counts));
  const { number: row = 1, cells: headings = [] } = rows[at] ?? {};
  const below = rows.slice(at + 1);
  const cellsAt = (place: number) =>
    below.map(({ cells }) => asSeen(cells[place] ?? ""));

  const found: FoundColumns["columns"][number][] = [];
  const faults: ListFault[] = [];
  for (const column of columns) {
    const { id, isRequired = false } = column;
    const isBetter = id === key ? isTelling : isFilled;
    const [best, ...others] = headings
      .flatMap((text, place) => {
        const names = named(text);
        const heading = asSeen(text);
        return names?.column === column
          ? [{ place, heading, rank: names.rank, cells: cellsAt(place) }]
          : [];
      })
      .sort(
        (one, other) =>
          Number(isBetter(other.cells)) - Number(isBetter(one.cells)) ||
          (id === key && lastCounted(other.cells) - lastCounted(one.cells)) ||
          one.rank - other.rank,
      );
    const refuse = (heading: string, content: string, accepted: string) =>
      faults.push({ row, column: heading, content, accepted });
    if (best !== undefined && (isRequired || isFilled(best.cells))) {
      const { place, heading } = best;
      found.push({ ...column, place, heading });
      const isTwice = others.some(
        (each) =>
          compared(each.heading) === compared(heading) && isFilled(each.cells),
      );
      if (isTwice) {
        refuse(heading, heading, words.once);
      }
    } else if (isRequired) {
      refuse(column.headings[0], "", words.missing);
    }
  }

  const width = below.reduce(
    (most, { cells }) => Math.max(most, cells.length),
    0,
  );
  const unread = Array.from({ length: width }, (_, place) => place)
    .filter(
      (place) =>
        !found.some((column) => column.place === place) &&
        below.some(({ cells }) => asSeen(cells[place] ?? "") !== ""),
    )
    .map((place): UnreadPart => {
      const heading = asSeen(headings[place] ?? "");
      return heading === ""
        ? { kind: "column", name: letters(place) }
        : { kind: "heading", name: heading };
    });
  return { columns: found, unread, below, faults };
}

/**
 * The list `file` holds, in whose column `key` no two rows hold the same.
 *
 * @throws for a file that is neither a workbook nor text in UTF-8, or that
 * inflates to more than one may.
 */
export async function readList(
  file: Blob,
  columns: readonly ListColumn[],
  key: string | undefined,
  words: ListWords,
): Promise<ReadList> {
  let workbook;
  try {
    workbook = await workbookOf(file);
  } catch (error) {
    if (error instanceof RowError) {
      const { row } = error;
      const fault = { row, column: "", content: '"', accepted: words.quote };
      return { columns: [], unread: [], rows: [], faults: [fault] };
    }
    throw error;
  }
  const { below, ...read } = readColumns(workbook.rows, columns, key, words);
  const list = {
    columns: read.columns,
    unread: [
      ...read.unread,
      ...workbook.otherSheets.map((name) => ({ kind: "sheet", name }) as const),
    ],
  };
  if (read.faults.length > 0) {
    return { ...list, rows: [], faults: read.faults };
  }

  const rows: ListRow[] = [];
  const faults: ListFault[] = [];
  const earlier = new Map<string, number>();
  for (const { cells: texts, errors = [], dates = [], ...row } of below) {
    const cells = Object.fromEntries(
      read.columns.map(({ id, place }) => {
        const text = (texts[place] ?? "").replaceAll(BREAKS, " ");
        return [id, id === key ? plain(text) : asSeen(text)];
      }),
    );
    if (!isFilled(Object.values(cells))) {
      continue;
    }
    const listed = { ...row, cells };
    rows.push(listed);
    for (const column of read.columns) {
      const { id, place, isOfSeveral = false } = column;
      const content = cells[id] ?? "";
      const isKey = id === key && content !== "";
      const before = isKey ? earlier.get(content) : undefined;
      if (errors.includes(place) || FORMULA_ERROR.test(content)) {
        faults.push(faultAt(listed, column, words.formulaError));
      } else if (dates.includes(place)) {
        faults.push(faultAt(listed, column, words.date));
      } else if (isOfSeveral && isBroken(texts[place] ?? "")) {
        faults.push(faultAt(listed, column, words.broken));
      } else if (column.isAccepted?.(content) === false) {
        faults.push(faultAt(listed, column));
      } else if (isKey && SHORTENED.test(content)) {
        faults.push(faultAt(listed, column, words.shortened));
      } else if (before !== undefined) {
        faults.push(faultAt(listed, column, words.alsoAt(before)));
      } else if (isKey) {
        earlier.set(content, listed.number);
      }
    }
  }
  return { ...list, rows, faults };
}
