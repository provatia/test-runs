/** What is read of the rows of a spreadsheet beneath their headings. */
import { expect, test } from "vitest";
import { read } from "./told.ts";

/** Texts that ask nothing, as those of statements do. */
const TEXTS = ["Ice floats.", "Mars is hot.", "Iron rusts.", "Fish fly."];

/** A row for each of `answers`, beside `options` and before `others`. */
function rowsOf(
  options: readonly string[],
  answers: readonly string[],
  others: readonly string[] = [],
): readonly string[] {
  return answers.map((answer, index) =>
    [TEXTS[index], ...options, answer, ...others].join("\t"),
  );
}

/** platform/staff-interface/questions#Answers alike in succession */
test("rows with the same options and the same answer are each a question", () => {
  const pair = ["Benar", "Salah"];
  const answers = ["A", "A", "B", "B"];
  const asked = answers.map(
    (answer, index) => `${TEXTS[index] ?? ""} | A Benar, B Salah | ${answer}`,
  );
  const rows = rowsOf(pair, answers);
  const numbered = rows.map((row, index) => `${index + 1}\t${row}`);
  expect(read("Soal\tA\tB\tKunci", ...rows)).toEqual(asked);
  expect(read("No\tSoal\tA\tB\tKunci", ...numbered)).toEqual(asked);
  // What stands behind the answers may be alike too.
  expect(
    read("Soal\tA\tB\tKunci\tBab", ...rowsOf(pair, answers, ["Alam"])),
  ).toEqual(["unread: Bab", ...asked]);
  expect(
    read(
      "Soal\tA\tB\tKunci\tPembahasan",
      ...rowsOf(pair, answers, ["See page 3."]),
    ),
  ).toEqual(asked.map((each) => `${each} | \u2192 See page 3.`));
});

test("rows of a scale are each a question by their letters or their points", () => {
  const scale = ["Selalu", "Sering", "Jarang", "Tidak pernah"];
  const heads = "Soal\tA\tB\tC\tD\tKunci";
  expect(read(heads, ...rowsOf(scale, ["D", "D"]))).toEqual([
    "Ice floats. | A Selalu, B Sering, C Jarang, D Tidak pernah | D",
    "Mars is hot. | A Selalu, B Sering, C Jarang, D Tidak pernah | D",
  ]);
  const points = "A4 B3 C2 D1";
  expect(read(heads, ...rowsOf(scale, [points, points]))).toEqual([
    "Ice floats. | A Selalu 4, B Sering 3, C Jarang 2, D Tidak pernah 1 | ?",
    "Mars is hot. | A Selalu 4, B Sering 3, C Jarang 2, D Tidak pernah 1 | ?",
  ]);
});

test("rows beneath headings are each a question before their answers are entered, and statements beneath one that has none stay a table", () => {
  const heads = "Soal\tA\tB\tC\tKunci";
  expect(read(heads, ...rowsOf(["Ya", "Tidak", ""], ["", ""]))).toEqual([
    "Ice floats. | A Ya, B Tidak | ?",
    "Mars is hot. | A Ya, B Tidak | ?",
  ]);
  expect(
    read(
      ...[heads, "Mana?\tEs\tUap\tAir\tB", "2. Tentukan!\t\t\t\t"],
      ...["Pernyataan\tBenar\tSalah\t\t", "Ice floats.\tv\t\t\t"],
      "Mars is hot.\t\tv\t\t",
    ).at(-1),
  ).toBe("Tentukan! | Benar/Salah | Ice floats. Benar, Mars is hot. Salah");
});

/** platform/staff-interface/questions#Question that begins with an initial */
test("a question that begins with an initial is one of its sheet", () => {
  const rows = [
    "Which is red?\tVenus\tMars\tB",
    "B. J. Habibie was born in?\tParepare\tMedan\tA",
  ];
  expect(read("Soal\tA\tB\tKunci", ...rows)).toEqual([
    "Which is red? | A Venus, B Mars | B",
    "B. J. Habibie was born in? | A Parepare, B Medan | A",
  ]);
});

/** Two rows of a question each, as {@link TWO} tells them. */
const ROWS = ["Red?\tVenus\tMars\tIo\tB", "Blue?\tVenus\tMars\tNeptune\tC"];
const TWO = [
  "Red? | A Venus, B Mars, C Io | B",
  "Blue? | A Venus, B Mars, C Neptune | C",
];

