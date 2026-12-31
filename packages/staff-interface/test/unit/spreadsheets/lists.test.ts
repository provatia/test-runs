/** Lists that a person filled in: their columns, their rows, and their faults. */
import { describe, expect, test } from "vitest";

import {
  type ListColumn,
  type ListWords,
  readList,
} from "../../../src/spreadsheets/lists.ts";
import { writeWorkbook } from "../../../src/spreadsheets/workbook.ts";
import { MAIN, savedWorkbook } from "./saved.ts";

const COLUMNS: readonly ListColumn[] = [
  {
    id: "reference",
    headings: ["Number", "Nomor"],
    otherHeadings: ["Nomor Induk", "NISN", "Nomor Peserta", "No"],
    rule: "a number",
    isAccepted: (content) => content !== "",
    isRequired: true,
  },
  { id: "name", headings: ["Nama"], rule: "a name" },
  { id: "score", headings: ["Nilai SKD"], rule: "0 to 550" },
  {
    id: "groups",
    headings: ["Groups", "Grup"],
    otherHeadings: ["Kelas"],
    rule: "names",
    isOfSeveral: true,
  },
];

const WORDS: ListWords = {
  missing: "needed",
  once: "once",
  alsoAt: (row) => `also in ${String(row)}`,
  shortened: "shortened",
  formulaError: "no error",
  date: "no date",
  broken: "broken",
  quote: "quoted",
};

/** What a file of `content` is read as. */
function read(content: BlobPart) {
  return readList(new Blob([content]), COLUMNS, "reference", WORDS);
}

/**
 * What the columns of a file of `lines` are read as, those that are not read,
 * and what stands in its first row.
 */
async function columnsOf(...lines: readonly string[]) {
  const { columns, unread, rows } = await read(lines.join("\n"));
  return {
    columns: columns.map(({ id, heading }) => [id, heading]),
    unread,
    first: rows[0]?.cells,
  };
}

/** platform/staff-interface/actions#List saved by a spreadsheet in Indonesian */
test("a column is found by its heading in any language, or by the API's name of it, whatever its case, its spaces, and its place", async () => {
  // As Excel saves text in UTF-8, with a byte order mark first.
  const { columns, ...list } = await read(
    "\u{FEFF}nilai  skd ;REFERENCE;Grup;\n398; P001;Kelas 12;\n;P002;;\n",
  );
  expect(columns.map(({ id }) => id)).toEqual(["reference", "score", "groups"]);
  expect(list).toEqual({
    unread: [],
    rows: [
      {
        number: 2,
        cells: { score: "398", reference: "P001", groups: "Kelas 12" },
      },
      { number: 3, cells: { score: "", reference: "P002", groups: "" } },
    ],
    faults: [],
  });
});

/** platform/staff-interface/actions#List as a school has it */
test("a list as a school has it is read below its title, and says which columns are not read", async () => {
  expect(
    await columnsOf(
      "DAFTAR SISWA KELAS X-1;;;;;",
      "Kelas;X-1;;;;",
      "No;NISN;Nilai SKD;Kelas;L/P;;Keterangan",
      "1;0051234567;398;X-1;P;x;",
      ";;;;;Wali Kelas;",
    ),
  ).toEqual({
    columns: [
      ["reference", "NISN"],
      ["score", "Nilai SKD"],
      ["groups", "Kelas"],
    ],
    unread: [
      { kind: "heading", name: "No" },
      { kind: "heading", name: "L/P" },
      { kind: "column", name: "F" },
    ],
    first: { reference: "0051234567", score: "398", groups: "X-1" },
  });
  const { rows } = await read("NISN;Paraf\nP001;\n;Wali Kelas\nP002;\n");
  expect(rows.map(({ number }) => number)).toEqual([2, 4]);
});

