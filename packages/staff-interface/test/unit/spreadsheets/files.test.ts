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
import { MAIN, savedWorkbook } from "./saved.ts";

/** The number and the cells of each of `rows`. */
function shown(rows: readonly SheetRow[]) {
  return rows.map(({ number, cells }) => [number, ...cells]);
}

/** The same of each row that is read of `workbook`. */
async function readBack(workbook: Blob) {
  return shown((await readWorkbook(workbook)).rows);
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

  test("is read by what stands between its values, whatever its title and its names hold", () => {
    const text = "Kelas X-1, 2027\nNomor;Nama\nP001;Santoso, Budi\n";
    expect(shown(readSeparatedValues(text))).toEqual([
      [1, "Kelas X-1, 2027"],
      [2, "Nomor", "Nama"],
      [3, "P001", "Santoso, Budi"],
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
    expect(await readBack(workbook)).toEqual([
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
    expect(await readBack(workbook)).toEqual([
      [1, "Mulai"],
      [2, "46398.25"],
    ]);
  });

  test("is read as Excel saves it: texts shared, runs of them, and no cell where nothing stands", async () => {
    const workbook = await savedWorkbook(
      '<row r="1"><c r="A1" t="s"><v>0</v></c><c r="AB1" t="s"><v>1</v></c></row><row r="7"><c r="B7"><v>377.10000000000002</v></c><c r="C7" t="str"><f>A1</f><v>a&amp;b</v></c></row>',
      {
        "xl/sharedStrings.xml": `<sst ${MAIN}><si><t>Nomor</t></si><si><r><t>Bu</t></r><r><t xml:space="preserve">di </t></r><rPh sb="0" eb="1"><t>x</t></rPh></si></sst>`,
      },
    );
    expect(await readBack(workbook)).toEqual([
      [1, "Nomor", ...Array<string>(26).fill(""), "Budi "],
      [7, "", "377.1", "a&b"],
    ]);
  });

  /** platform/staff-interface/actions#National number whose zeros Excel shows */
  test("gives a number the zeros that its format shows before it, and none that another format hides or rounds", async () => {
    const workbook = await savedWorkbook(
      '<row r="1"><c r="A1" s="1"><v>51234567</v></c><c r="B1" s="2"><v>87.25</v></c><c r="C1" s="1"><v>0.5</v></c><c r="D1"><v>42</v></c></row>',
      {
        "xl/styles.xml": `<styleSheet ${MAIN}><numFmts count="2"><numFmt numFmtId="164" formatCode="0000000000"/><numFmt numFmtId="165" formatCode="000.0"/></numFmts><cellStyleXfs count="1"><xf numFmtId="164"/></cellStyleXfs><cellXfs count="3"><xf numFmtId="0"/><xf numFmtId="164" applyNumberFormat="1"/><xf numFmtId="165" applyNumberFormat="1"/></cellXfs><dxfs count="1"><dxf><numFmt numFmtId="164" formatCode="0.00"/></dxf></dxfs></styleSheet>`,
      },
    );
    expect(await readBack(workbook)).toEqual([
      [1, "0051234567", "87.25", "0.5", "42"],
    ]);
  });

  test("names the sheets beside the first that is shown, where they hold anything", async () => {
    const { otherSheets } = await readWorkbook(await savedWorkbook("", {}));
    expect(otherSheets).toEqual(["X-2"]);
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