/** platform/staff-interface/questions#Sheet without headings */
test("no question of a sheet is read without headings that say what each column holds", () => {
  for (const rows of [
    ROWS,
    ["1\tC1\tWhich is red?\tVenus\tMars\tB"],
    ["Our planets\tWhich is red?\tVenus\tMars\tB"],
    ["Which is red?\tA. Venus\tB. Mars\tB"],
    ["Ice floats.\tBenar\tSalah\tA", "Fish fly.\tBenar\tSalah\tA"],
    ["B. J. Habibie was born in?\tParepare\tMedan\tA"],
    // One heading is above the options of all columns.
    ["Soal\tPilihan\t\t\tKunci", "\tA\tB\tC\t", ...ROWS],
    ["Soal\tPilihan\t\t\tKunci", "Red?\tVenus\tMars\tIo\t2"],
    [
      ...["Soal\tA\tB\tC\tKunci", ...ROWS],
      ...["Soal\tPilihan\t\t\tKunci", "Red?\tVenus\tMars\tIo\t2"],
    ],
    ["Materi\tA\tB\tC\tKunci", ...ROWS],
    ["Soal\tA\tA\tC\tKunci", ...ROWS],
    ["Soal\tA\tB\tD\tKunci", ...ROWS],
    ["Soal\tA\tB\tKunci\tJawaban", ...ROWS],
  ]) {
    expect(read(...rows), rows[0]).toEqual(["without headings"]);
  }
});

test("questions whose options stand beside them with their letters need no headings", () => {
  expect(
    read(
      "1. Red?\tA. Venus\tB. Mars\tC. Io",
      "2. Blue?\tA. Venus\tB. Mars\tC. Neptune",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars, C Io | ?",
    "Blue? | A Venus, B Mars, C Neptune | ?",
  ]);
});

/** platform/staff-interface/questions#Title above the headings */
test("headings are found beneath a title, and begin anew where others follow", () => {
  const heads = "Soal\tA\tB\tC\tKunci";
  expect(read("Ulangan Harian 1\t\t\t\t", "\t\t\t\t", heads, ...ROWS)).toEqual(
    TWO,
  );
  expect(read("Kelas\t7\t\t\t", heads, ...ROWS)).toEqual([
    "unread: Kelas 7",
    ...TWO,
  ]);
  expect(
    read(heads, ...ROWS, "Kunci\tC\tB\tA\tSoal", "B\tIo\tMars\tVenus\tRed?"),
  ).toEqual([...TWO, TWO[0]]);
});

/** platform/staff-interface/questions#Number as the answer */
/** platform/staff-interface/questions#Number that is the words of another option */
test("where headings number the options, an answer may be the number of one", () => {
  for (const heads of ["Opsi 1\tOpsi 2\tOpsi 3", "1\t2\t3"]) {
    expect(
      read(
        `Soal\t${heads}\tKunci`,
        "Red?\tVenus\tMars\tIo\t2",
        "Blue?\tVenus\tMars\tNeptune\tC",
        "Which are planets?\tVenus\tMars\tIo\t1, 2",
        "How many?\t3\t4\t5\t3",
        "How many more?\t1\t4\t5\t1",
      ),
    ).toEqual([
      ...TWO,
      "Which are planets? | A Venus, B Mars, C Io | A B",
      "unread: How many? 3 4 5 3",
      "How many more? | A 1, B 4, C 5 | A",
    ]);
  }
  expect(read("Soal\tA\tB\tC\tKunci", "Red?\tVenus\tMars\tIo\t2")).toEqual([
    "unread: Red? Venus Mars Io 2",
  ]);
});

/** platform/staff-interface/questions#Options with the letters of other columns */
test("a row whose options have the letters of other columns is not read", () => {
  const heads = "Soal\tA\tB\tC\tKunci";
  for (const options of [
    "C. Venus\tA. Mars\tB. Io",
    "A. Venus\tC. Mars\tB. Io",
    "C. Venus\tA. Mars\tIo",
  ]) {
    expect(read(heads, `Red?\t${options}\tA`, ...ROWS), options).toEqual([
      `unread: Red? ${options.replaceAll("\t", " ")} A`,
      ...TWO,
    ]);
  }
  // Two names with the same initial are no letters of columns.
  expect(read(heads, "Who?\tA. Yani\tA. Rahman\tSoekarno\tB")).toEqual([
    "Who? | A A. Yani, B A. Rahman, C Soekarno | B",
  ]);
});
