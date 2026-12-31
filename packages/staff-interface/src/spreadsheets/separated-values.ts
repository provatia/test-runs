/**
 * Comma-separated values (RFC 4180), and those that a spreadsheet separates
 * by semicolons where a comma marks the decimals, as Excel does in Indonesia,
 * or by tabs.
 */
import type { SheetRow } from "./workbook.ts";

/** A row against the format, after which none can be told from the next. */
export class RowError extends Error {
  /** The number beside the row in a spreadsheet. */
  readonly row: number;

  constructor(row: number) {
    super(`row ${String(row)} holds a double quote that nothing closes`);
    this.row = row;
  }
}

/**
 * What stands between two values: what the most lines hold, since a title
 * above the headings may hold a comma, and so may a name.
 */
function separatorOf(text: string): string {
  const lines = text.replaceAll(/"[^"]*"/g, "").split(/[\r\n]/);
  const count = (separator: string) =>
    lines.filter((line) => line.includes(separator)).length;
  // Of two that as many lines hold, the one that text holds more seldom.
  return ["\t", ";", ","].reduce((most, separator) =>
    count(separator) > count(most) ? separator : most,
  );
}

/**
 * The rows of `text` that hold any text, each read as it is asked for, with
 * its values between `separator`, a comma as the assessment platform writes.
 *
 * @throws {RowError} for a row with a double quote out of its place, which
 * would take what follows it into one value.
 */
export function* separatedRows(
  text: string,
  separator = ",",
): Generator<SheetRow, void> {
  const value = new RegExp(
    `(?:"([^"]*(?:""[^"]*)*)"|([^"\r\n${separator}]*))(${separator}|\r\n?|\n|$)`,
    "y",
  );
  let cells: string[] = [];
  let number = 1;
  let end: string | undefined;
  while (value.lastIndex < text.length || end === separator) {
    const read = value.exec(text);
    if (read === null) {
      throw new RowError(number);
    }
    cells.push(read[1]?.replaceAll('""', '"') ?? read[2] ?? "");
    end = read[3];
    if (end !== separator) {
      if (cells.some((cell) => cell !== "")) {
        yield { number, cells };
      }
      cells = [];
      number += 1;
    }
  }
}

/**
 * All of the rows that {@link separatedRows} reads of `text`, by the
 * separator that most of its lines hold.
 */
export function readSeparatedValues(text: string): readonly SheetRow[] {
  return [...separatedRows(text, separatorOf(text))];
}

/** `rows` as comma-separated values, as the assessment platform reads them. */
export function writeSeparatedValues(
  rows: readonly (readonly string[])[],
): string {
  const written = (value: string) =>
    /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value;
  return rows.map((row) => `${row.map(written).join(",")}\r\n`).join("");
}
