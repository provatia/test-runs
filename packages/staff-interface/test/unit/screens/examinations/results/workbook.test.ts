/** The workbook of an examination's results, made of what is exported. */
import { expect, test } from "vitest";

import { INDONESIAN as WORDS } from "../../../../../src/locales/examinations/indonesian.ts";
import { INDONESIAN as LIST } from "../../../../../src/locales/list-entry/indonesian.ts";
import { resultsWorkbook } from "../../../../../src/screens/examinations/results/workbook.ts";
import { readWorkbook } from "../../../../../src/spreadsheets/workbook.ts";
import { openArchive } from "../../../../../src/spreadsheets/zip.ts";
import { timeZoneName } from "@provatia/player-components/time-zone";

/** The counts of an examination without a key to check. */
const COUNTS = { keys_to_check: [], keys_counted: true };

/** The rows of the workbook of `exported`, as a spreadsheet's text. */
async function rowsOf(...exported: readonly string[]) {
  const workbook = await resultsWorkbook(
    new Blob([exported.join("\r\n")]),
    new Blob(),
    COUNTS,
    WORDS.results,
    LIST,
    "id",
  );
  return (await readWorkbook(workbook)).rows.map(({ cells }) => cells);
}

/** `moment` as a spreadsheet counts a date by the clock here. */
function counted(moment: string) {
  const date = new Date(moment);
  const here = date.getTime() - date.getTimezoneOffset() * 60_000;
  return String(here / 86_400_000 + 25_569);
}

// platform/staff-interface/results#Results opened in a spreadsheet
test("names the columns and the states for people, and keeps a number with its zeros", async () => {
  expect(
    await rowsOf(
      "reference,name,room,groups,attempt,attempt_id,status,started_at,completed_at,released_at,withdrawn,terminated,rank,Nilai akhir,Lulus,rank",
      '0042,"Santoso, Budi",Lab 1,Resit;Year 12,1,att_01,final,2027-01-11T08:03:00Z,2027-01-11T09:41:00Z,,false,false,1,32.0909,true,B2',
      "0043,Citra,,,1,att_02,in_progress,2027-01-11T08:03:00Z,,,false,true,,,,",
    ),
  ).toEqual([
    [
      "Nomor",
      "Nama",
      "Ruang",
      "Grup",
      "Percobaan",
      "Status",
      `Mulai (${timeZoneName("id")})`,
      `Selesai (${timeZoneName("id")})`,
      `Dirilis (${timeZoneName("id")})`,
      "Dikeluarkan",
      "Dihentikan karena pelanggaran",
      "Peringkat",
      "Nilai akhir",
      "Lulus",
      // An outcome that the test names as the platform names a column.
      "rank",
    ],
    [
      "0042",
      "Santoso, Budi",
      "Lab 1",
      "Resit;Year 12",
      "1",
      "Final",
      counted("2027-01-11T08:03:00Z"),
      counted("2027-01-11T09:41:00Z"),
      "",
      "Tidak",
      "Tidak",
      "1",
      "32.0909",
      "Ya",
      "B2",
    ],
    [
      "0043",
      "Citra",
      "",
      "",
      "1",
      "Masih mengerjakan",
      counted("2027-01-11T08:03:00Z"),
      "",
      "",
      "Tidak",
      "Ya",
    ],
  ]);
});

// platform/staff-interface/results#Grade with a sign
test("shows an outcome that the platform writes in the binding of QTI as a person reads it", async () => {
  const [, row] = await rowsOf(
    "reference,Predikat,Sikap,Bidang",
    '0042,"{""base"":{""string"":""-""}}","{""base"":{""string"":""+1""}}","{""list"":{""string"":[""A"",""B""]}}"',
  );
  expect(row).toEqual(["0042", "-", "+1", "A, B"]);
});

const ANSWERS = [
  "reference,name,attempt,attempt_id,question,last_question,title,item,version,opened,annulled,answer,right_answer,correct,score,maximum",
  "0042,Budi,1,att_01,1,,Planet merah,itm_1,1,true,false,B,C,false,0,1",
  "0042,Budi,1,att_01,2,4,Bacaan,itm_2,1,true,false,is; were,is; were,true,3,3",
  "0043,Citra,1,att_02,1,,Planet merah,itm_1,1,true,false,C,C,true,1,1",
  "0043,Citra,1,att_02,2,4,Bacaan,itm_2,1,false,false,,,false,0,3",
];

