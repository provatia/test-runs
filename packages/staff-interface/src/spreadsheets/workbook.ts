/**
 * Workbooks of one sheet, as Excel, LibreOffice, Numbers, and Google Sheets
 * open and save them (ECMA-376-1, SpreadsheetML): written from rows of
 * values, and read back as the text of each cell.
 */
import { openArchive, writeArchive } from "./zip.ts";

/** The media type of a workbook. */
const WORKBOOK_TYPE =
  "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/**
 * What a cell holds: a text, which stays one whatever it looks like, so that
 * the number `0042` keeps its zeros and `=1+1` is no formula; a number; a
 * moment, shown in the time zone of whoever saves the file; or nothing.
 */
export type CellValue = Date | number | string | undefined;

/** A row as a spreadsheet numbers it, with the text of each of its cells. */
export interface SheetRow {
  /** The number beside the row, from 1. */
  readonly number: number;
  readonly cells: readonly string[];
}

/** What a workbook shows whoever opens it. */
export interface Workbook {
  /** The rows of its first sheet that hold any text. */
  readonly rows: readonly SheetRow[];
  /** The names of its other sheets that hold anything. */
  readonly otherSheets: readonly string[];
}

/** The bytes the files of a workbook that is read may inflate to together. */
const MAX_INFLATED_BYTES = 64 * 1024 * 1024;

const MAIN = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELATIONSHIPS =
  "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE = "http://schemas.openxmlformats.org/package/2006";
const DECLARATION = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>';

/** The styles of `styles.xml`, by their places in it. */
const STYLE = { usual: 0, text: 1, heading: 2, moment: 3 };

/** The rows whose text is compressed at once. */
const ROWS_AT_ONCE = 200;

/** The files of a workbook but for its sheet, by path. */
const FRAME: Readonly<Record<string, string>> = {
  "[Content_Types].xml": `<Types xmlns="${PACKAGE}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="${WORKBOOK_TYPE}.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>`,
  "_rels/.rels": `<Relationships xmlns="${PACKAGE}/relationships"><Relationship Id="rId1" Type="${RELATIONSHIPS}/officeDocument" Target="xl/workbook.xml"/></Relationships>`,
  "xl/_rels/workbook.xml.rels": `<Relationships xmlns="${PACKAGE}/relationships"><Relationship Id="rId1" Type="${RELATIONSHIPS}/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="${RELATIONSHIPS}/styles" Target="styles.xml"/></Relationships>`,
  "xl/workbook.xml": `<workbook xmlns="${MAIN}" xmlns:r="${RELATIONSHIPS}"><sheets><sheet name="1" sheetId="1" r:id="rId1"/></sheets></workbook>`,
  // Number format 49 is text, and 22 a date with its time, in the order of
  // the reader's own system (ECMA-376-1, 18.8.30).
  "xl/styles.xml": `<styleSheet xmlns="${MAIN}"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="4"><xf/><xf numFmtId="49" applyNumberFormat="1"/><xf fontId="1" applyFont="1"/><xf numFmtId="22" applyNumberFormat="1"/></cellXfs></styleSheet>`,
};

