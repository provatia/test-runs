/** The files of spreadsheets: read as they save them, and written. */
import { describe, expect, test } from "vitest";

import {
  readSeparatedValues,
  RowError,
} from "../../../src/spreadsheets/separated-values.ts";
import {
  readWorkbook,
  type SheetRow,
  writeWorkbook,
} from "../../../src/spreadsheets/workbook.ts";
import { writeArchive } from "../../../src/spreadsheets/zip.ts";

/** The number and the cells of each of `rows`. */
function shown(rows: readonly SheetRow[]) {
  return rows.map(({ number, cells }) => [number, ...cells]);
}

describe("a list of separated values", () => {
  test.each([
    ["commas", 'Nomor,Nama\r\nP001,"Santoso, Budi"\r\n'],
    [
      "semicolons, as Excel does in Indonesia",
      "Nomor;Nama\r\nP001;Santoso, Budi\r\n",
    ],
    ["tabs", "Nomor\tNama\nP001\tSantoso, Budi"],
  ])("is read with %s", (_, text) => {
    expect(shown(readSeparatedValues(text))).toEqual([
      [1, "Nomor", "Nama"],
      [2, "P001", "Santoso, Budi"],
    ]);
  });

  test("keeps what stands in quotes, and the numbers a spreadsheet gives its rows", () => {
    const text = 'Nomor;"Grup; kelas"\n\n;\n"P 1";"Dewi\r\n""Citra"";"\nP2;';
    expect(shown(readSeparatedValues(text))).toEqual([
      [1, "Nomor", "Grup; kelas"],
      [4, "P 1", 'Dewi\r\n"Citra";'],
      [5, "P2", ""],
    ]);
  });

  test.each(['a,b\n1,"Budi\n2,Ani\n', 'a,b\n1,"Budi"x\n', 'a,b\n1,5" disk\n'])(
    "is refused at the row whose double quote is out of place: %j",
    (text) => {
      expect(() => readSeparatedValues(text)).toThrow(
        expect.toSatisfy(
          (error) => error instanceof RowError && error.row === 2,
        ) as Error,
      );
    },
  );
});

describe("a workbook", () => {
  test("is read as it was written, its numbers of candidates with their zeros", async () => {
    const workbook = await writeWorkbook(
      ["Nomor", "Nilai SKD", "Catatan"],
      [
        ["0042", 398, "=1+1"],
        ["P & <Q>", undefined, "satu\ndua"],
        ["", undefined, ""],
        ["P003", 87.5, ""],
      ],
    );
    expect(shown(await readWorkbook(workbook))).toEqual([
      [1, "Nomor", "Nilai SKD", "Catatan"],
      [2, "0042", "398", "=1+1"],
      [3, "P & <Q>", "", "satu\ndua"],
      [5, "P003", "87.5"],
    ]);
  });

  test("holds a moment as the date and the time a clock shows here", async () => {
    const moment = new Date(2027, 0, 11, 6, 0);
    const workbook = await writeWorkbook(["Mulai"], [[moment]]);
    // 44,197 is 1 January 2021 (ECMA-376-1, 18.17.4.1), 2,201 days before.
    expect(shown(await readWorkbook(workbook))).toEqual([
      [1, "Mulai"],
      [2, "46398.25"],
    ]);
  });

  test("is read as Excel saves it: texts shared, runs of them, and no cell where nothing stands", async () => {
    const main =
      'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"';
    const relationships =
      "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const files = {
      "xl/workbook.xml": `<workbook ${main} xmlns:r="${relationships}"><sheets><sheet name="Peserta" sheetId="7" r:id="rId3"/><sheet name="Lain" sheetId="1" r:id="rId1"/></sheets></workbook>`,
      "xl/_rels/workbook.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId3" Target="/xl/worksheets/sheet9.xml"/></Relationships>`,
      "xl/sharedStrings.xml": `<sst ${main}><si><t>Nomor</t></si><si><r><t>Bu</t></r><r><t xml:space="preserve">di </t></r><rPh sb="0" eb="1"><t>x</t></rPh></si></sst>`,
      "xl/worksheets/sheet9.xml": `<worksheet ${main}><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="AB1" t="s"><v>1</v></c></row><row r="7"><c r="B7"><v>377.10000000000002</v></c><c r="C7" t="str"><f>A1</f><v>a&amp;b</v></c></row></sheetData></worksheet>`,
    };
    const workbook = await writeArchive(
      Object.entries(files).map(([path, text]) => ({ path, text: [text] })),
      "",
    );
    expect(shown(await readWorkbook(workbook))).toEqual([
      [1, "Nomor", ...Array<string>(26).fill(""), "Budi "],
      [7, "", "377.1", "a&b"],
    ]);
  });

  test("is given up once it inflates to more than one may hold", async () => {
    const archive = await writeArchive(
      [
        {
          path: "xl/workbook.xml",
          text: Array<string>(65).fill(" ".repeat(1024 * 1024)),
        },
      ],
      "",
    );
    expect(archive.size).toBeLessThan(1024 * 1024);
    await expect(readWorkbook(archive)).rejects.toThrow("more than it may");
  });
});
