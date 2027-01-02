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

/** The first of these, behind its number. */
const FIRST = "1\tRed?\tVenus\tMars\tIo\tB";

/** platform/staff-interface/questions#Sheet without headings */
test("no question of a sheet is read without headings that say what each column holds", () => {
  for (const rows of [
    ROWS,
    ["1\tC1\tWhich is red?\tVenus\tMars\tB"],
    ["Our planets\tWhich is red?\tVenus\tMars\tB"],
    ["Which is red?\tA. Venus\tB. Mars\tB"],
    ["Which is red?\tA. Venus\tB. Mars\tMars"],
    ["Which is red?\tB\tA. Venus\tB. Mars"],
    ["Which is red?\tB.\tA. Venus\tB. Mars"],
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
    ["Which planet is red?\tMars"],
    ["Ulangan Harian 1", "Which planet is red?\tMars"],
    ["No\tSoal", "1\tWhich planet is red?"],
    // A number stands for each question, of which none is here.
    ["Soal\tJawaban", "1\tDust.", "2\tWind."],
  ]) {
    expect(read(...rows), rows[0]).toEqual(["without headings"]);
  }
  // Lines are no sheet for a tab in one of them.
  expect(read("Kelas\t7", "Which planet is red?", "Mars")).toEqual([
    "unread: Kelas 7 Which planet is red? Mars",
  ]);
  expect(read("")).toEqual([]);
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
  // Each letter, and the number, may have a cell of its own.
  for (const paper of [
    ["Which is red?", "A.\tVenus\tB.\tMars"],
    ["1.\tWhich is red?\tA.\tVenus\tB.\tMars\t\t"],
  ]) {
    expect(read(...paper), paper[0]).toEqual([
      "Which is red? | A Venus, B Mars | ?",
    ]);
  }
});

/** platform/staff-interface/questions#Column without a heading */
test("a column without a heading is left out and named, and so is what stands behind the last", () => {
  expect(
    read("Soal\tA\tB\tC\t\tKunci", "Red?\tVenus\tMars\tIo\tSaturn\tB"),
  ).toEqual(["unread: Saturn", TWO[0]]);
  expect(
    read("Soal\tA\tB\tC\tKunci", ...ROWS.map((row) => `${row}\tRust.`)),
  ).toEqual(["unread: Rust. Rust.", ...TWO]);
  expect(read("\tSoal\tA\tB\tC\tKunci", FIRST, "2\t\t\t\t\t")).toEqual([
    "unread: 1",
    TWO[0],
  ]);
});

test("the headings of options may have two words before the letter", () => {
  expect(
    read(
      "Soal\tPilihan Jawaban A\tPilihan Jawaban B\tKunci\tPembahasan",
      "Red?\tVenus\tMars\tB\tRust.",
    ),
  ).toEqual(["Red? | A Venus, B Mars | B | \u2192 Rust."]);
});

/** platform/staff-interface/questions#Row without its question */
/** platform/staff-interface/questions#Numbers written beforehand */
test("a row that is not read is named with its number, and numbers without a question once or not at all", () => {
  const heads = "No\tSoal\tA\tB\tC\tKunci";
  expect(
    read(
      ...[heads, FIRST, "2\t\tVenus\tMars\tIo\tB"],
      ...["3\t\t\t\t\t", "4.\t\t\t\t\t", "II. Planets\t\t\t\t\t"],
      ...["5\tBlue?\tVenus\tMars\tNeptune\tC", "6\t\t\t\t\t", "7\t\t\t\t\t"],
    ),
  ).toEqual([
    "unread: 3 4.",
    TWO[0],
    "unread: 2 Venus Mars Io B",
    "unread: II. Planets",
    TWO[1],
  ]);
});

/** platform/staff-interface/questions#Table of a document beneath a title */
test("a table is read beneath its headings with few columns, short rows, and lines above it", () => {
  const essays = ["Why?\tDust.", "How?\tBy wind.", "When?"];
  expect(read("Ulangan Harian 1", "Kelas 7", "Soal\tKunci", ...essays)).toEqual(
    [
      "unread: Ulangan Harian 1 Kelas 7",
      "Why? | essay | Dust.",
      "How? | essay | By wind.",
      "unread: When?",
    ],
  );
  const numbered = essays.map((row, index) => `${index + 1}. ${row}`);
  expect(read("Soal\tKunci", ...numbered.slice(0, 2))).toHaveLength(2);
  expect(
    read(
      ...["Soal\tA\tB\tC\tKunci", "Red?\tA. Venus\tB. Mars\tC. Io\tB"],
      "Blue?\tA. Venus\tB. Mars\tC. Neptune",
    ),
  ).toEqual([TWO[0], "Blue? | A Venus, B Mars, C Neptune | ?"]);
  expect(
    read(
      "A. Pilihan Ganda",
      ...["No\tSoal\tA\tB\tC\tKunci", FIRST],
      ...["2.\tBlue?\tVenus\tMars", "B. Esai"],
      ...["No\tSoal\tKunci", "1.\tWhy?\tDust.", "2.\tHow?", "Selamat!"],
    ),
  ).toEqual([
    ...["unread: A. Pilihan Ganda", TWO[0], "Blue? | A Venus, B Mars | ?"],
    ...["unread: B. Esai", "Why? | essay | Dust."],
    ...["unread: 2. How?", "unread: Selamat!"],
  ]);
});

