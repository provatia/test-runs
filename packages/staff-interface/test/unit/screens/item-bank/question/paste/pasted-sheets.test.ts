/** What is read of the rows of a spreadsheet that repeat one another. */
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
  expect(read(...rows)).toEqual(asked);
  expect(read("No\tSoal\tA\tB\tKunci", ...numbered)).toEqual(asked);
  expect(read(...numbered)).toEqual(asked);
  // What stands behind the answers may be alike too.
  expect(
    read("Soal\tA\tB\tKunci\tBab", ...rowsOf(pair, answers, ["Alam"])),
  ).toEqual(["unread: Bab", ...asked]);
  expect(read(...rowsOf(pair, answers, ["See page 3."]))).toEqual(
    asked.map((each) => `${each} | \u2192 See page 3.`),
  );
});

test("rows of a scale are each a question by their letters or their points", () => {
  const scale = ["Selalu", "Sering", "Jarang", "Tidak pernah"];
  expect(read(...rowsOf(scale, ["D", "D"]))).toEqual([
    "Ice floats. | A Selalu, B Sering, C Jarang, D Tidak pernah | D",
    "Mars is hot. | A Selalu, B Sering, C Jarang, D Tidak pernah | D",
  ]);
  const points = "A4 B3 C2 D1";
  expect(read(...rowsOf(scale, [points, points]))).toEqual([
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
  const asked = [
    "Which is red? | A Venus, B Mars | B",
    "B. J. Habibie was born in? | A Parepare, B Medan | A",
  ];
  expect(read("Soal\tA\tB\tKunci", ...rows)).toEqual(asked);
  expect(read(...rows)).toEqual(asked);
});
