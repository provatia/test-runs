/** The workbook of an examination's results, made of what is exported. */
import { expect, test } from "vitest";

import type { DeclaredOutcome } from "@provatia/platform-client";

import { INDONESIAN as WORDS } from "../../../../../src/locales/examinations/indonesian.ts";
import { INDONESIAN } from "../../../../../src/locales/indonesian.ts";
import { INDONESIAN as LIST } from "../../../../../src/locales/list-entry/indonesian.ts";
import { namedOutcomes } from "../../../../../src/screens/examinations/outcomes.ts";
import {
  type OfExamination,
  resultsWorkbook,
} from "../../../../../src/screens/examinations/results/workbook.ts";
import { readWorkbook } from "../../../../../src/spreadsheets/workbook.ts";
import { openArchive } from "../../../../../src/spreadsheets/zip.ts";
import { printedMoment } from "../../../../../src/time/shown.ts";
import { timeZoneName } from "@provatia/player-components/time-zone";

/** The counts of an examination without a key to check. */
const COUNTS = { keys_to_check: [], keys_counted: true };

/** A closed examination of a test that whoever saves its results may not read. */
const CLOSED: OfExamination = {
  state: "closed",
  outcomes: [],
  counts: COUNTS,
  asked: "2027-01-11T09:41:00Z",
};

/** The words of a workbook. */
const STRINGS = { examinations: WORDS, list: LIST, scores: INDONESIAN.scores };

/**
 * The rows of the workbook of `exported`, `of` its examination, as a
 * spreadsheet's text, without the last heading, which says when they were
 * asked for.
 */
async function rowsIn(of: OfExamination, ...exported: readonly string[]) {
  const workbook = await resultsWorkbook(
    new Blob([exported.join("\r\n")]),
    new Blob(),
    of,
    STRINGS,
    "id",
  );
  const [headings = [], ...rows] = (await readWorkbook(workbook)).rows.map(
    ({ cells }) => cells,
  );
  return [headings.slice(0, -1), ...rows];
}

/** The rows of the workbook of `exported`, as a spreadsheet's text. */
function rowsOf(...exported: readonly string[]) {
  return rowsIn(CLOSED, ...exported);
}

/** `moment` as a spreadsheet counts a date by the clock here. */
function counted(moment: string) {
  const date = new Date(moment);
  const here = date.getTime() - date.getTimezoneOffset() * 60_000;
  return String(here / 86_400_000 + 25_569);
}

// platform/staff-interface/results#Results before the last mark
test("heads the ranks as those so far until they are final", async () => {
  const headingsWith = async (isFinal: string) =>
    (
      await rowsOf(
        "reference,name,rank,rank_final,within_cut",
        `0042,Budi,1,${isFinal},`,
        "0043,Citra,,,",
      )
    )[0];
  const { rank, rankSoFar, within_cut: cut } = WORDS.results.exportHeadings;
  const [reference, name] = ["Nomor", "Nama"];
  expect(await headingsWith("false")).toEqual([
    reference,
    name,
    rankSoFar,
    cut,
  ]);
  expect(await headingsWith("true")).toEqual([reference, name, rank, cut]);
});

