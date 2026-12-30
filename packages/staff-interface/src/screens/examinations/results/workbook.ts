/**
 * The results of an examination as a workbook for people: the platform's
 * comma-separated values, with the headings and the states in the language of
 * the interface, and each moment by the clock of whoever saves them, whose
 * time zone its heading names.
 */
import type { Language } from "../../../locales/locale.ts";
import type {
  ExaminationsStrings,
  ListEntryStrings,
} from "../../../locales/part-strings.ts";
import { readSeparatedValues } from "../../../spreadsheets/separated-values.ts";
import {
  type CellValue,
  writeWorkbook,
} from "../../../spreadsheets/workbook.ts";
import { timeZoneName } from "../../../time/time-zone.ts";

/** A number as the platform writes one, so that a text such as `0042` is none. */
const NUMBER = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:e[-+]?\d+)?$/i;

/** The platform's own columns that hold a moment. */
const MOMENTS: ReadonlySet<string> = new Set([
  "started_at",
  "completed_at",
  "released_at",
]);

/** The workbook of the results `exported`. */
export async function resultsWorkbook(
  exported: Blob,
  words: ExaminationsStrings["results"],
  { headings }: ListEntryStrings,
  language: Language,
): Promise<Blob> {
  const [first, ...rows] = readSeparatedValues(await exported.text());
  const named: Readonly<Record<string, string>> = {
    reference: headings.reference,
    name: headings.name,
    room: headings.room,
    groups: headings.groups,
    ...words.exportHeadings,
  };
  const statuses: Readonly<Record<string, string>> = words.statuses;
  // The platform's own columns come before those of the test's outcomes,
  // whatever these are named.
  const columns = (first?.cells ?? []).map((name, place, names) => ({
    name,
    isOwn: Object.hasOwn(named, name) && names.indexOf(name) === place,
  }));
  // A cell of a spreadsheet holds no time zone, and the file is passed on.
  const headingOf = (name: string) =>
    MOMENTS.has(name)
      ? `${named[name] ?? name} (${timeZoneName(language)})`
      : (named[name] ?? name);
  const valueOf = (cell: string, column?: string): CellValue => {
    if (column !== undefined && MOMENTS.has(column)) {
      return cell === "" ? undefined : new Date(cell);
    }
    switch (column) {
      case "status":
        return statuses[cell] ?? cell;
      case "attempt":
      case "rank":
      case "withdrawn":
      case "terminated":
      case "within_cut":
      case undefined:
        return cell === "true"
          ? words.yes
          : cell === "false"
            ? words.no
            : NUMBER.test(cell)
              ? Number(cell)
              : cell;
      default:
        // A text, such as the `attempt_id` that names the QTI document.
        return cell;
    }
  };
  const written = rows.map(({ cells }) =>
    columns.map(({ name, isOwn }, place) =>
      valueOf(cells[place] ?? "", isOwn ? name : undefined),
    ),
  );
  return writeWorkbook(
    columns.map(({ name, isOwn }) => (isOwn ? headingOf(name) : name)),
    written,
    columns.map((_, column) =>
      written.some((row) => typeof row[column] === "number"),
    ),
  );
}