/** platform/staff-interface/actions#Numbers of the school and of the nation */
test.each([
  ["a school's own before the national one", "NISN;NO.INDUK", "7;101", "101"],
  [
    "one that counts the lines last",
    "Nomor;NISN",
    "1;0051234567",
    "0051234567",
  ],
  ["one that is filled before an empty one", "No. Induk;NISN", ";7", "7"],
  [
    "the interface's own heading first",
    "NISN;Nomor",
    "7;2027-0041",
    "2027-0041",
  ],
])("of several numbers, %s is read", async (_, heading, line, number) => {
  const { first } = await columnsOf(heading, line);
  expect(first).toEqual({ reference: number });
});

/** platform/staff-interface/actions#List that some have left */
test.each([
  ["with a gap", [1, 2, 4, 7]],
  ["from 1 for each class", [1, 2, 9, 1, 3]],
])("lines counted %s give way to the national numbers", async (_, counted) => {
  const { first } = await columnsOf(
    "Nomor;NISN",
    ...counted.map((number, place) => `${String(number)};005123456${place}`),
  );
  expect(first).toEqual({ reference: "0051234560" });
});

/** platform/staff-interface/actions#Room of candidates numbered from 1 */
test("lines counted give way to numbers from 1 that go further", async () => {
  const { rows } = await read("Nomor;No. Peserta\n1;1\n2;7\n3;12\n");
  expect(rows.map(({ cells }) => cells["reference"])).toEqual(["1", "7", "12"]);
});

/** platform/staff-interface/actions#Numbers that count */
test("a column that counts the lines names the candidates where no other does", async () => {
  const { rows } = await read("No;Kelas\n1;X-1\n2;X-1\n3;X-2\n");
  expect(rows.map(({ cells }) => cells["reference"])).toEqual(["1", "2", "3"]);
});

/** platform/staff-interface/actions#Groups left empty */
test("a column that a list may do without and that holds nothing is as one it lacks", async () => {
  expect(await columnsOf("Nomor;Grup", "P001;", "P002; ")).toEqual({
    columns: [["reference", "Nomor"]],
    unread: [],
    first: { reference: "P001" },
  });
});

test.each(["\r\n", "\n", "\r"])(
  "the rows of a list end as the system it was saved on ends a line: %j",
  async (end) => {
    const { rows } = await read(["Nomor;Grup", "P001;X", "P002;"].join(end));
    expect(rows.map(({ number, cells }) => [number, cells])).toEqual([
      [2, { reference: "P001", groups: "X" }],
      [3, { reference: "P002", groups: "" }],
    ]);
  },
);

test("a list of 200,000 rows is read", async () => {
  const numbers = Array.from({ length: 200_000 }, (_, at) => String(at));
  const { rows, faults } = await read(["Nomor", ...numbers].join("\n"));
  expect([rows.length, faults]).toEqual([200_000, []]);
});

test("a workbook is known by what it holds, whatever its name, and lacks what no column names", async () => {
  const workbook = await writeWorkbook(["Nomor"], [["0042"]]);
  expect((await read(workbook)).rows).toEqual([
    { number: 2, cells: { reference: "0042" } },
  ]);
});

/** platform/staff-interface/actions#Sheet for each class */
test("the sheets beside the first are not read either", async () => {
  const { unread } = await read(await savedWorkbook("", {}));
  expect(unread).toEqual([{ kind: "sheet", name: "X-2" }]);
});

/**
 * platform/staff-interface/actions#One heading twice
 * platform/staff-interface/actions#Long number in separated values
 */