// platform/staff-interface/results#Results opened in a spreadsheet
test("names the columns and the states for people, and keeps a number with its zeros", async () => {
  expect(
    await rowsOf(
      "reference,name,room,groups,attempt,attempt_id,status,started_at,completed_at,released_at,withdrawn,report_number,withdrawn_report_numbers,terminated,rank,Nilai akhir,Lulus,rank",
      '0042,"Santoso, Budi",Lab 1,Resit;Year 12,1,att_01,final,2027-01-11T08:03:00Z,2027-01-11T09:41:00Z,,false,7K3M9QX2T4HW8RNC,0123456789012345 7KZM9QX2T4HW8RNC,false,1,32.0909,true,B2',
      "0043,Citra,,,1,att_02,in_progress,2027-01-11T08:03:00Z,,,false,,,true,,,,",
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
      "Laporan skor",
      "Laporan skor yang ditarik",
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
      "7K3M9QX2T4HW8RNC",
      "0123456789012345 7KZM9QX2T4HW8RNC",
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
      "",
      "",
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

// platform/staff-interface/results#Class of which two did not sit
test.for([
  ["closed", "Tidak hadir"],
  ["published", "Belum datang"],
] as const)(
  "says of a candidate without an attempt in an examination that is %s that they are: %s",
  async ([state, said]) => {
    const rows = await rowsIn(
      { ...CLOSED, state },
      "reference,name,attempt,status,Total",
      "0041,Ani,1,final,80",
      "0042,Budi,,absent,",
      "0043,Citra,,refused,",
    );
    expect(rows.slice(1)).toEqual([
      ["0041", "Ani", "1", "Final", "80"],
      ["0042", "Budi", "", said],
      ["0043", "Citra", "", "Ditolak"],
    ]);
  },
);

/** An outcome that candidates do not read. */
function unread(
  identifier: string,
  type: DeclaredOutcome["base_type"] = "float",
): DeclaredOutcome {
  return { identifier, cardinality: "single", base_type: type };
}

/** The examination of a test of one part `P1`, with a section of each title of `sections`. */
function ofOnePart(...sections: readonly string[]): OfExamination {
  const held = sections.map((title, index) => ({
    identifier: `S${String(index + 1)}`,
    title,
  }));
  const outcomes = namedOutcomes(
    {
      outcomes: [
        unread("SCORE"),
        unread("PASS", "boolean"),
        unread("P1"),
        ...held.map(({ identifier }) => unread(identifier)),
      ],
      parts: [{ identifier: "P1", title: sections.join(", "), sections: held }],
    },
    INDONESIAN.scores,
  );
  return { ...CLOSED, outcomes };
}

// platform/staff-interface/results#Workbook of a test of one section that nobody named
test("holds the total of a test of one section once, and says who passed", async () => {
  const rows = await rowsIn(
    ofOnePart("Biologi"),
    "reference,SCORE,PASS,P1,S1",
    "0041,12,true,12,12",
    "0042,9,false,9,9",
  );
  expect(rows).toEqual([
    ["Nomor", "Total", "Lulus"],
    ["0041", "12", "Ya"],
    ["0042", "9", "Tidak"],
  ]);
});

// platform/staff-interface/results#Workbook with points beside a score out of 100
test("holds the points beside a total out of 100, once", async () => {
  const rows = await rowsIn(
    ofOnePart("Biologi"),
    "reference,SCORE,P1,S1",
    "0041,74.29,26,26",
    "0042,,,",
  );
  expect(rows).toEqual([
    ["Nomor", "Total", "Poin"],
    ["0041", "74.29", "26"],
    ["0042"],
  ]);
});

// platform/staff-interface/results#Workbook of a test of two sections
test("heads the score of a section by its title", async () => {
  const [headings] = await rowsIn(
    ofOnePart("Membaca", "Menulis"),
    "reference,SCORE,P1,S1,S2",
    "0041,12,12,8,4",
  );
  expect(headings).toEqual(["Nomor", "Total", "Membaca", "Menulis"]);
});

// platform/staff-interface/results#Workbook for the results role
test("heads each score it has no title for as the platform does, but the total and the pass", async () => {
  const [headings] = await rowsOf(
    "reference,SCORE,PASS,P1,S1",
    "0041,12,true,12,12",
  );
  expect(headings).toEqual(["Nomor", "Total", "Lulus", "P1", "S1"]);
});

test("is read by its commas, however many semicolons its lines hold", async () => {
  const rows = await rowsOf("reference,Kimia; praktik; ulang", "0041,1;2;3");
  expect(rows).toEqual([
    ["Nomor", "Kimia; praktik; ulang"],
    ["0041", "1;2;3"],
  ]);
});

const ANSWERS = [
  "reference,name,attempt,attempt_id,question,last_question,title,item,version,opened,annulled,answer,right_answer,correct,score,maximum",
  "0042,Budi,1,att_01,1,,Planet merah,itm_1,1,true,false,B,C,false,0,1",
  "0042,Budi,1,att_01,2,4,Bacaan,itm_2,1,true,false,is; were,is; were,true,3,3",
  "0043,Citra,1,att_02,1,,Planet merah,itm_1,1,true,false,C,C,true,1,1",
  "0043,Citra,1,att_02,2,4,Bacaan,itm_2,1,false,false,,,false,0,3",
];

/** The texts and the numbers of each row of the sheets of `workbook`. */
async function sheetsOf(
  answers: readonly string[],
  counts = COUNTS,
  asked = CLOSED.asked,
) {
  const workbook = await resultsWorkbook(
    new Blob(["reference,name\r\n0042,Budi"]),
    new Blob([answers.join("\r\n")]),
    { ...CLOSED, counts, asked },
    STRINGS,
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

// platform/staff-interface/results#Results saved twice
test("says beside the headings of its first sheet when the results were asked for", async () => {
  const headings = async (asked: string) =>
    (await sheetsOf([], COUNTS, asked)).rows[0]?.[0];
  const moment = printedMoment(CLOSED.asked, "id");
  expect(await headings(CLOSED.asked)).toEqual([
    "Nomor",
    "Nama",
    `Keadaan per ${moment}`,
  ]);
  expect(moment).toContain("2027");
  expect(moment).toContain(timeZoneName("id"));
  expect(await headings("2027-01-12T09:41:00Z")).not.toContain(
    `Keadaan per ${moment}`,
  );
});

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