/** platform/staff-interface/questions#Letters in a picture as options */
test("a row is no statement for options that repeat their headings, or a note beneath it", () => {
  const letters = "Which part is the leaf?\tA\tB\tC\tB";
  expect(read("Soal\tA\tB\tC\tKunci", letters, ...ROWS)).toEqual([
    "Which part is the leaf? | A A, B B, C C | B",
    ...TWO,
  ]);
  const note = "Selamat!\t\t\t";
  expect(
    read("Soal\tA\tB\tKunci", "Red?\tIo\tMars\t", "Icy?\tVenus\tPluto\t", note),
  ).toEqual([
    "Red? | A Io, B Mars | ?",
    "Icy? | A Venus, B Pluto | ?",
    "unread: Selamat!",
  ]);
  expect(
    read(
      ...["Soal\tBab\tLevel\tKunci", "Why?\tAir\tMudah\tDust."],
      ...["How?\tUdara\tSulit\tWind.", note],
    ),
  ).toEqual([
    ...["unread: Bab Level", "Why? | essay | Dust.", "How? | essay | Wind."],
    "unread: Selamat!",
  ]);
  const why = ["unread: Level", "Why? | essay | \u2192 Dust."];
  expect(
    read(
      ...["No\tSoal\tLevel\tPembahasan", "1\tWhy?\tC1\tDust."],
      ...["Soal\tLevel\tPembahasan", "How?\tC1\tWind.", "Selamat!\t\t"],
    ),
  ).toEqual([
    ...[...why, "unread: Level", "How? | essay | \u2192 Wind."],
    "unread: Selamat!",
  ]);
  const judged = ["Soal\tBenar\tSalah\tKunci", "Ice floats.\tv\t\t"];
  expect(read("Judge!", ...judged)).toEqual([
    "Judge! | Benar/Salah | Ice floats. Benar",
  ]);
  expect(read("Soal\tA\tB\tC\tKunci", ...ROWS, ...judged)).toEqual([
    ...[...TWO, "unread: Benar Salah", "unread: Ice floats. v"],
  ]);
});

/** platform/staff-interface/questions#Table of keys beside questions in lines */
test("questions in lines are read as such beside a table of keys, of guides, or of other questions", () => {
  const lines = [
    ...["1.\tRed?", "A.\tVenus", "B.\tMars"],
    ...["2.\tBlue?", "A.\tVenus", "B.\tIo"],
  ];
  const beside = ["1.\tRed?\tA. Venus\tB. Mars", "2.\tBlue?\tA. Venus\tB. Io"];
  const red = "Red? | A Venus, B Mars";
  const blue = "Blue? | A Venus, B Io";
  for (const paper of [lines, beside]) {
    expect(read(...paper, "Soal\tKunci", "1\tB", "2\tA")).toEqual([
      `${red} | B`,
      `${blue} | A`,
    ]);
    for (const table of [
      ["Soal\tKunci\tPembahasan", "1\tB\tRust.", "2\tA\tGas."],
      ["No\tSoal\tKunci", "1\tRed?\tB", "2\tBlue?\tA"],
      ["Soal\tJawaban", "1\tDust.", "2\tWind."],
      ["Soal\tKunci", "Why?\tDust."],
    ]) {
      const open = [`${red} | ?`, `${blue} | ?`];
      expect(read(...table, ...paper).slice(-2), table[0]).toEqual(open);
      expect(read(...paper, ...table)[0], table[0]).toBe(open[0]);
    }
  }
  expect(read("Soal\tKunci", "Why?\tDust.", "1.\tHow?", "2.\tWhen?")).toEqual([
    "unread: Soal Kunci Why? Dust. 1. How? 2. When?",
  ]);
  expect(
    read(
      ...["Who is right?", "Question\tAnswer", "Is ice cold?\tYes"],
      "A. Ani\tB. Budi",
    ),
  ).toEqual([
    "Who is right?\nQuestion Answer\nIs ice cold? Yes | A Ani, B Budi | ?",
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
