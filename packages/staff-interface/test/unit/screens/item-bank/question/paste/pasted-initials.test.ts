/** What is read of an answer that may be the first letter of an option. */
import { expect, test } from "vitest";
import { read } from "./told.ts";

/** Texts that ask nothing, as those of statements do. */
const TEXTS = ["Ice floats.", "Mars is hot.", "Iron rusts."];

/**
 * What is read of a question to each of `answers`, all with `options`, which
 * is the same in a sheet, in lines, and in lines with the key at their end.
 */
function readBeside(
  options: readonly string[],
  answers: readonly string[],
): readonly string[] {
  const heads = ["Soal", ...options.map((_, at) => "ABC"[at]), "Kunci"];
  const rows = answers.map((answer, index) =>
    [TEXTS[index], ...options, answer].join("\t"),
  );
  const asked = answers.map((_, index) => [
    `${index + 1}. ${TEXTS[index] ?? ""}`,
    ...options.map((option, at) => `${"ABC"[at] ?? ""}. ${option}`),
  ]);
  const key = answers.map((answer, index) => `${index + 1}. ${answer}`);
  const found = read(heads.join("\t"), ...rows);
  expect(
    read(
      ...asked.flatMap((lines, index) => [
        ...lines,
        `Kunci: ${answers[index] ?? ""}`,
      ]),
    ),
  ).toEqual(found);
  expect(read(...asked.flat(), `Kunci: ${key.join(" ")}`)).toEqual(found);
  const texts = options.map((option, at) => `${"ABC"[at] ?? ""} ${option}`);
  return found.map((each, index) => {
    const [text, shown, answer = ""] = each.split(" | ");
    expect([text, shown]).toEqual([TEXTS[index], texts.join(", ")]);
    return answer;
  });
}

/** platform/staff-interface/questions#"B" and "S" beside "Benar" and "Salah" */
test("no answer is right beside options that one names by its first letter", () => {
  const pair = ["Benar", "Salah"];
  expect(readBeside(pair, ["B", "S"])).toEqual(["? B", "? S"]);
  expect(readBeside(pair, ["A", "S", "B"])).toEqual(["A", "? S", "? B"]);
  expect(readBeside(["Mars", "Bumi"], ["B", "M"])).toEqual(["B", "? M"]);
  expect(readBeside(["Bumi", "Mars"], ["B", "M"])).toEqual(["? B", "? M"]);
});

/** platform/staff-interface/questions#Scale in several rows */
/** platform/staff-interface/questions#Scale in several questions of a document */
test("a letter beside options that several questions have is clear in a sheet where another answer shows that letters are meant, and in a document", () => {
  const scale = ["Baik", "Cukup", "Kurang"];
  const answered = (answers: readonly string[]) =>
    answers.map(
      (answer, index) =>
        `${TEXTS[index] ?? ""} | A Baik, B Cukup, C Kurang | ${answer}`,
    );
  const inSheet = (...answers: readonly string[]) =>
    read(
      "Soal\tA\tB\tC\tKunci",
      ...answers.map((answer, index) =>
        [TEXTS[index], ...scale, answer].join("\t"),
      ),
    );
  expect(inSheet("B", "C")).toEqual(answered(["? B", "? C"]));
  expect(inSheet("B", "C", "A")).toEqual(answered(["B", "C", "A"]));
  expect(inSheet("C")).toEqual(answered(["C"]));
  expect(
    read(
      ...["B", "C"].flatMap((answer, index) => [
        `${index + 1}. ${TEXTS[index] ?? ""}`,
        ...["A. Baik", "B. Cukup", "C. Kurang", `Jawaban: ${answer}`],
      ]),
    ),
  ).toEqual(answered(["B", "C"]));
});

/** platform/staff-interface/questions#Sheet with an answer in words */
test("no first letter is right in a sheet where another answer is the name of an option", () => {
  const rows = [
    "Which is hot?\tBumi\tIo\tVenus\tB",
    "Which is it?\tIo\tMars\tBumi\tC",
  ];
  const asked = (last: string) => [
    `Which is hot? | A Bumi, B Io, C Venus | ${last}`,
    "Which is it? | A Io, B Mars, C Bumi | C",
  ];
  const heads = "Soal\tA\tB\tC\tKunci";
  expect(read(heads, ...rows)).toEqual(asked("B"));
  for (const [row, said] of [
    ["Red?\tVenus\tMars\tIo\tMars", "unread: Red? Venus Mars Io Mars"],
    [
      "Red?\tVenus\tKota Mars\tIo\tkota mars",
      "unread: Red? Venus Kota Mars Io kota mars",
    ],
    ["Red?\tVenus\tMars\tIo\tM", "Red? | A Venus, B Mars, C Io | ? M"],
  ] as const) {
    expect(read(heads, ...rows, row), row).toEqual([...asked("? B"), said]);
  }
});

/** platform/staff-interface/questions#Blood groups as options */
test("a letter that is all that another option says is clear only where another answer in the sheet shows that letters are meant", () => {
  const [heads, row] = ["Soal\tA\tB\tC\tD\tKunci", "Donor?\tO\tA\tB\tAB\tA"];
  const asked = "Donor? | A O, B A, C B, D AB";
  expect(read(heads, row)).toEqual([`${asked} | ? A`]);
  expect(read(heads, row, "Red?\tVenus\tMars\tIo\tBumi\tC")).toEqual([
    `${asked} | A`,
    "Red? | A Venus, B Mars, C Io, D Bumi | C",
  ]);
  // In a document the letter stands beside its option.
  expect(read("1. Donor?", "A. O", "B. A", "C. B", "Kunci: A")).toEqual([
    "Donor? | A O, B A, C B | A",
  ]);
});

/** platform/staff-interface/questions#"B" alone beside "Benar" and "Salah" */
test('"B" is right beside "Benar" and "Salah" where another answer shows that letters are meant', () => {
  for (const first of ["Benar", "betul", "BENAR."]) {
    const pair = [first, "Salah"];
    expect(readBeside(pair, ["B", "B"])).toEqual(["? B", "? B"]);
    expect(readBeside(pair, ["B", "A"])).toEqual(["B", "A"]);
  }
  // Either way it is the second.
  expect(readBeside(["Salah", "Benar"], ["B", "B"])).toEqual(["B", "B"]);
});

test("an answer that repeats its option is right, and shows that letters are meant", () => {
  const [ice, mars] = TEXTS.map((text, index) => [
    `${index + 1}. ${text}`,
    ...["A. Benar", "B. Salah"],
  ]);
  const options = "A Benar, B Salah";
  for (const last of ["B. Salah", "B"]) {
    expect(
      read(
        ...[...(ice ?? []), "Kunci: B. Salah"],
        ...[...(mars ?? []), `Kunci: ${last}`],
      ),
    ).toEqual([
      `Ice floats. | ${options} | B`,
      `Mars is hot. | ${options} | B`,
    ]);
  }
});