describe("a list is refused, by its place, what stands there, and what may, for", () => {
  test.each([
    [
      "a heading that stands twice, with something under both",
      "Nomor,Nilai SKD,nilai skd,Nomor\nP001,1,2,\n",
      [[1, "Nilai SKD", "Nilai SKD", "once"]],
    ],
    ["a column it lacks", "Nilai SKD\n398\n", [[1, "Number", "", "needed"]]],
    ["an empty file", "", [[1, "Number", "", "needed"]]],
    [
      "a number that stands twice, and one that is missing",
      "Nomor,Grup\nP001,\n,Kelas 12\nP001,\n",
      [
        [3, "Nomor", "", "a number"],
        [4, "Nomor", "P001", "also in 2"],
      ],
    ],
    [
      "a number that a spreadsheet shortened, in English or Indonesian",
      'Nomor\n3.27301E+15\n"3,27301E+15"\n3273010101010001\n',
      [
        [2, "Nomor", "3.27301E+15", "shortened"],
        [3, "Nomor", "3,27301E+15", "shortened"],
      ],
    ],
    [
      "the error of a formula, and nothing else that begins as one",
      "Nomor,Grup\n#N/A,\nP001,#REF!\n#DIV/0!,\n#1,#JUARA!\nP002,Err:502\nP003,#ERROR!\nP004,#SPILL!\nP005,#GETTING_DATA\n",
      [
        [2, "Nomor", "#N/A", "no error"],
        [3, "Grup", "#REF!", "no error"],
        [4, "Nomor", "#DIV/0!", "no error"],
        [6, "Grup", "Err:502", "no error"],
        [7, "Grup", "#ERROR!", "no error"],
        [8, "Grup", "#SPILL!", "no error"],
        [9, "Grup", "#GETTING_DATA", "no error"],
      ],
    ],
    [
      "a double quote out of its place",
      'Nomor\nP001\n"P0"02\n',
      [[3, "", '"', "quoted"]],
    ],
  ])("%s", async (_, text, faults) => {
    expect(
      (await read(text)).faults.map((fault) => [
        fault.row,
        fault.column,
        fault.content,
        fault.accepted,
      ]),
    ).toEqual(faults);
  });
});

/** platform/staff-interface/actions#Long number in a workbook */
test("a number of more digits than a spreadsheet keeps is refused where it stands, and not one of as many", async () => {
  const workbook = await savedWorkbook(
    '<row r="1"><c r="A1" t="inlineStr"><is><t>Nomor</t></is></c></row><row r="2"><c r="A2"><v>327301010101000</v></c></row><row r="3"><c r="A3"><v>3273010101010000</v></c></row><row r="4"><c r="A4" t="inlineStr"><is><t>3273010101010001</t></is></c></row>',
    {},
  );
  const { rows, faults } = await readList(
    workbook,
    COLUMNS,
    "reference",
    WORDS,
  );
  expect(rows.map(({ cells }) => cells["reference"])).toEqual([
    "327301010101000",
    "3.27301E+15",
    "3273010101010001",
  ]);
  expect(faults.map(({ row, accepted }) => [row, accepted])).toEqual([
    [3, "shortened"],
  ]);
});

/** platform/staff-interface/actions#Error of a formula in a workbook */
test("the error of a formula in a workbook is refused in any column that is read", async () => {
  const text = (at: string, words: string) =>
    `<c r="${at}" t="inlineStr"><is><t>${words}</t></is></c>`;
  const error = (at: string, shown: string) =>
    `<c r="${at}" t="e"><f>A9</f><v>${shown}</v></c>`;
  const workbook = await savedWorkbook(
    `<row r="1">${text("A1", "Nomor")}${text("B1", "Grup")}${text("C1", "Paraf")}</row><row r="2">${error("A2", "#N/A")}</row><row r="3">${text("A3", "P002")}${error("B3", "#REF!")}</row><row r="4">${text("A4", "P003")}${error("C4", "#SPILL!")}</row>`,
    {},
  );
  const { faults } = await readList(workbook, COLUMNS, "reference", WORDS);
  expect(faults).toEqual([
    { row: 2, column: "Nomor", content: "#N/A", accepted: "no error" },
    { row: 3, column: "Grup", content: "#REF!", accepted: "no error" },
  ]);
});

