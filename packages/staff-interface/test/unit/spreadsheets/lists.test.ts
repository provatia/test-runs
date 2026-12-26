/** Lists that a person filled in: their columns, their rows, and their faults. */
import { describe, expect, test } from "vitest";

import {
  type ListColumn,
  type ListWords,
  readList,
} from "../../../src/spreadsheets/lists.ts";
import { writeWorkbook } from "../../../src/spreadsheets/workbook.ts";

const COLUMNS: readonly ListColumn[] = [
  {
    id: "reference",
    headings: ["Number", "Nomor"],
    rule: "a number",
    isAccepted: (content) => content !== "",
    isRequired: true,
  },
  { id: "score", headings: ["Nilai SKD"], rule: "0 to 550" },
  { id: "groups", headings: ["Groups", "Grup"], rule: "names" },
];

const WORDS: ListWords = {
  oneOf: (headings) => headings.join(" or "),
  missing: "needed",
  alsoAt: (row) => `also in ${String(row)}`,
  quote: "quoted",
};

/** What a file of `content` is read as. */
function read(content: BlobPart) {
  return readList(new Blob([content]), COLUMNS, "reference", WORDS);
}

/** platform/staff-interface/actions#List saved by a spreadsheet in Indonesian */
test("a column is found by its heading in any language, or by the API's name of it, whatever its case, its spaces, and its place", async () => {
  // As Excel saves text in UTF-8, with a byte order mark first.
  expect(
    await read(
      "\u{FEFF}nilai  skd ;REFERENCE;Grup;\n398; P001;Kelas 12;\n;P002;;\n",
    ),
  ).toEqual({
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

test.each(["\r\n", "\n", "\r"])(
  "the rows of a list end as the system it was saved on ends a line: %j",
  async (end) => {
    const { rows } = await read(["Nomor;Grup", "P001;", "P002;"].join(end));
    expect(rows.map(({ number, cells }) => [number, cells])).toEqual([
      [2, { reference: "P001", groups: "" }],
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

describe("a list is refused, by its place, what stands there, and what may, for", () => {
  test.each([
    [
      "a heading of no column, one that stands twice, and text under none",
      "Nomor,Nilai,nomor,\nP001,1,P001,x\n",
      [
        [1, "Nilai", "Nilai", "Number or Nilai SKD or Groups"],
        [1, "nomor", "nomor", "Number or Nilai SKD or Groups"],
        [1, "", "", "Number or Nilai SKD or Groups"],
      ],
    ],
    ["a column it lacks", "Nilai SKD\n398\n", [[1, "Number", "", "needed"]]],
    ["an empty file", "", [[1, "Number", "", "needed"]]],
    [
      "a number that stands twice, and one that is missing",
      "Nomor,Grup\nP001,\n,Kelas 12\nP001,\n",
      [
        [3, "Number", "", "a number"],
        [4, "Number", "P001", "also in 2"],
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

test.each([
  ["no archive", "PK, but no archive"],
  ["text in another encoding", Uint8Array.of(0x41, 0xe9, 0x0a)],
])("a file that is %s is none", async (_, content) => {
  await expect(read(content)).rejects.toThrow();
});