/** The texts and the numbers of each row of the sheets of `workbook`. */
async function sheetsOf(answers: readonly string[], counts = COUNTS) {
  const workbook = await resultsWorkbook(
    new Blob(["reference,name\r\n0042,Budi"]),
    new Blob([answers.join("\r\n")]),
    counts,
    WORDS.results,
    LIST,
    "id",
  );
  const archive = await openArchive(workbook, 1_000_000);
  const parsed = async (path: string) =>
    new DOMParser().parseFromString(
      (await archive.text(path)) ?? "",
      "application/xml",
    );
  const names = [
    ...(await parsed("xl/workbook.xml")).getElementsByTagName("sheet"),
  ].map((sheet) => sheet.getAttribute("name"));
  const rows = names.map(async (_, place) => {
    const sheet = await parsed(`xl/worksheets/sheet${String(place + 1)}.xml`);
    return [...sheet.getElementsByTagName("row")].map((row) =>
      [...row.children].map((cell) => cell.textContent),
    );
  });
  return { names, rows: await Promise.all(rows) };
}

// platform/staff-interface/results#Questions and answers in a spreadsheet
test("holds what the answers say of each question, and every answer, in sheets of their own", async () => {
  const { names, rows } = await sheetsOf(ANSWERS);
  const { headings } = WORDS.results.questions;
  expect(names).toEqual(["Hasil", "Soal", "Jawaban"]);
  expect(rows[1]).toEqual([
    [
      headings.question,
      headings.title,
      headings.doubt,
      headings.opened,
      headings.right,
      headings.shareRight,
      headings.restOfRight,
      headings.restOfOthers,
      headings.rightAnswer,
      headings.answers,
      headings.averageScore,
      headings.maximum,
    ],
    [
      ...["1", "Planet merah", "2", "1", "50", "0", "100"],
      ...["C", "B: 1; C: 1", "0.5", "1"],
    ],
    [
      ...["2–4", "Bacaan", "1", "1", "100", "0", "is; were"],
      ...["is; were: 1", "3", "3"],
    ],
  ]);
  expect(rows[2]?.slice(1)).toEqual([
    ["0042", "Budi", "1", "1", "Planet merah", "B", "C", "Tidak", "0", "1"],
    [
      ...["0042", "Budi", "1", "2–4", "Bacaan", "is; were", "is; were"],
      ...["Ya", "3", "3"],
    ],
    ["0043", "Citra", "1", "1", "Planet merah", "C", "C", "Ya", "1", "1"],
    ["0043", "Citra", "1", "2–4", "Bacaan", "Tidak dibuka", "0", "3"],
  ]);
});

// platform/staff-interface/results#Workbook before the answers are counted
test("says over what to look at that the keys are not checked until the answers are counted", async () => {
  const { rows } = await sheetsOf(ANSWERS, { ...COUNTS, keys_counted: false });
  expect(rows[1]?.[0]?.[2]).toBe("Perlu dilihat (kunci belum diperiksa)");
});

// platform/staff-interface/results#Question of which some await a mark
test("holds the share of right answers of those that are marked", async () => {
  const marked = (who: string, end: string) =>
    `${who},Budi,1,att_${who},1,,Mars,itm_1,1,true,false,B,B,${end}`;
  const { rows } = await sheetsOf([
    ...ANSWERS.slice(0, 1),
    marked("1", "true,2,2"),
    marked("2", "false,1,2"),
    marked("3", ",,2"),
    marked("4", ",,2"),
  ]);
  expect(rows[1]?.[1]?.slice(2, 5)).toEqual(["4", "1", "50"]);
});

// platform/staff-interface/results#Typed answer that reads as something else
test("holds each typed answer as it was typed, and names a long one by how it begins", async () => {
  const written = ['{"base":{"string":', "=1+1"].map((base) => ({
    typed: base,
    cell: JSON.stringify({ base: { string: base } }),
  }));
  const long = "Mars ".repeat(2_000).trim();
  const beyond = "x".repeat(40_000);
  const typed = [
    ...written,
    { typed: long, cell: long },
    { typed: beyond, cell: beyond },
  ];
  const { rows } = await sheetsOf([
    ...ANSWERS.slice(0, 1),
    ...typed.map(
      ({ cell }, place) =>
        `${String(place)},Budi,1,att_${String(place)},1,,Planet,itm_1,1,true,false,"${cell.replaceAll('"', '""')}",Mars,false,0,1`,
    ),
  ]);
  expect(rows[2]?.slice(1).map((row) => row[5])).toEqual([
    '{"base":{"string":',
    "=1+1",
    long,
    `${beyond.slice(0, 32_766)}…`,
  ]);
  expect(rows[1]?.[1]).toContain(
    `=1+1: 1; ${long.slice(0, 99)}…: 1; ${beyond.slice(0, 99)}…: 1; {"base":{"string":: 1`,
  );
});

test("leaves out what was asked and answered for whoever may not read it", async () => {
  const untold = ANSWERS.map((row, place) =>
    place === 0
      ? row
      : row
          .replace(/,(Planet merah|Bacaan),/, ",,")
          .replace(/(true|false),false,[^,]*,[^,]*,/, "$1,false,,,"),
  );
  const { rows } = await sheetsOf(untold);
  expect(rows[1]?.[0]).toHaveLength(9);
  expect(rows[2]?.[1]).toEqual(["0042", "Budi", "1", "1", "Tidak", "0", "1"]);
});
