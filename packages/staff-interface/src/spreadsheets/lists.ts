/**
 * Lists that a person fills in and hands over, as a workbook or as separated
 * values: their columns, found by their headings, their rows, and each fault
 * by its place in the spreadsheet, what stands there, and what may.
 */
import { readSeparatedValues, RowError } from "./separated-values.ts";
import {
  type CellValue,
  readWorkbook,
  type SheetRow,
  writeWorkbook,
} from "./workbook.ts";

/** What a field that takes a list accepts. */
export const LIST_TYPES = [".xlsx", ".csv", ".tsv", ".txt"];

/** A column of a list. */
export interface ListColumn {
  /** The identifier of the column, by which the API names it. */
  readonly id: string;
  /**
   * What a file may call it, whatever the case and the spaces: first the
   * heading of an empty list.
   */
  readonly headings: readonly [string, ...string[]];
  /** What may stand in it, as a refused list says it. */
  readonly rule: string;
  /** Whether `content` may, for what is known without the platform. */
  readonly isAccepted?: (content: string) => boolean;
  /** Whether a list has it. */
  readonly isRequired?: boolean;
  /** Whether what is typed in it is a number. */
  readonly isNumber?: boolean;
}

/** A row of a list. */
export interface ListRow {
  /** The number beside it in the spreadsheet. */
  readonly number: number;
  /**
   * What stands in it, without the spaces around it, by the identifier of the
   * column: nothing in a column that the file does not have.
   */
  readonly cells: Readonly<Record<string, string>>;
}

/** Why a list is refused. */
export interface ListFault {
  /** The number beside the row in the spreadsheet. */
  readonly row: number;
  /** The heading of the column. */
  readonly column: string;
  /** What stands there. */
  readonly content: string;
  /** What may stand there. */
  readonly accepted: string;
}

/** What is said of a fault that is of no one column's rule. */
export interface ListWords {
  /** Of a heading that is none of `headings`. */
  readonly oneOf: (headings: readonly string[]) => string;
  /** Of a heading that is missing. */
  readonly missing: string;
  /** Of a value that stands in row `row` too. */
  readonly alsoAt: (row: number) => string;
  /** Of a row with a double quote out of its place. */
  readonly quote: string;
}

/** A list as a file holds it. */
export interface ReadList {
  /** Its rows, or none where its headings are at fault. */
  readonly rows: readonly ListRow[];
  /** Why it is refused, in the order of the rows, or nothing. */
  readonly faults: readonly ListFault[];
}

/** `name`, of a column or of what one lists, as names are compared. */
export function compared(name: string): string {
  return name.normalize().trim().replaceAll(/\s+/g, " ").toLowerCase();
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

/** The fault of `row` in `column`, where `accepted` may stand. */
export function faultAt(
  row: ListRow,
  { id, headings, rule }: ListColumn,
  accepted: string = rule,
): ListFault {
  return {
    row: row.number,
    column: headings[0],
    content: row.cells[id] ?? "",
    accepted,
  };
}

/** The rows of `file` that hold any text, by what it holds, not by its name. */
async function sheetOf(file: Blob): Promise<readonly SheetRow[]> {
  // A workbook is a ZIP archive, which starts so.
  if ((await file.slice(0, 2).text()) === "PK") {
    return readWorkbook(file);
  }
  const text = new TextDecoder("utf-8", { fatal: true });
  return readSeparatedValues(text.decode(await file.arrayBuffer()));
}

/**
 * The list `file` holds, whose first row that holds any text names some of
 * `columns`, and in whose column `key` no two rows hold the same.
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
  let sheet;
  try {
    sheet = await sheetOf(file);
  } catch (error) {
    if (error instanceof RowError) {
      const { row } = error;
      return {
        rows: [],
        faults: [{ row, column: "", content: '"', accepted: words.quote }],
      };
    }
    throw error;
  }
  const [heading = { number: 1, cells: [] }, ...lines] = sheet;
  const faults: ListFault[] = [];
  const places = new Map<string, number>();
  const width = sheet.reduce(
    (most, { cells }) => Math.max(most, cells.length),
    0,
  );
  for (let place = 0; place < width; place += 1) {
    const text = heading.cells[place] ?? "";
    const column = columns.find(({ id, headings }) =>
      [id, ...headings].some((each) => compared(each) === compared(text)),
    );
    if (column !== undefined && !places.has(column.id)) {
      places.set(column.id, place);
    } else if (text !== "" || lines.some(({ cells }) => cells[place])) {
      const headings = columns.map((each) => each.headings[0]);
      faults.push({
        row: heading.number,
        column: text,
        content: text,
        accepted: words.oneOf(headings),
      });
    }
  }
  for (const { id, headings, isRequired } of columns) {
    if (isRequired === true && !places.has(id)) {
      faults.push({
        row: heading.number,
        column: headings[0],
        content: "",
        accepted: words.missing,
      });
    }
  }
  if (faults.length > 0) {
    return { rows: [], faults };
  }
  const rows = lines.map(({ number, cells }) => ({
    number,
    cells: Object.fromEntries(
      [...places].map(([id, place]) => [id, (cells[place] ?? "").trim()]),
    ),
  }));
  const held = new Map<string, number>();
  for (const row of rows) {
    for (const column of columns) {
      const content = row.cells[column.id];
      if (content === undefined) {
        continue;
      }
      const earlier = column.id === key ? held.get(content) : undefined;
      if (column.isAccepted?.(content) === false) {
        faults.push(faultAt(row, column));
      } else if (earlier !== undefined) {
        faults.push(faultAt(row, column, words.alsoAt(earlier)));
      } else if (column.id === key) {
        held.set(content, row.number);
      }
    }
  }
  return { rows, faults };
}