/** `text` as XML writes it, without the characters XML has none of. */
function escaped(text: string): string {
  return text
    .replaceAll(
      /[^\t\n\r\u{20}-\u{D7FF}\u{E000}-\u{FFFD}\u{10000}-\u{10FFFF}]/gu,
      "",
    )
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

/** The letters of the column at `place`, from 0: `A`, `B`, up to `XFD`. */
export function letters(place: number): string {
  const before = Math.floor(place / 26) - 1;
  return (
    (before < 0 ? "" : letters(before)) +
    String.fromCodePoint(65 + (place % 26))
  );
}

/**
 * `moment` as the days since 30 December 1899 that its clock and calendar
 * show here, as a spreadsheet counts a date.
 */
function serial(moment: Date): number {
  const here = moment.getTime() - moment.getTimezoneOffset() * 60_000;
  return here / 86_400_000 + 25_569;
}

/** `values` as an element of XML has them, each by its name. */
function attributes(values: Readonly<Record<string, number>>): string {
  return Object.entries(values)
    .map(([name, value]) => ` ${name}="${String(value)}"`)
    .join("");
}

/** The row `number` of `values`, whose texts have the style `style`. */
function written(
  number: number,
  values: readonly CellValue[],
  style: number,
): string {
  const cells = values.map((value, place) => {
    const at = `r="${letters(place)}${String(number)}"`;
    if (value === undefined || value === "") {
      return "";
    }
    if (typeof value === "number") {
      return `<c ${at}><v>${String(value)}</v></c>`;
    }
    return typeof value === "string"
      ? `<c ${at} t="inlineStr" s="${String(style)}"><is><t xml:space="preserve">${escaped(value)}</t></is></c>`
      : `<c ${at} s="${String(STYLE.moment)}"><v>${String(serial(value))}</v></c>`;
  });
  return `<row r="${String(number)}">${cells.join("")}</row>`;
}

/** The text of a sheet of `rows` under `headings`, in pieces. */
function* sheet(
  headings: readonly string[],
  rows: readonly (readonly CellValue[])[],
  areNumbers: readonly boolean[],
): Generator<string> {
  // What is typed below the last row stays the text it is typed as in a
  // column of texts, and the first row stays in sight.
  const columns = headings.map(
    (_, place) =>
      `<col${attributes({ min: place + 1, max: place + 1, width: 24, customWidth: 1, style: areNumbers[place] === true ? STYLE.usual : STYLE.text })}/>`,
  );
  yield `${DECLARATION}<worksheet xmlns="${MAIN}"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols>${columns.join("")}</cols><sheetData>`;
  yield written(1, headings, STYLE.heading);
  for (let from = 0; from < rows.length; from += ROWS_AT_ONCE) {
    yield rows
      .slice(from, from + ROWS_AT_ONCE)
      .map((row, place) => written(from + place + 2, row, STYLE.text))
      .join("");
  }
  yield "</sheetData></worksheet>";
}

/**
 * The workbook of `rows` under `headings`, whose columns hold text but where
 * `areNumbers` says otherwise.
 */
export function writeWorkbook(
  headings: readonly string[],
  rows: readonly (readonly CellValue[])[],
  areNumbers: readonly boolean[] = [],
): Promise<Blob> {
  return writeArchive(
    [
      ...Object.entries(FRAME).map(([path, text]) => ({
        path,
        text: [DECLARATION + text],
      })),
      {
        path: "xl/worksheets/sheet1.xml",
        text: sheet(headings, rows, areNumbers),
      },
    ],
    WORKBOOK_TYPE,
  );
}

/** A workbook that cannot be read. */
class WorkbookError extends Error {}

/** The document of `text`, an XML file of a workbook. */
function parsed(text: string | undefined): Document {
  // No workbook declares a document type, whose entities could grow.
  if (text === undefined || text.includes("<!DOCTYPE")) {
    throw new WorkbookError(
      "a file of the workbook is missing or no part of one",
    );
  }
  const document = new DOMParser().parseFromString(text, "application/xml");
  if (document.querySelector("parsererror") !== null) {
    throw new WorkbookError("a file of the workbook is no XML");
  }
  return document;
}

/** The text of `holder`, a shared or an inline string, without its readings. */
function textOf(holder: Element): string {
  return [...holder.getElementsByTagNameNS("*", "t")]
    .filter((run) => run.parentElement?.localName !== "rPh")
    .map((run) => run.textContent)
    .join("");
}

/** The place of the column that `reference`, such as `AB12`, names, from 0. */
function columnOf(reference: string): number {
  let place = 0;
  for (const letter of reference.replace(/\d+$/, "")) {
    place = place * 26 + (letter.codePointAt(0) ?? 0) - 64;
  }
  return place - 1;
}

/**
 * The least digits that each style of `styles`, by its place, shows of a whole
 * number: more than one where its format is made of zeros alone, by which a
 * number keeps those it begins with.
 */
function digitsOf(styles: string | undefined): readonly number[] {
  if (styles === undefined) {
    return [];
  }
  const document = parsed(styles);
  const within = (name: string) => [
    ...(document.getElementsByTagNameNS("*", name)[0]?.children ?? []),
  ];
  const codes = new Map(
    within("numFmts").map((format) => [
      format.getAttribute("numFmtId"),
      format.getAttribute("formatCode") ?? "",
    ]),
  );
  return within("cellXfs").map((style) => {
    const code = codes.get(style.getAttribute("numFmtId")) ?? "";
    return /^0+$/.test(code) ? code.length : 1;
  });
}

/**
 * What the workbook `file` holds, each cell as it was typed: a number as its
 * shortest digits, whatever its format, but for the zeros that this shows
 * before it.
 *
 * @throws when `file` is no workbook, or inflates to more than one may.
 */
export async function readWorkbook(file: Blob): Promise<Workbook> {
  const archive = await openArchive(file, MAX_INFLATED_BYTES);
  /** The elements `name` of the file at `path`. */
  const elements = async (path: string, name: string) => [
    ...parsed(await archive.text(path)).getElementsByTagNameNS("*", name),
  ];
  const sheets = await elements("xl/workbook.xml", "sheet");
  const files = new Map(
    (await elements("xl/_rels/workbook.xml.rels", "Relationship")).map(
      (relationship) => [
        relationship.getAttribute("Id"),
        relationship.getAttribute("Target") ?? "",
      ],
    ),
  );
  const [first, ...others] = sheets
    .filter((sheet) => (sheet.getAttribute("state") ?? "visible") === "visible")
    .map((sheet) => {
      const file = files.get(sheet.getAttributeNS(RELATIONSHIPS, "id")) ?? "";
      return {
        name: sheet.getAttribute("name") ?? "",
        path: new URL(file, "file:///xl/").pathname.slice(1),
      };
    });
  if (first === undefined) {
    throw new WorkbookError("the workbook has no sheet");
  }
  const strings = await archive.text("xl/sharedStrings.xml");
  const shared =
    strings === undefined
      ? []
      : [...parsed(strings).getElementsByTagNameNS("*", "si")].map(textOf);
  const digits = digitsOf(await archive.text("xl/styles.xml"));
  const rows: SheetRow[] = [];
  let number = 0;
  for (const row of await elements(first.path, "row")) {
    number = Number(row.getAttribute("r") ?? number + 1);
    const cells: string[] = [];
    let place = -1;
    for (const cell of row.children) {
      const reference = cell.getAttribute("r");
      place = reference === null ? place + 1 : columnOf(reference);
      const value = cell.getElementsByTagNameNS("*", "v")[0]?.textContent ?? "";
      const type = cell.getAttribute("t") ?? "n";
      const least = digits[Number(cell.getAttribute("s"))] ?? 1;
      cells[place] =
        type === "s"
          ? (shared[Number(value)] ?? "")
          : type === "inlineStr"
            ? textOf(cell)
            : type === "n" && value !== ""
              ? String(Number(value)).replace(/^\d+$/, (whole) =>
                  whole.padStart(least, "0"),
                )
              : value;
    }
    if (cells.some((cell) => cell !== "")) {
      // A cell that is left out holds nothing.
      rows.push({
        number,
        cells: Array.from(cells, (cell: string | undefined) => cell ?? ""),
      });
    }
  }
  const otherSheets: string[] = [];
  for (const { name, path } of others) {
    // A value, or a text that no other cell shares.
    if (/<(?:\w+:)?(?:v|is)>/.test((await archive.text(path)) ?? "")) {
      otherSheets.push(name);
    }
  }
  return { rows, otherSheets };
}
