/** The workbook of an examination's results, made of what is exported. */
import { expect, test } from "vitest";

import { INDONESIAN as WORDS } from "../../../../../src/locales/examinations/indonesian.ts";
import { INDONESIAN as LIST } from "../../../../../src/locales/list-entry/indonesian.ts";
import { resultsWorkbook } from "../../../../../src/screens/examinations/results/workbook.ts";
import { readWorkbook } from "../../../../../src/spreadsheets/workbook.ts";
import { timeZoneName } from "../../../../../src/time/time-zone.ts";

/** The rows of the workbook of `exported`, as a spreadsheet's text. */
async function rowsOf(...exported: readonly string[]) {
  const workbook = await resultsWorkbook(
    new Blob([exported.join("\r\n")]),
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
      "Dokumen",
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
      "att_01",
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
      "att_02",
      "Masih mengerjakan",
      counted("2027-01-11T08:03:00Z"),
      "",
      "",
      "Tidak",
      "Ya",
    ],
  ]);
});
