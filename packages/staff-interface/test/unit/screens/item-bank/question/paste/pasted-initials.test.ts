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
  expect(read(...rows)).toEqual(found);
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
  expect(readBeside(["Bumi", "Mars"], ["B", "B"])).toEqual(["B", "B"]);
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