/** platform/staff-interface/actions#Two numbers that look the same */
test("a cell is read as a reader sees it, and two numbers that look the same are one", async () => {
  const { rows, faults } = await read(
    "Nomor;Nilai\u{A0}SKD;Grup\n8002;39\u{200B}8;Kelas\u{A0}12\n80\u{200B}02;;\n80\u{200E}02;;\n",
  );
  expect(rows[0]?.cells).toEqual({
    reference: "8002",
    score: "398",
    groups: "Kelas 12",
  });
  expect(faults.map(({ row, accepted }) => [row, accepted])).toEqual([
    [3, "also in 2"],
    [4, "also in 2"],
  ]);
});

/** platform/staff-interface/actions#Lines within a cell */
test("lines within a cell are read as one, but among groups, whose bounds they leave open", async () => {
  const { rows, faults } = await read(
    'Nomor,Nama,Grup\n8002,"Siti\r\nAminah","Kelas 12;\nPagi\n"\n8003,"Dewi \tLestari\n","XII IPA 1\nPagi"\n8004,Ani,"Pagi; XII\tIPA 1"\n',
  );
  expect(rows.map(({ cells }) => [cells["name"], cells["groups"]])).toEqual([
    ["Siti Aminah", "Kelas 12; Pagi"],
    ["Dewi Lestari", "XII IPA 1 Pagi"],
    ["Ani", "Pagi; XII IPA 1"],
  ]);
  expect(faults).toEqual([
    { row: 3, column: "Grup", content: "XII IPA 1 Pagi", accepted: "broken" },
    { row: 4, column: "Grup", content: "Pagi; XII IPA 1", accepted: "broken" },
  ]);
});

/** platform/staff-interface/actions#Class that a spreadsheet took for a date */
test("a date of a workbook is refused in any column that is read, whatever program wrote it", async () => {
  const text = (at: string, words: string) =>
    `<c r="${at}" t="inlineStr" s="1"><is><t>${words}</t></is></c>`;
  // The styles by their places: a date by its number, or as other programs
  // spell it; a duration; what looks like one; and none.
  const formats = [
    [16, undefined],
    [164, "[$-421]dd\\/mm\\/yy;@"],
    [165, "[h]:mm"],
    [166, '"day "0'],
    [0, undefined],
  ] as const;
  const styles = `<styleSheet ${MAIN}><numFmts>${formats
    .map(([id, code]) =>
      code === undefined
        ? ""
        : `<numFmt numFmtId="${String(id)}" formatCode="${code.replaceAll('"', "&quot;")}"/>`,
    )
    .join(
      "",
    )}</numFmts><cellXfs>${formats.map(([id]) => `<xf numFmtId="${String(id)}"/>`).join("")}</cellXfs></styleSheet>`;
  const cells = [
    ...formats.map((_, style) => `s="${String(style)}"><v>46029</v>`),
    `t="d"><v>2026-01-07</v>`,
    `s="0">`,
  ];
  const workbook = await savedWorkbook(
    `<row r="1">${text("A1", "Nomor")}${text("B1", "Grup")}${text("C1", "Lahir")}</row>${cells
      .map((cell, place) => {
        const row = String(place + 2);
        return `<row r="${row}">${text(`A${row}`, `P${row}`)}<c r="B${row}" ${cell}</c><c r="C${row}" s="0"><v>39000</v></c></row>`;
      })
      .join("")}`,
    { "xl/styles.xml": styles },
  );
  const { faults } = await readList(workbook, COLUMNS, "reference", WORDS);
  expect(
    faults.map(({ row, column, accepted }) => [row, column, accepted]),
  ).toEqual([2, 3, 4, 7].map((row) => [row, "Grup", "no date"]));
});

test.each([
  ["no archive", "PK, but no archive"],
  ["text in another encoding", Uint8Array.of(0x41, 0xe9, 0x0a)],
])("a file that is %s is none", async (_, content) => {
  await expect(read(content)).rejects.toThrow();
});
