/** What is read of questions pasted from a document or a spreadsheet. */
import { describe, expect, test } from "vitest";

import {
  foundOf,
  twinsOf,
} from "../../../../../../src/screens/item-bank/question/paste/found.tsx";
import {
  askedOf,
  questionOf,
} from "../../../../../../src/screens/item-bank/question/paste/plain-question.ts";
import { blocksOf } from "../../../../../../src/screens/item-bank/question/paste/reading/reading.ts";
import { read, told } from "./told.ts";

test("numbered questions with lettered options are read, and one without an answer line has none", () => {
  expect(
    read(
      "1. Which planet is red?",
      "A. Venus",
      "B. Mars",
      "Answer: B",
      "",
      "2) Berapa bulan Mars?",
      "a) Satu",
      "b) Dua",
      "c) Tiga",
      "Kunci jawaban : (b)",
      "3. Which is nearest the Sun?",
      "(A) Mercury",
      "(B) Earth",
    ),
  ).toEqual([
    "Which planet is red? | A Venus, B Mars | B",
    "Berapa bulan Mars? | A Satu, B Dua, C Tiga | B",
    "Which is nearest the Sun? | A Mercury, B Earth | ?",
  ]);
});

/** Three numbered questions of a document that has their keys at its end. */
const WITHOUT_KEYS = [
  ...["1. Red?", "A. Venus", "B. Mars"],
  ...["2. Blue?", "A. Neptune", "B. Mars"],
  ...["3. Ringed?", "A. Saturn", "B. Mars"],
];

/** Those questions, with what is known of the answer of each. */
const withKeys = (first: string, second: string, third: string) => [
  `Red? | A Venus, B Mars | ${first}`,
  `Blue? | A Neptune, B Mars | ${second}`,
  `Ringed? | A Saturn, B Mars | ${third}`,
];

/** platform/staff-interface/questions#Number on a line of its own */
test("a question has the number that a line before it, or its first words, name", () => {
  const options = ["A. Venus", "B. Mars", "Answer: B"];
  const blocks = blocksOf(
    [
      ...["Soal nomor 5", "Which is red?", ...options],
      ...["No. 6", "Which is cold?", ...options],
      ...["Question 7: Which is small?", ...options],
      ...["No. Soal\t8", "Kompetensi\tPlanet", "8. Which is far?", ...options],
    ].join("\n"),
  );
  expect(
    blocks.map((block) => [
      block.kind === "question" ? block.number : undefined,
      told(block),
    ]),
  ).toEqual([
    [5, "Which is red? | A Venus, B Mars | B"],
    [6, "Which is cold? | A Venus, B Mars | B"],
    [7, "Which is small? | A Venus, B Mars | B"],
    [undefined, "unread: Kompetensi Planet"],
    [8, "Which is far? | A Venus, B Mars | B"],
  ]);
});

/** What is read of `lines` as questions. */
const asked = (...lines: readonly string[]) =>
  read(...lines).filter((each) => !each.startsWith("unread"));

/** platform/staff-interface/questions#Answer in a short word or in a sentence */
/** platform/staff-interface/questions#Letter alone behind the options */
test("a line that names the answer in other words is never a part of an option, and marks one letter alone", () => {
  for (const [line, right] of [
    ["Answer: B. Mars", "B"],
    ["Jawaban yang benar: b", "B"],
    ["The correct answer: B", "B"],
    ["Jawab: B", "B"],
    ["JAWAB B", "B"],
    ["Key: B", "B"],
    ["Correct key = B", "B"],
    ["Ans: B", "B"],
    ["Ans. (b)", "B"],
    ["Jawaban yang benar adalah B", "B"],
    ["Jadi, jawaban yang paling tepat untuk soal ini adalah: B.", "B"],
    ["The correct answer to this question is B.", "B"],
    ["Jawabannya : B", "B"],
    ["Final answer: B", "B"],
    ["Kunci resmi: B", "B"],
    ["Answer choice: B", "B"],
    ["Therefore, the answer is B.", "B"],
    ["Sehingga jawaban dari pernyataan tersebut adalah B.", "B"],
    ["Kunci\tB. Mars", "B"],
    ["B", "B"],
    ["Jawab: Jupiter", "? Jupiter"],
    ["Answer:", "?"],
    ["Answer: ........", "?"],
    ["Key: E", "? E"],
  ] as const) {
    expect(read("Red?", "A. Venus", "B. Mars", line)).toEqual([
      `Red? | A Venus, B Mars | ${right}`,
    ]);
  }
  expect(
    read("Red?", "A. Venus", "B. Mars", "Jawab: B", "Kunci: A", "Key: B"),
  ).toEqual(["Red? | A Venus, B Mars | ? B / A"]);
});

/** platform/staff-interface/questions#Answer in the words of an option */
test("an answer that is the words of one option marks it, also above the options, and no other does", () => {
  const options = ["A. Tokyo", "B. Kyoto", "C. Nara"];
  const asked = "Old capital? | A Tokyo, B Kyoto, C Nara";
  for (const [line, right] of [
    ["Jawaban: Kyoto", "B"],
    ["Answer: Kyoto.", "B"],
    ["Jawaban: Osaka", "? Osaka"],
    ["Jawaban: Kyoto, Nara", "? Kyoto, Nara"],
    ["Jawaban siswa: Kyoto", "? Jawaban siswa: Kyoto"],
  ] as const) {
    expect(read("1. Old capital?", ...options, line)).toEqual([
      `${asked} | ${right}`,
    ]);
  }
  expect(
    read("1. Old capital?", "Jawaban: Kyoto", ...options, "2. Why? ...", "B"),
  ).toEqual([`${asked} | B`, "unread: Why? ... B"]);
  // What differs in a sign, and what two options say, leaves it open.
  expect(read("1. Root?", "A. -2", "B. 3", "Kunci: 2")).toEqual([
    "Root? | A -2, B 3 | ? 2",
  ]);
  expect(read("1. Root?", "A. 2", "B. 3", "C. 2", "Kunci: 2")).toEqual([
    "Root? | A 2, B 3, C 2 | ? 2",
  ]);
});

/** platform/staff-interface/questions#Answer that may not be the right one */
test("an answer that a word names otherwise than as the right one marks none, and is said as it stands", () => {
  for (const line of [
    ...[
      "Jawaban siswa: B",
      "Jawaban Anda B. Mars",
      "Jawaban yang salah adalah B",
    ],
    ...["Jawaban tidak tepat: B", "Jawaban sementara: B. Mars"],
    ...[
      "Your answer: B",
      "Wrong answer: B. Mars",
      "The incorrect answer is B.",
    ],
  ]) {
    expect(read("1. Red?", "A. Venus", "B. Mars", line)).toEqual([
      `Red? | A Venus, B Mars | ? ${line}`,
    ]);
  }
  expect(
    read("1. Red?", "A. Venus", "B. Mars", "Jawaban siswa: A", "Kunci: B"),
  ).toEqual(["Red? | A Venus, B Mars | ? Jawaban siswa: A / B"]);
  expect(read("1. Which is red, A or B?", "Jawaban siswa: B")).toEqual([
    "unread: Which is red, A or B? Jawaban siswa: \u2026",
  ]);
  expect(read("1. Why is it red?", "Jawaban siswa: It rusts.")).toEqual([
    "Why is it red? | essay | It rusts.",
  ]);
  expect(
    read(
      ...["1. Judge each.", "Pernyataan\tBenar\tSalah"],
      ...["Mars is red.\t[ ]\t[ ]", "Venus is cold.\t[ ]\t[ ]"],
      "Jawaban siswa: Benar, Salah",
    ),
  ).toEqual([
    "Judge each. | Benar/Salah | Mars is red. ?, Venus is cold. ? | ? Jawaban siswa: Benar, Salah",
  ]);
  const heads = ["Soal", "A", "B", "Jawaban siswa"];
  expect(
    read(heads.join("\t"), ["Red?", "Venus", "Mars", "B"].join("\t")),
  ).toEqual(["unread: Jawaban siswa", "Red? | A Venus, B Mars | ?"]);
});

/** platform/staff-interface/questions#Answers above their questions */
test("where answers stand before the first question and none behind the last, none is read and each is named", () => {
  const [first, second] = [WITHOUT_KEYS.slice(0, 3), WITHOUT_KEYS.slice(3, 6)];
  const [red = "", blue = ""] = withKeys("?", "?", "");
  const answers = ["Jawaban: B", "Jawaban: A"];
  const unread = answers.map((answer) => `unread: ${answer}`);
  expect(
    read("LATIHAN", answers[0] ?? "", ...first, answers[1] ?? "", ...second),
  ).toEqual(["unread: LATIHAN", unread[0], red, unread[1], blue]);
  const keyed = ["LATIHAN 1", "Kunci: 1. A 2. B", ...first, ...second];
  expect(
    asked(...keyed, "", "LATIHAN 2", "Kunci: 1. B 2. A", ...first, ...second),
  ).toEqual([red, blue, red, blue]);
  const table = ["Pernyataan\tBenar\tSalah", "Io is red.\t[ ]\t[ ]"];
  expect(
    asked(
      ...["Jawaban: Benar", "1. Judge it.", ...table],
      ...["Jawaban: Salah", "2. Judge that.", ...table],
    ),
  ).toEqual([
    "Judge it. | Benar/Salah | Io is red. ?",
    "Judge that. | Benar/Salah | Io is red. ?",
  ]);
  expect(
    asked("Jawaban B. Mars", ...first, "Jawaban A. Neptune", ...second),
  ).toEqual([red, blue]);
  // The title of a part, or what is said of all answers, is none.
  for (const title of ["A", "Jawaban: ditulis di lembar jawaban."]) {
    expect(asked(title, "", ...first, "Jawaban: B", ...second)).toEqual(
      withKeys("B", "?", "").slice(0, 2),
    );
  }
  // One behind the last, or a letter alone there, is of the question above it.
  for (const last of ["Jawaban: A", "A", "Kunci: 2. A 3. B", "2. A\n3. B"]) {
    expect(
      asked("Jawaban: C", ...first, "Jawaban: B", ...second, last),
    ).toEqual(withKeys("B", "A", "").slice(0, 2));
  }
  // What a question lists before its options is no key.
  expect(
    asked("1. Which are gases?", "1. C", "2. N", "A. 1", "B. 2", ...second),
  ).toEqual(["Which are gases?\n1. C\n2. N | A 1, B 2 | ?", blue]);
});

/** platform/staff-interface/questions#Answer without a colon */
test("an answer without a colon is never a part of the last option, whatever stands behind its letter", () => {
  for (const [line, right] of [
    ["Jawaban B. Mars", "B | \u2192 It rusts."],
    ["Kunci jawaban B) Mars", "B | \u2192 It rusts."],
    ["Jawaban yang benar (B) Mars", "B | \u2192 It rusts."],
    ["Answer b. Mars", "B | \u2192 It rusts."],
    ["Jawaban B Mars", "B | \u2192 It rusts."],
    ["Jawaban B - Mars", "B | \u2192 It rusts."],
    ["Jawaban B. Berkarat.", "B | \u2192 Berkarat.\nIt rusts."],
    ["Jawaban A salah.", "? A salah. | \u2192 It rusts."],
  ] as const) {
    expect(
      read("Red?", "A. Venus", "B. Mars", line, "Pembahasan: It rusts."),
    ).toEqual([`Red? | A Venus, B Mars | ${right}`]);
  }
});

const IRON = ["Which hold iron?", "A. Mars", "B. Gold", "C. Rust", "D. Lead"];

/** platform/staff-interface/questions#Answer that names two letters */
test("letters that an answer joins are right together, and what it says behind them explains", () => {
  const asked = "Which hold iron? | A Mars, B Gold, C Rust, D Lead";
  for (const line of [
    ...["Answer: A and C", "Answer: A, C", "Answers: C & A", "Key: A + C."],
    ...["Jawaban: c; a", "Jawaban A dan C", "Kunci: (A), (C)"],
    "The right answers are A and C",
    "Jawaban yang benar adalah A, C",
    "Answer: A. Mars, C. Rust",
    "Answer: A. Mars C. Rust",
    "Jawaban: A) Mars dan C) Rust",
  ]) {
    expect(read(...IRON, line)).toEqual([`${asked} | A C`]);
  }
  expect(read(...IRON, "Answer: A, B, dan D")).toEqual([`${asked} | A B D`]);
  for (const [line, right, explanation] of [
    ["Answer: A, C. Both rust.", "A C", "Both rust."],
    ["Jawaban: A dan C karena berkarat", "A C", "karena berkarat"],
    ["Answer: C. Not B and D. Both shine.", "C", "Not B and D. Both shine."],
  ] as const) {
    expect(read(...IRON, line)).toEqual([
      `${asked} | ${right} | \u2192 ${explanation}`,
    ]);
  }
});

/** platform/staff-interface/questions#Answer that leaves open which option it names */
test("an answer that leaves open which option it names marks none", () => {
  for (const stated of [
    ...["A or C", "A atau C", "A/C", "A C", "A. C", "A, or C", "A, C benar"],
    ...["A. Mars, C. Vesta", "A, E", "A, B, atau C", "B, B, B"],
    ...["C. Mars", "A. Rust, C. Mars"],
    "a. It is red. b. It shines.",
  ]) {
    expect(read(...IRON, `Answer: ${stated}`)).toEqual([
      `Which hold iron? | A Mars, B Gold, C Rust, D Lead | ? ${stated}`,
    ]);
  }
});

test("an option that begins with initials, or is a sign, is known again behind its letter", () => {
  expect(
    read(
      ...["1. Who?", "A. J. Leimena", "B. Hatta", "C. H. Agus Salim"],
      ...[
        "Kunci: C. H. Agus Salim",
        "2. Which?",
        "A. +",
        "B. -",
        "Kunci: A. +",
      ],
    ),
  ).toEqual([
    "Who? | A J. Leimena, B Hatta, C H. Agus Salim | C",
    "Which? | A +, B - | A",
  ]);
});

/** platform/staff-interface/questions#Answers of several questions in one line */
test("as many letters as there are questions without an answer are of none of them", () => {
  expect(read(...WITHOUT_KEYS, "Kunci: B, A, C")).toEqual(
    withKeys("?", "?", "? Kunci: B, A, C"),
  );
  expect(
    read(...WITHOUT_KEYS.slice(0, 3), "Kunci: B", ...IRON, "Kunci: A, C"),
  ).toEqual([
    "Red? | A Venus, B Mars | B",
    "Which hold iron? | A Mars, B Gold, C Rust, D Lead | A C",
  ]);
  // A scanner reads the number 1 as a letter.
  expect(read(...WITHOUT_KEYS, "Kunci: l. B 2. A 3. A")).toEqual(
    withKeys("?", "?", "? l. B 2. A 3. A"),
  );
});

/** platform/staff-interface/questions#Instruction that begins as an answer does */
test("a sentence that begins with the word of an answer and names no letter is none", () => {
  expect(
    read(
      ...["1. Red?", "A. Venus", "B. Mars", "Jawab: B", ""],
      ...["Jawab soal berikut:", "2. Who is it?"],
      ...["A. The one who gave the", "answer in part of a test", "B. A man"],
      ...["Key terms: planet", "3. Blue?", "A. Mars", "B. One that has no"],
      "jawaban adalah satu",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B",
    "unread: Jawab soal berikut:",
    "Who is it? | A The one who gave the answer in part of a test, B A man | ?",
    "unread: Key terms: planet",
    "Blue? | A Mars, B One that has no jawaban adalah satu | ?",
  ]);
});

/** platform/staff-interface/questions#Reason on the line of the answer */
test("what the line of the answer says behind the letter explains it, but for the words of the option", () => {
  for (const [line, explained] of [
    ["Jawaban: B. Its dust is rust.", "Its dust is rust."],
    ["Jawaban yang benar adalah B karena berkarat.", "karena berkarat."],
    ["Answer: B, because it rusts.", "because it rusts."],
  ] as const) {
    expect(
      read("1. Red?", "A. Venus", "B. Mars", line, "2. Blue?", "A. Mars"),
    ).toEqual([
      `Red? | A Venus, B Mars | B | \u2192 ${explained}`,
      "unread: Blue? A. Mars",
    ]);
  }
  expect(
    read(
      ...["1. Red?", "A. Venus", "B. Mars", "Jawaban: B. It rusts."],
      ...["Pembahasan:", "As iron does."],
    ),
  ).toEqual(["Red? | A Venus, B Mars | B | \u2192 It rusts.\nAs iron does."]);
});

/** platform/staff-interface/questions#Keys at the end of a document */
/** platform/staff-interface/questions#Keys of one of several papers */
/** platform/staff-interface/questions#Keys with their points */
test("keys that stand together after the questions are the answers of those with their numbers, however they are written", () => {
  for (const keys of [
    ["Kunci: 1. B 2. A 3. A"],
    ["Kunci jawaban", "1. B", "2. A", "3. A"],
    ["", "KUNCI JAWABAN TRYOUT SKD PAKET 2", "", "3-A, 1-B, 2-A"],
    ["Answers:", "1) B  2) A  3) A"],
    ["No\tKunci", "1\tB", "2\tA", "3\tA [table]"],
    ["1. B 2. A", "3. A"],
    ["Kunci Jawaban", "Kelas XII", "1 (b); 2 (a); 3 (a)"],
    ["KUNCI JAWABAN PAKET A", "1. B 2. A 3. A"],
    ["Kunci jawaban", "Mata pelajaran : IPA", "Kelas : IX", "1.b 2.a 3.a"],
    ["KUNCI", "No\tJawaban\tSkor", "1\tB\t1", "2\tA\t2.5", "3\tA\t1 [table]"],
    ["No\tKunci\tSkor\tNo\tKunci\tSkor", "1\tb\t1\t3\ta\t2", "2\ta\t1"],
  ]) {
    expect(read(...WITHOUT_KEYS, ...keys)).toEqual(withKeys("B", "A", "A"));
  }
  expect(
    read(...WITHOUT_KEYS, "Kunci: 1. A1 B5", "2. A 5 B 1", "3. A, B"),
  ).toEqual([
    "Red? | A Venus 1, B Mars 5 | ?",
    "Blue? | A Neptune 5, B Mars 1 | ?",
    "Ringed? | A Saturn, B Mars | A B",
  ]);
});

/** platform/staff-interface/questions#Key that differs from the answer line */
test("a key that differs from the line of the answer leaves the question without one", () => {
  expect(
    read(
      ...[...WITHOUT_KEYS.slice(0, 3), "Jawab: B"],
      ...[...WITHOUT_KEYS.slice(3), "Jawab: B"],
      "Kunci: 1. B 2. B 3. A",
    ),
  ).toEqual(withKeys("B", "B", "? B / A"));
});

/** platform/staff-interface/questions#Key of a question that is not there */
test("a key whose number no question has is named and is no answer", () => {
  expect(read(...WITHOUT_KEYS, "Kunci: 1. B 2. A 4. A")).toEqual([
    ...withKeys("B", "A", "?"),
    "unread: Kunci: 4. A",
  ]);
});

/** Statements to judge, which are no questions here but have numbers. */
const TO_JUDGE = ["1. Mars is red.", "2. Venus is cold.", "3. Iron rusts."];

/** platform/staff-interface/questions#Statements to judge before the questions */
test("beneath headings in other words than those of the parts, keys are of the part with that label", () => {
  const asked = ["A. BENAR SALAH", ...TO_JUDGE, "B. PILIHAN GANDA"];
  const judged = ["1. B 2. S 3. B"];
  for (const [first, second] of [
    ["BAGIAN A", "BAGIAN B"],
    ["A. B-S", "B. PG"],
    ["I. Benar atau salah", "II. Pilihan Ganda"],
  ]) {
    expect(
      read(
        ...[...asked, ...WITHOUT_KEYS, "KUNCI JAWABAN"],
        ...[first ?? "", ...judged, second ?? "", "1. A 2. B 3. A"],
      ).filter((each) => !each.startsWith("unread")),
    ).toEqual(withKeys("A", "B", "A"));
  }
});

/** platform/staff-interface/questions#Keys that fit two parts */
test("a list of keys that two parts of a text have the numbers of is of neither, unless a heading names one", () => {
  const essays = ["1. Why is Mars red?", "2. Describe it.", "3. Draw it."];
  for (const others of [TO_JUDGE, essays, WITHOUT_KEYS]) {
    const blocks = read(...WITHOUT_KEYS, ...others, "Kunci: 1. B 2. A 3. A");
    expect(blocks.slice(0, 3)).toEqual(withKeys("?", "?", "?"));
    expect(blocks.at(-1)).toBe("unread: Kunci: 1. B 2. A 3. A");
  }
});

/** platform/staff-interface/questions#Keys that fit one part alone */
test("a list of keys is of the one part of a text that has all its numbers, with and without options", () => {
  const short = [
    "1. Ibu kota Bali adalah \u2026",
    "2. Ibu kota Aceh adalah \u2026",
  ];
  for (const lines of [
    [...WITHOUT_KEYS, ...short],
    [...short, ...WITHOUT_KEYS],
    [...WITHOUT_KEYS, ...WITHOUT_KEYS.slice(0, 6)],
  ]) {
    const blocks = read(...lines, "Kunci: 1. B 2. A 3. A");
    expect(blocks).toEqual(
      expect.arrayContaining([...withKeys("B", "A", "A")]),
    );
    expect(blocks.join()).not.toContain("Kunci");
  }
  const judged = [...TO_JUDGE, "4. Ice is hot."];
  const blocks = read(...WITHOUT_KEYS, ...judged, "Kunci: 1. B 2. S 3. B 4. S");
  expect(blocks.slice(0, 3)).toEqual(withKeys("?", "?", "?"));
  expect(blocks.at(-1)).toBe("unread: Kunci: 1. B 2. S 3. B 4. \u2026");
});

/** platform/staff-interface/questions#Heading that may be of two parts */
test("a heading above keys names no part where its words are of another than its label, or may be of two", () => {
  const second = WITHOUT_KEYS.slice(0, 6);
  const two = ["A. Pilihan Ganda", ...second, "B. PG", ...second];
  const either = withKeys("?", "?", "").slice(0, 2);
  expect(asked(...two, "KUNCI JAWABAN", "PG", "1. A 2. B")).toEqual([
    ...either,
    ...either,
  ]);
  expect(asked(...two, "KUNCI JAWABAN", "B. PG", "1. A 2. B")).toEqual([
    ...either,
    ...withKeys("A", "B", "").slice(0, 2),
  ]);
  expect(
    asked(
      ...["A. PG", ...WITHOUT_KEYS, "B. BENAR SALAH", ...TO_JUDGE],
      ...["KUNCI JAWABAN", "A. BENAR SALAH", "1. B 2. S 3. B"],
    ),
  ).toEqual(withKeys("?", "?", "?"));
});

/** platform/staff-interface/questions#Heading that may be of two parts */
test("keys that follow others without a heading are of no part that is named above the first", () => {
  expect(
    asked(
      ...["A. PG", ...WITHOUT_KEYS, "B. PG", ...WITHOUT_KEYS.slice(0, 6)],
      ...["KUNCI JAWABAN", "A. PG", "1. B 2. A 3. A", "1. A 2. B"],
    ),
  ).toEqual([
    ...withKeys("B", "A", "A"),
    ...withKeys("?", "?", "").slice(0, 2),
  ]);
});

/** platform/staff-interface/questions#Two parts, each with its keys */
test("what is counted on behind keys is of another part than what stands before them", () => {
  expect(
    asked(
      ...["A. PG", ...WITHOUT_KEYS.slice(0, 6), "Kunci: 1. B 2. A"],
      ...["B. ISIAN", "3. Ibu kota Bali", "4. Ibu kota Aceh"],
      ...["C. PG", ...WITHOUT_KEYS, "4. Big?", "A. Io", "B. Mars"],
      ...["KUNCI JAWABAN", "B. ISIAN", "3. B 4. A"],
    ),
  ).toEqual([
    ...withKeys("B", "A", "").slice(0, 2),
    ...withKeys("?", "?", "?"),
    "Big? | A Io, B Mars | ?",
  ]);
});

/** platform/staff-interface/questions#Keys beneath the headings of the parts */
test("a question that reads as a line above another does is not taken for a heading of keys", () => {
  const again = ["Look at this.", "A. Io", "B. Titan"];
  expect(
    read("Look at this.", ...WITHOUT_KEYS, ...again, "Kunci: 1. B 2. A 3. A"),
  ).toEqual([
    "unread: Look at this.",
    ...withKeys("B", "A", "A"),
    "Look at this. | A Io, B Titan | ?",
  ]);
});

/** platform/staff-interface/questions#Heading of a part that lacks a key */
test("keys beneath the heading of a part that lacks one of their numbers are of none", () => {
  const second = WITHOUT_KEYS.slice(0, 6);
  const blocks = read(
    ...["A. PG", ...second, "B. PG KOMPLEKS", ...WITHOUT_KEYS],
    ...["KUNCI JAWABAN", "A. PG", "1. B 2. A 3. A"],
  );
  expect(blocks.filter((each) => !each.startsWith("unread"))).toEqual([
    ...withKeys("?", "?", "").slice(0, 2),
    ...withKeys("?", "?", "?"),
  ]);
  expect(blocks.at(-1)).toBe("unread: KUNCI JAWABAN 1. B 2. A 3. A");
});

/** platform/staff-interface/questions#Answers of several questions in one line */
test("as many letters as there are questions, some of which are not read, are of none of them", () => {
  const unread = ["1. Where?", "A. Block B. Floor 2 B. Station C. Mill"];
  expect(
    read(...unread, ...WITHOUT_KEYS.slice(3), "Kunci: B, A, C").slice(1),
  ).toEqual(withKeys("", "?", "? Kunci: B, A, C").slice(1));
});

/** platform/staff-interface/questions#Key that may be of a question not read */
test("a key that may be of a question whose options are not read is named, and is no answer", () => {
  const [first, second] = [WITHOUT_KEYS.slice(0, 3), WITHOUT_KEYS.slice(3, 6)];
  const options = "A. Block B. Floor 2 B. Station C. Mill";
  for (const unread of [["1. Where?", options], [`1. Where? ${options}`]]) {
    expect(
      read(
        ...["Part I", ...unread, ...second, "Part II", ...first],
        "Kunci: 1. B 2. A",
      ),
    ).toEqual([
      "unread: Part I",
      "unread: Where? A. Block B. Floor 2 B. Station \u2026",
      "Blue? | A Neptune, B Mars | A",
      "unread: Part II",
      "Red? | A Venus, B Mars | ?",
      "unread: Kunci: 1. B",
    ]);
  }
});

/** platform/staff-interface/questions#Question behind one whose options are not read */
test("a question behind one whose options are not read has its own text and options", () => {
  const counting = [
    ...["Look at these:", "(1) yeast", "(2) a mould", "(3) a virus"],
    "Which lives in the gut?",
  ];
  const lettered = ["A. yeast", "B. a mould", "C. bacteria E. coli"];
  const [, ...options] = WITHOUT_KEYS.slice(0, 3);
  expect(
    read(
      ...[`3. ${counting.join("\n")}`, ...lettered],
      ...["4. Red?", ...options, "Kunci: 3. A 4. B"],
    ),
  ).toEqual([
    "unread: Look at these: (1) yeast (2) a mould \u2026",
    "Red? | A Venus, B Mars | B",
    "unread: Kunci: 3. A",
  ]);
  expect(
    read(
      ...["5. Where?", ...lettered, "Part II"],
      ...[`1. ${counting.join("\n")}`, ...options],
    ),
  ).toEqual([
    "unread: Where? A. yeast B. a mould C. bacteria \u2026",
    `${counting.join("\n")} | A Venus, B Mars | ?`,
  ]);
});

/** platform/staff-interface/questions#Two parts, each with its keys */
test("keys are of the questions between them and the keys before", () => {
  expect(
    read(
      ...[...WITHOUT_KEYS, "Kunci", "1. B 2. A 3. A", "Bagian 2"],
      ...[...WITHOUT_KEYS, "Kunci", "1. A 2. B 3. B"],
    ),
  ).toEqual([
    ...withKeys("B", "A", "A"),
    "unread: Bagian 2",
    ...withKeys("A", "B", "B"),
  ]);
});

/** platform/staff-interface/questions#Keys beneath the headings of the parts */
test("keys beneath the heading of a part are of its questions, however many the lines of another part are", () => {
  const essays = ["B. URAIAN", "1. Jelaskan hujan!", "2. Sebutkan 3 awan!"];
  const guides = ["B. Uraian:", "1. Air menguap.", "2. Sirus."];
  const [first, second] = [WITHOUT_KEYS.slice(0, 6), WITHOUT_KEYS.slice(3, 6)];
  const asked = [
    "unread: A. PILIHAN GANDA",
    ...withKeys("B", "A", "").slice(0, 2),
    "unread: B. URAIAN 1. Jelaskan hujan! 2. Sebutkan 3 \u2026",
  ];
  expect(
    read(
      ...["A. PILIHAN GANDA", ...first, ...essays],
      ...["KUNCI JAWABAN", "A. Pilihan Ganda", "1. B", "2. A", ...guides],
    ),
  ).toEqual([...asked, "unread: B. Uraian: 1. Air menguap. 2. Sirus."]);
  expect(
    read(
      ...["BAGIAN 1", ...first, "BAGIAN 2", ...first, "BAGIAN 3", ...second],
      ...["KUNCI JAWABAN", "BAGIAN 1", "1. B 2. A", "BAGIAN 2", "1. A", "2. B"],
      ...["BAGIAN 3", "1. A 2. B"],
    ),
  ).toEqual([
    "unread: BAGIAN 1",
    ...withKeys("B", "A", "").slice(0, 2),
    "unread: BAGIAN 2",
    ...withKeys("A", "B", "").slice(0, 2),
    "unread: BAGIAN 3",
    "Blue? | A Neptune, B Mars | ?",
    "unread: BAGIAN 3 1. A 2. B",
  ]);
  expect(
    read(
      ...["BAGIAN 1", ...first, "BAGIAN 2", "Jodohkan!", "1. Io", "2. Mars"],
      ...["KUNCI JAWABAN", "BAGIAN 2", "1. B 2. A"],
    ),
  ).toEqual([
    "unread: BAGIAN 1",
    ...withKeys("?", "?", "").slice(0, 2),
    "unread: BAGIAN 2 Jodohkan! 1. Io 2. Mars",
    "unread: KUNCI JAWABAN 1. B 2. A",
  ]);
});

/** A part whose items are counted as questions are, with what they match. */
const TO_MATCH = [
  ...["1. Capital of Bali", "2. Capital of Aceh", "3. Capital of Java"],
  ...["a. Bandung", "b. Denpasar", "c. Banda Aceh"],
];

/** platform/staff-interface/questions#Keys of a matching part alone */
test("a part that asks to match is no question, and no question takes a key that may be of its items", () => {
  const asked = ["A. PILIHAN GANDA", ...WITHOUT_KEYS];
  const unanswered = withKeys("?", "?", "?");
  for (const heading of [["B. MENJODOHKAN"], ["B. JODOH"], ["Matching"], []]) {
    expect(
      read(
        ...[...asked, "B. MENJODOHKAN", ...TO_MATCH],
        ...["KUNCI JAWABAN", ...heading, "1. B", "2. A", "3. B"],
      ).filter((each) => !each.startsWith("unread")),
    ).toEqual(unanswered);
  }
  expect(
    read(
      ...[...asked, "B. MENJODOHKAN", ...TO_MATCH],
      ...["KUNCI JAWABAN", "1. B", "2. A", "3. B"],
    ),
  ).toEqual([
    "unread: A. PILIHAN GANDA",
    ...unanswered,
    "unread: B. MENJODOHKAN 1. Capital of Bali 2. Capital \u2026",
    "unread: KUNCI JAWABAN 1. B 2. A 3. B",
  ]);
});

/** platform/staff-interface/questions#Keys of a matching part alone */
test("keys beneath a heading that asks to match are of no question, where the items have no numbers too", () => {
  expect(
    read(
      ...["A. PG", ...WITHOUT_KEYS, "B. MENJODOHKAN", "Bali - Aceh - Java"],
      ...["KUNCI JAWABAN", "JODOH", "1. B 2. A 3. B"],
    ).filter((each) => !each.startsWith("unread")),
  ).toEqual(withKeys("?", "?", "?"));
});

/** platform/staff-interface/questions#Matching part before the questions */
test("beside a part that asks to match, keys are of the part that the label or the words above them name", () => {
  for (const heading of ["B. PG", "II. Pilihan Ganda", "PILIHAN GANDA"]) {
    const [part, ...others] = read(
      ...["A. MENJODOHKAN", ...TO_MATCH, "B. PILIHAN GANDA", ...WITHOUT_KEYS],
      ...["KUNCI JAWABAN", "A. JODOH", "1. B", "2. A", "3. A"],
      ...[heading, "1. A", "2. B", "3. A"],
    );
    expect(part).toMatch(/^unread: A\. MENJODOHKAN 1\. Capital of Bali/);
    expect(others.filter((each) => !each.startsWith("unread"))).toEqual(
      withKeys("A", "B", "A"),
    );
  }
});

/** platform/staff-interface/questions#Numbers that run on through a matching part */
test("a key is of the question whose number no item to match has", () => {
  expect(
    read(
      ...["A. PILIHAN GANDA", ...WITHOUT_KEYS, "B. MENJODOHKAN"],
      ...["4. Capital of Bali", "5. Capital of Aceh", "a. Aceh", "b. Bali"],
      ...["KUNCI JAWABAN", "1. B 2. A 3. B 4. b 5. a"],
    ),
  ).toEqual([
    "unread: A. PILIHAN GANDA",
    ...withKeys("B", "A", "B"),
    "unread: B. MENJODOHKAN",
    "unread: Capital of Bali",
    "unread: Capital of Aceh Aceh Bali",
    "unread: KUNCI JAWABAN 4. b 5. a",
  ]);
});

/** platform/staff-interface/questions#Numbers that run on through a matching part */
test("the options of a part to match, or the next heading, end it, and a question behind them is read", () => {
  const items = ["A. MENJODOHKAN", "", "1. Bali", "", "2. Aceh"];
  const question = ["3. Red?", "A. Venus", "B. Mars", "Answer: B"];
  for (const between of [
    ["a. Aceh", "b. Bali"],
    ["", "B. PILIHAN GANDA", ""],
  ]) {
    expect(asked(...items, ...between, ...question)).toEqual([
      "Red? | A Venus, B Mars | B",
    ]);
  }
});

/** platform/staff-interface/questions#Matching part without a heading */
test("without headings, no question takes a key that may be of a line without options", () => {
  const items = TO_MATCH.slice(0, 2);
  const keys = ["KUNCI JAWABAN", "1. B 2. A"];
  for (const lines of [
    [...WITHOUT_KEYS, ...items],
    [...items, ...WITHOUT_KEYS],
    ["ULANGAN HARIAN", ...WITHOUT_KEYS, ...items],
  ]) {
    const blocks = read(...lines, ...keys);
    expect(blocks.filter((each) => !each.startsWith("unread"))).toEqual(
      withKeys("?", "?", "?"),
    );
    expect(blocks.at(-1)).toBe("unread: KUNCI JAWABAN 1. B 2. A");
  }
  expect(read("1. The red planet", "Explanation: Mars.")).toEqual([
    "The red planet | essay | \u2192 Mars.",
  ]);
});

/** platform/staff-interface/questions#Matching part behind the model answers */
test("a part that asks to match is found behind the model answers of another", () => {
  const essays = ["II. ESAI", "1. Jelaskan!", "2. Uraikan!", "3. Hitunglah!"];
  const answers = ["1. Karena debu.", "2. Karena angin.", "3. Lima."];
  for (const part of [
    ["III. MENJODOHKAN", ...TO_MATCH.slice(0, 2)],
    ["Match each word with its meaning.", ...TO_MATCH],
  ]) {
    const blocks = read(
      ...["I. PILIHAN GANDA", ...WITHOUT_KEYS, ...essays],
      ...["Kunci jawaban:", ...answers, ...part],
      ...["Kunci jawaban:", "1. B", "2. A"],
    );
    expect(blocks.slice(1, 4)).toEqual(withKeys("?", "?", "?"));
    expect(blocks.at(-1)).toBe("unread: Kunci jawaban: 1. B 2. A");
    expect(
      asked(
        ...["I. PG", ...WITHOUT_KEYS, "Kunci jawaban:", "1. A 2. B 3. A"],
        ...["II. ESAI", "1. Jelaskan!", "Kunci jawaban:", "Karena debu."],
        ...[...part, "Kunci jawaban:", "1. B", "2. A"],
      ),
    ).toEqual(withKeys("A", "B", "A"));
  }
});

/** platform/staff-interface/questions#Question about a list of pairs */
test("a question that asks about a list of pairs is no part to match, and what follows a text on matching is read", () => {
  const list = ["Look at the matching pairs:", "1. Io, Mars", "2. Moon, Earth"];
  const text = list.join("\n");
  const options = ["A. The first", "B. The second"];
  expect(read(...list, "Which is right?", ...options)).toEqual([
    `${text}\nWhich is right? | A The first, B The second | ?`,
  ]);
  expect(read(...list, ...options, "Answer: B")).toEqual([
    `${text} | A The first, B The second | B`,
  ]);
  const matched = ["Perhatikan!", "Pasangkan!", "1. Io", "2. Titan"];
  expect(
    read(`1. ${matched.join("\n")}`, "A. 1-a, 2-b", "B. 1-b, 2-a"),
  ).toEqual([`${matched.join("\n")} | A 1-a, 2-b, B 1-b, 2-a | ?`]);
  expect(
    read("Her matching shoes", "1. Why?", "Explanation: She likes them."),
  ).toEqual([
    "unread: Her matching shoes",
    "Why? | essay | \u2192 She likes them.",
  ]);
});

/** platform/staff-interface/questions#Statements answered by their numbers */
test("beside a part that asks to match, answers of the statements in a question are of no other", () => {
  expect(
    read(
      ...["A. MENJODOHKAN", "4. Bali", "5. Aceh", "a. Aceh", "b. Bali"],
      ...["B. PG", ...WITHOUT_KEYS.slice(0, 6), "3. True or false?"],
      ...["1. Mars is red.", "2. Venus is cold.", "Jawaban: 1. B 2. S"],
    ).slice(-4),
  ).toEqual([
    ...withKeys("?", "?", "").slice(0, 2),
    "unread: True or false? 1. Mars is red. 2. \u2026",
    "unread: Jawaban: 1. B 2. S",
  ]);
  expect(
    read(
      ...[...WITHOUT_KEYS.slice(0, 6), "3. True (B) or false (S)"],
      ...["1. Mars is red", "2. Venus is cold", "Jawaban: 1. B 2. S"],
    ),
  ).toEqual([
    ...withKeys("?", "?", "").slice(0, 2),
    "unread: True (B) or false (S) 1. Mars is \u2026",
    "unread: Jawaban: 1. B 2. S",
  ]);
});

/** platform/staff-interface/questions#Statements that look like keys */
test("numbered letters in the text of a question, or in an explanation, are no keys", () => {
  expect(
    read(
      ...["1. Look at these elements:", "1. C", "2. N", "3. O"],
      ...["Which are gases?", "A. 1 and 2", "B. 2 and 3", "Jawaban: B"],
      ...["Pembahasan: The answer names", "1. N", "2. O"],
      ...["2. C", "A. Carbon", "B. Calcium", "Jawaban: 5 m"],
    ),
  ).toEqual([
    "Look at these elements:\n1. C\n2. N\n3. O\nWhich are gases? | A 1 and 2, B 2 and 3 | B | \u2192 The answer names\n1. N\n2. O",
    "C | A Carbon, B Calcium | ? 5 m",
  ]);
  expect(
    read(
      ...["1. Red?", "A. Venus", "B. Mars"],
      ...["2. What opens a door?", "A. A saw", "B. Kunci", "1. A 2. B"],
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | A",
    "What opens a door? | A A saw, B Kunci | B",
  ]);
  expect(
    read(
      ...["1. Red?", "A. Venus", "B. Mars", "Answer: B"],
      ...["Kunci determinasi", "1 b", "2 a", "Which plant is it?"],
      ...["A. A fern", "B. A moss"],
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B",
    "Kunci determinasi\n1 b\n2 a\nWhich plant is it? | A A fern, B A moss | ?",
  ]);
});

/** platform/staff-interface/questions#Statements answered by their numbers */
test("keys that may be of the statements in the text of a question are of no other question", () => {
  const statements = [
    ...["4. Is it true (B) or false (S)?", "1. Mars is red."],
    "2. Venus is cold.",
  ];
  for (const keys of [["Jawaban: 1. B 2. S"], ["Jawaban:", "1. B", "2. S"]]) {
    expect(read(...WITHOUT_KEYS, ...statements, ...keys)).toEqual([
      ...withKeys("?", "?", "?"),
      "unread: Is it true (B) or false (S)? 1. \u2026",
      "unread: Jawaban: 1. B 2. S",
    ]);
  }
});

/** What is found of `lines`, one of each question that stands there twice. */
const found = (...lines: readonly string[]) =>
  foundOf(blocksOf(lines.join("\n")), {
    language: "en",
    topic: "",
    pictures: {},
    points: "1",
    ownPoints: {},
    rights: {},
    saved: {},
  }).map(({ block }) => told(block));

/** platform/staff-interface/questions#Questions again with their answers */
test("a question that stands twice has the answer, the explanation, and the points that any copy states", () => {
  const asked = ["Which is red?", "A. Venus", "B. Mars"];
  const answered = [...asked, "Answer: B", "Explanation: Rust."];
  const one = ["Which is red? | A Venus, B Mars | B | \u2192 Rust."];
  expect(found(...asked, "", ...answered)).toEqual(one);
  expect(found(...answered, "", ...asked)).toEqual(one);
  expect(found(...answered, "", ...asked, "Answer: A5 B1")).toEqual([
    "Which is red? | A Venus 5, B Mars 1 | B | \u2192 Rust.",
  ]);
});

/** platform/staff-interface/questions#Two answers to one question */
test("a question that stands twice with another answer has none, nor points of an option that differ", () => {
  const asked = ["Which is red?", "A. Venus", "B. Mars"];
  const answeredBy = (...answers: readonly string[]) =>
    found(...answers.flatMap((each) => [...asked, `Answer: ${each}`, ""]));
  expect(answeredBy("B", "A", "B")).toEqual([
    "Which is red? | A Venus, B Mars | ? B / A",
  ]);
  expect(answeredBy("A5 B1", "A5 B2", "A5 B2")).toEqual([
    "Which is red? | A Venus 5, B Mars | ? A 5, B 1 / A 5, B 2",
  ]);
});

test("the points of each option are read from the line of the answer, and from the last cell of a row", () => {
  for (const line of [
    "Jawaban: A5 B4",
    "Jawaban: A=5, B=4",
    "Kunci: a 5 b 4",
    "Kunci jawaban A5 B4",
    "Answer = B 4; A = 5",
  ]) {
    expect(read("Red?", "A. Venus", "B. Mars", line)).toEqual([
      "Red? | A Venus 5, B Mars 4 | ?",
    ]);
  }
  expect(
    read(
      "Soal\tA\tB\tKunci",
      ...["Red?\tVenus\tMars\tA2,5 B0", "Blue?\tVenus\tMars\tB"],
    ),
  ).toEqual([
    "Red? | A Venus 2,5, B Mars 0 | ?",
    "Blue? | A Venus, B Mars | B",
  ]);
});

/** platform/staff-interface/questions#Two different points for an option */
test("points that contradict others, or that are of no option, are named with what is stated", () => {
  const asked = ["Red?", "A. Venus", "B. Mars"];
  expect(read(...asked, "Jawaban: A5 B4 A3")).toEqual([
    "Red? | A Venus, B Mars 4 | ? A5 B4 A3",
  ]);
  expect(read(...asked, "Jawaban: A5 B4", "Kunci: A4 B5")).toEqual([
    "Red? | A Venus, B Mars | ? A5 B4 / A4 B5",
  ]);
  expect(read(...asked, "Jawaban: A5 B4 C3")).toEqual([
    "Red? | A Venus 5, B Mars 4 | ? A5 B4 C3",
  ]);
  expect(read(...asked, "Jawaban: A5 B4", "Kunci: A5 B4")).toEqual([
    "Red? | A Venus 5, B Mars 4 | ?",
  ]);
});

test("an option whose points are left out, or are none a question gives, has none", () => {
  for (const line of ["Answer: B4", "Answer: A5000 B4", "Answer: A0.125 B4"]) {
    expect(read("Red?", "A. Venus", "B. Mars", line)).toEqual([
      "Red? | A Venus, B Mars 4 | ?",
    ]);
  }
  expect(
    read(
      "Who is it?",
      "A. A man",
      "B. The one with the",
      "answer a 5 year old gave",
    ),
  ).toEqual([
    "Who is it? | A A man, B The one with the answer a 5 year old gave | ?",
  ]);
});

test("a text of several lines, with statements counted from 1, is of one question", () => {
  expect(
    read(
      "4. Which of these are true?",
      "1. Mars is red.",
      "2. Venus is cold.",
      "A. 1 alone",
      "B. 2 alone, which many",
      "believe",
      "Answer: A",
      "5. Next?",
      "A. Yes",
      "B. No",
    ),
  ).toEqual([
    "Which of these are true?\n1. Mars is red.\n2. Venus is cold. | A 1 alone, B 2 alone, which many believe | A",
    "Next? | A Yes, B No | ?",
  ]);
});

test("what is no question is named by its first words, and mixes with none beside it", () => {
  expect(
    read(
      "Science, year 7",
      "",
      "1. Explain why Mars is red, in your own words, please.",
      "2. Is Mars red?",
      "A. Yes",
      "B. No",
      "Answer: A",
      "Because its dust holds iron oxide.",
      "3. Is Venus?",
      "A. Yes",
      "B. No",
    ),
  ).toEqual([
    "unread: Science, year 7",
    "unread: Explain why Mars is red, in your own \u2026",
    "Is Mars red? | A Yes, B No | A",
    "unread: Because its dust holds iron oxide.",
    "Is Venus? | A Yes, B No | ?",
  ]);
});

test("a heading of answers that are not read is of no option", () => {
  expect(
    read(
      ...["1. Red?", "A. Venus", "B. Mars", "KUNCI JAWABAN DAN PEMBAHASAN"],
      ...["1. Jawaban: B", "Its dust is rust."],
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | ?",
    "unread: KUNCI JAWABAN DAN PEMBAHASAN 1. Jawaban: B Its \u2026",
  ]);
});

test("a question has 2 to 20 options", () => {
  const withOptions = (count: number) =>
    read(
      "1. Which?",
      ...Array.from("ABCDEFGHIJKLMNOPQRSTU", (letter) => `${letter}. x`).slice(
        0,
        count,
      ),
      "Answer: A",
    );
  const isRead = [1, 2, 20, 21].map(
    (count) => withOptions(count)[0]?.startsWith("Which?") === true,
  );
  expect(isRead).toEqual([false, true, true, false]);
});

/** platform/staff-interface/questions#Explanation before the answer, over two lines */
test("an explanation is read before the line of the answer and after it, however it is headed, up to the next question", () => {
  const RED = "Red? | A Venus, B Mars | B";
  for (const lines of [
    ["Pembahasan: Mars is rusty.", "Jawaban: B"],
    ["Jawaban: B", "Pembahasan: Mars is rusty."],
    ["Jawaban: B", "PEMBAHASAN :", "Mars is rusty."],
    ["Jawaban: B", "Pembahasan", "", "Mars is rusty."],
    ["Jawaban: B", "Pembahasan Mars is rusty."],
    ["Jawaban: B", "Penjelasan jawaban nomor 1: Mars is rusty."],
    ["Answer: B", "Explanation for question 1 \u2013 Mars is rusty."],
    ["Answer: B. Explanation: Mars is rusty."],
    ["Jawaban: B", "Pembahasan. Mars is rusty."],
    ["**Jawaban: B**", "**Pembahasan:** Mars is rusty."],
    ["*Jawaban: B*", "*Pembahasan* : Mars is rusty."],
    ["Pembahasan: Jawaban: B", "Mars is rusty."],
  ]) {
    expect(
      read(
        "1. Red?",
        "A. Venus",
        "B. Mars",
        ...lines,
        "2. Blue?",
        "A. Neptune",
      ),
    ).toEqual([`${RED} | \u2192 Mars is rusty.`, "unread: Blue? A. Neptune"]);
  }
  expect(
    read(
      "1. Red?",
      "A. Venus",
      "B. Mars",
      "Pembahasan: Its dust holds iron oxide,",
      "",
      "as rust does.",
      "Kunci: B",
      "2. Blue?",
      "A. Neptune",
      "B. Mars",
      "Kunci: A",
    ),
  ).toEqual([
    `${RED} | \u2192 Its dust holds iron oxide,\nas rust does.`,
    "Blue? | A Neptune, B Mars | A",
  ]);
});

/** platform/staff-interface/questions#Explanation with steps and letters of its own */
test("an explanation holds lines that begin with a letter or a number, and what it says of the answer", () => {
  expect(
    read(
      "2. Red?",
      "A. Venus",
      "B. Mars",
      "Jawaban: B",
      "Pembahasan:",
      "A. Salah, Venus kuning.",
      "B. Benar.",
      "Jadi langkahnya:",
      "1. Lihat warnanya.",
      "2. Bandingkan:",
      "a. debu",
      "b. gas",
      "3. Pilih.",
      "Jadi jawaban yang tepat: C",
      "3. Which are blue?",
      "1. Mars",
      "2. Neptune",
      "A. 1",
      "B. 2",
      "Jawaban: B",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B | \u2192 A. Salah, Venus kuning.\nB. Benar.\nJadi langkahnya:\n1. Lihat warnanya.\n2. Bandingkan:\na. debu\nb. gas\n3. Pilih.\nJadi jawaban yang tepat: C",
    "Which are blue?\n1. Mars\n2. Neptune | A 1, B 2 | B",
  ]);
});

test("a question after an explanation is found by its options where numbers begin again or are none", () => {
  const question = (...asked: readonly string[]) => [
    ...asked,
    "A. Venus",
    "B. Mars",
    "Jawaban: B",
    "Pembahasan: Mars is rusty.",
  ];
  const told = (asked: string) =>
    `${asked} | A Venus, B Mars | B | \u2192 Mars is rusty.`;
  expect(read(...question("7. Red?"), ...question("1. Rusty?"))).toEqual([
    told("Red?"),
    told("Rusty?"),
  ]);
  expect(read(...question("Red?"), ...question("Rusty?"))).toEqual([
    told("Red?"),
    told("Rusty?"),
  ]);
  expect(
    read(
      ...question("Red?"),
      "",
      ...question("Penjelasan yang tepat:", "Mars?"),
    ),
  ).toEqual([told("Red?"), told("Penjelasan yang tepat:\nMars?")]);
  expect(
    read(
      ...["Red?", "A. Venus", "B. Mars", "Pembahasan:", "", "Mars is rusty."],
      ...["", "Jawaban: B", "", ...question("Rusty?")],
    ),
  ).toEqual([told("Red?"), told("Rusty?")]);
  expect(
    read(...question("Red?"), ...question("Penjelasan yang tepat adalah")),
  ).toEqual([told("Red?"), told("Penjelasan yang tepat adalah")]);
});

test("an explanation that is empty is none, and a question without the line of an answer keeps its own", () => {
  expect(
    read(
      "1. Red?",
      "A. Venus",
      "B. Mars",
      "Jawaban: B",
      "Pembahasan:",
      "2. Rusty?",
      "A. Venus",
      "B. Mars",
      "Pembahasan: Its dust holds iron oxide. [gambar]",
      "3. Explain why.",
      "4. Blue?",
      "A. Neptune",
      "B. a text that gives",
      "penjelasan yang rinci",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B",
    "Rusty? | A Venus, B Mars | ? | \u2192 Its dust holds iron oxide. | picture",
    "unread: Explain why.",
    "Blue? | A Neptune, B a text that gives penjelasan yang rinci | ?",
  ]);
});

/** platform/staff-interface/questions#Essays with a model answer */
test("a question without options is an essay where a model answer or an explanation follows, among others and beneath a heading", () => {
  expect(
    read(
      ...["1. Is it red?", "A. Yes", "B. No", "Answer: A", "Part two"],
      ...["1. Why is Mars red?", "Answer: Its dust holds iron oxide."],
      ...["Explanation: Iron rusts.", "2. Why is it cold?"],
      ...["Jawaban: It is far from the Sun,", "", "and has little air."],
      ...["3. How far is it?", "Explanation: See page 3.", "Answer: Far."],
      ...["4. Is it dry?", "A. Yes", "B. No", "Answer: A", "5. Why?"],
    ),
  ).toEqual([
    "Is it red? | A Yes, B No | A",
    "unread: Part two",
    "Why is Mars red? | essay | Its dust holds iron oxide. | \u2192 Iron rusts.",
    "Why is it cold? | essay | It is far from the Sun,\nand has little air.",
    "How far is it? | essay | Far. | \u2192 See page 3.",
    "Is it dry? | A Yes, B No | A",
    "unread: Why?",
  ]);
  expect(
    read(
      ...["Why is Mars red?", "Pembahasan: Its dust is rust.", ""],
      ...["Why is it cold?", "Jawaban: It is far."],
    ),
  ).toEqual([
    "Why is Mars red? | essay | \u2192 Its dust is rust.",
    "Why is it cold? | essay | It is far.",
  ]);
});

/** platform/staff-interface/questions#Room for an answer */
test("the dots that leave room for an answer are none, and show an essay", () => {
  expect(
    read(
      ...[
        "1. Why is Mars red?",
        "Jawab : ................",
        "\u2026\u2026\u2026\u2026",
      ],
      ...["2. Red?", "A. Venus", "B. Mars", "Jawaban: ____", "Kunci", "2. B"],
      ...["3. A"],
    ),
  ).toEqual([
    "Why is Mars red? | essay",
    "Red? | A Venus, B Mars | B",
    "unread: Kunci 3. A",
  ]);
});

/** platform/staff-interface/questions#Model answer that lists */
test("a model answer holds lines that begin with a number or a letter, up to its explanation or the next question", () => {
  const first = ["1. What is rust of?", "Answer:"];
  const second = ["2. Why is it cold?", "Answer: Far."];
  const COLD = "Why is it cold? | essay | Far.";
  expect(read(...first, "1. Iron", "2. Oxygen", ...second)).toEqual([
    "What is rust of? | essay | 1. Iron\n2. Oxygen",
    COLD,
  ]);
  expect(read(...first, "1. Iron", ...second)).toEqual([
    "What is rust of? | essay | 1. Iron",
    COLD,
  ]);
  const explained = [...first, "1. Iron", "2. Oxygen", "Explanation: Both."];
  const BOTH = "What is rust of? | essay | 1. Iron\n2. Oxygen | \u2192 Both.";
  expect(read(...explained)).toEqual([BOTH]);
  expect(read(...explained, ...second)).toEqual([BOTH, COLD]);
  expect(
    read(
      "5. What is rust of?",
      ...explained.slice(1),
      "6. Why is it cold?",
      "Answer: Far.",
    ),
  ).toEqual([BOTH, COLD]);
  expect(read(...first, "a. Iron", "b. Oxygen", ...second)).toEqual([
    "What is rust of? | essay | a. Iron\nb. Oxygen",
    COLD,
  ]);
  // The number after a list may be the next of the list, or a question.
  expect(
    read(
      ...["2. What is rust of?", "Answer:", "1. Iron", "2. Oxygen"],
      ...["3. Is it red?", "A. Yes", "B. No", "Answer: A"],
      ...["4. Name some.", "Answer:"],
      ...["1. Mars", "2. Venus", "3. Earth", "4. Saturn"],
      ...["5. Which is nearest?", "Explanation: Look up."],
      ...["1. Of these:", "1. Iron", "2. Gold", "which rusts?"],
      ...["Answer: The first."],
    ),
  ).toEqual([
    "What is rust of? | essay | 1. Iron\n2. Oxygen",
    "Is it red? | A Yes, B No | A",
    "Name some. | essay | 1. Mars\n2. Venus\n3. Earth\n4. Saturn",
    "Which is nearest? | essay | \u2192 Look up.",
    "Of these:\n1. Iron\n2. Gold\nwhich rusts? | essay | The first.",
  ]);
});

/** platform/staff-interface/questions#Answer beneath a title */
test("a stated answer is of no title above it, and of no text", () => {
  const [first, second] = [WITHOUT_KEYS.slice(0, 3), WITHOUT_KEYS.slice(3, 6)];
  const answered = withKeys("A", "B", "").slice(0, 2);
  for (const answer of [
    "Jawaban: C",
    "Jawaban C",
    "Jawaban yang benar adalah C",
  ]) {
    // It is of a question that was not copied, or each stands above its own.
    for (const title of [["ULANGAN HARIAN"], ["LATIHAN 1", ""], []]) {
      const found = read(
        ...[...title, answer, ...first, "Jawaban: A"],
        ...[...second, "Jawaban: B"],
      );
      expect(found.slice(-2), answer).toEqual(answered);
      expect(found, answer).toContain(`unread: ${answer}`);
    }
    expect(
      read(answer, "Which is red?", "A. Venus", "B. Mars", "Jawaban: B"),
    ).toEqual([`unread: ${answer}`, "Which is red? | A Venus, B Mars | B"]);
  }
  expect(read("1. Red?", "Jawaban B", "A. Venus", "B. Mars")).toEqual([
    "unread: Jawaban B",
    "Red? | A Venus, B Mars | ?",
  ]);
});

/** platform/staff-interface/questions#Line between the options and the answer */
test("a line between the options of a question and its answer takes no question behind it", () => {
  const asked = ["Red?", "Blue?", "Cold?", "Far?"];
  const lines = (index: number) => [
    `${index + 1}. ${asked[index] ?? ""}`,
    ...["A. Venus", "B. Mars"],
  ];
  const open = asked.map((text) => `${text} | A Venus, B Mars | ?`);
  for (const line of ["SOAL IPA KELAS 7", "(UN 2012)", "Skor: 2"]) {
    expect(
      read(
        ...[...lines(0), "", line, "Jawaban: B", "Pembahasan: Karat."],
        ...[1, 2, 3].flatMap(lines),
      ),
      line,
    ).toEqual([
      open[0],
      `unread: ${line}`,
      "unread: Jawaban: B Karat.",
      ...open.slice(1),
    ]);
  }
});

/** platform/staff-interface/questions#Exercises behind a worked question */
test("an explanation ends at the next question, whether or not that has an answer", () => {
  const options = ["A. Venus", "B. Mars"];
  const exercises = [1, 2].flatMap((at) => [`${at}. Blue ${at}?`, ...options]);
  const open = [1, 2].map((at) => `Blue ${at}? | A Venus, B Mars | ?`);
  const worked = [...options, "Jawaban: B", "Pembahasan: Karat."];
  for (const number of ["", "1. "]) {
    expect(
      read(`${number}Red?`, ...worked, "LATIHAN", ...exercises),
      number,
    ).toEqual(["Red? | A Venus, B Mars | B | \u2192 Karat.\nLATIHAN", ...open]);
  }
  expect(read("1. Red?", ...worked, "4. Far?", ...options)).toEqual([
    "Red? | A Venus, B Mars | B | \u2192 Karat.",
    "Far? | A Venus, B Mars | ?",
  ]);
  // The steps of a line without a number count as far as the questions did.
  const steps = ["Pembahasan:", "1. Bandingkan.", "2. Pilih."];
  expect(
    read(...exercises, "", "SOAL IPA", ...steps, "3. Far?", ...options).at(-1),
  ).toBe("Far? | A Venus, B Mars | ?");
  // Steps stay in the explanation that announces them.
  for (const above of [["Pembahasan:"], ["Pembahasan: Begini:"]]) {
    const judged = ["1. Bandingkan.", "A. salah", "B. benar", "2. Jadi Mars."];
    expect(
      read("1. Red?", ...options, "Jawaban: B", ...above, ...judged),
    ).toHaveLength(1);
  }
});

/** platform/staff-interface/questions#Question that lost its options */
test("a question without options whose answer is a letter is not read, nor is an answer in a list of them", () => {
  expect(
    read(
      ...["1. Red?", "Answer: B", "Explanation: Rust."],
      ...["2. Blue?", "Jawaban: B. Neptune"],
      ...["KUNCI DAN PEMBAHASAN", "1. Jawaban: B", "Its dust is rust."],
      ...["2. Jawaban: B", "Pembahasan: Gas.", "3. C", "Pembahasan: Dry."],
    ),
  ).toEqual([
    "unread: Red? Answer: B Rust.",
    "unread: Blue? Jawaban: B. Neptune",
    "unread: KUNCI DAN PEMBAHASAN 1. Jawaban: B Its dust \u2026",
    "unread: C Dry.",
  ]);
  expect(
    read(
      ...["1. Which rusts?", "1. Iron", "2. Gold", "Answer: 1"],
      ...["2. How many rust?", "Answer: 1"],
    ),
  ).toEqual([
    "unread: Which rusts? 1. Iron 2. Gold 1",
    "How many rust? | essay | 1",
  ]);
});

test("a line before the options that only sounds like the name of an answer is of the text", () => {
  const options = ["A. Venus", "B. Mars"];
  expect(
    read(
      ...["1. Which?", "Jawaban yang benar:", ...options, "Jawaban: B"],
      ...["Pembahasan:", "1. Look up."],
      ...["2. Which?", "Perhatikan kunci determinasi:", "1. a", "2. b"],
      ...options,
    ),
  ).toEqual([
    "Which?\nJawaban yang benar: | A Venus, B Mars | B | \u2192 1. Look up.",
    "Which?\nPerhatikan kunci determinasi:\n1. a\n2. b | A Venus, B Mars | ?",
  ]);
});

test.for<
  readonly [
    what: string,
    lines: readonly string[],
    read: string,
    ...more: readonly string[],
  ]
>([
  [
    "a table in the text of a question is no spreadsheet",
    [
      "1. Which has rings?",
      "Planet\tMass\tMoons\tRings",
      "A. Venus",
      "B. Saturn",
    ],
    "Which has rings?\nPlanet Mass Moons Rings | A Venus, B Saturn | ?",
  ],
  [
    "a heading is known by its explanations where it names the answers in a word of its own",
    ["Question\tA\tB\tSolution\tExplanation", "Red?\tVenus\tMars\tB\tRust."],
    "Red? | A Venus, B Mars | B | \u2192 Rust.",
  ],
  [
    "statements counted from 1 behind an empty line are of their question",
    ["1. Which rust?", "", "1. Iron", "2. Gold", "A. The first", "B. Both"],
    "Which rust?\n1. Iron\n2. Gold | A The first, B Both | ?",
  ],
  [
    "lines that begin with the word of an explanation are of the text before the options",
    [
      "1. Which is best?",
      "Explanation of rust",
      "Explanation of dust",
      "A. One",
      "B. Two",
    ],
    "Which is best?\nExplanation of rust\nExplanation of dust | A One, B Two | ?",
  ],
  [
    "an option of two lines is one of those that show a line before them to be of the text",
    [
      "1. Which?",
      "Jawaban yang benar:",
      "A. Venus,",
      "which is hot",
      "B. Mars",
    ],
    "Which?\nJawaban yang benar: | A Venus, which is hot, B Mars | ?",
  ],
  [
    "a model answer with one lettered line is no question with an option",
    ["1. What is rust of?", "Answer: Iron, such as", "a. a nail"],
    "What is rust of? | essay | Iron, such as\na. a nail",
  ],
  [
    "a model answer of one lettered line, under words that only sound like its name, is no option",
    ["1. What is rust of?", "Jawaban yang benar:", "a. iron"],
    "What is rust of? | essay | a. iron",
  ],
  [
    "a line that counts in an explanation begins no essay while its question has no answer",
    [
      ...["1. Which rusts?", "A. Iron", "B. Gold"],
      ...["Explanation: It takes", "5. days or more.", "Answer: Iron"],
    ],
    "Which rusts? | A Iron, B Gold | ? | \u2192 It takes\n5. days or more.\nAnswer: Iron",
  ],
  [
    "what reads as keys in a model answer is of it",
    ["1. Match them.", "Answer: So:", "1. B 2. A"],
    "Match them. | essay | So:\n1. B 2. A",
  ],
  [
    "keys under a heading follow an explanation",
    [
      ...["1. Red?", "A. Venus", "B. Mars", "Explanation: Rust."],
      ...[
        "2. Blue?",
        "A. Neptune",
        "B. Mars",
        "Explanation: Gas.",
        "Kunci: 1. B 2. A",
      ],
    ],
    "Red? | A Venus, B Mars | B | \u2192 Rust.",
    "Blue? | A Neptune, B Mars | A | \u2192 Gas.",
  ],
  [
    "the key of a question that lost its options is named with the others that are of none",
    ["1. Red?", "Kunci: 1. B 2. A"],
    "unread: Red?",
    "unread: Kunci: 1. B 2. A",
  ],
  [
    "a second answer of a question that lost its options is named",
    ["1. Red?", "Answer: B", "Answer: Far."],
    "unread: Red? Answer: B",
    "unread: Answer: Far.",
  ],
  [
    "the line of the answer without a colon is no heading of keys",
    ["1. Red?", "A. Venus", "B. Mars", "Kunci B", "1. A 2. B"],
    "Red? | A Venus, B Mars | ? B / A",
    "unread: 2. B",
  ],
  [
    "the answer of a question follows an explanation that counts",
    [
      "2. Which rusts?",
      "A. Iron",
      "B. Gold",
      "Explanation:",
      "1. Iron does.",
      "Answer: A",
    ],
    "Which rusts? | A Iron, B Gold | A | \u2192 1. Iron does.",
  ],
  [
    "a question follows the explanation of another where numbers begin again and neither is answered",
    [
      ...["1. Red?", "A. Venus", "B. Mars", "Explanation: Rust."],
      ...["1. Cold?", "A. Io", "B. Mars", "Explanation: Far."],
    ],
    "Red? | A Venus, B Mars | ? | \u2192 Rust.",
    "Cold? | A Io, B Mars | ? | \u2192 Far.",
  ],
  [
    "a second line that names an explanation is of the first",
    [
      "1. Red?",
      "A. Venus",
      "B. Mars",
      "Explanation: Rust.",
      "Explanation: Much of it.",
    ],
    "Red? | A Venus, B Mars | ? | \u2192 Rust.\nExplanation: Much of it.",
  ],
])("%s", ([, lines, ...blocks]) => {
  expect(read(...lines)).toEqual(blocks);
});

/** platform/staff-interface/questions#Passage of counted sentences */
test("a passage whose sentences are counted in several paragraphs is of one question", () => {
  const passage = [
    ...["(1) Cats purr. (2) Cats sleep. (3) Cats leap.", ""],
    ...["(4) Dogs bark. (5) Dogs guard.", ""],
  ];
  const asked = ["Which tells of guarding?", "A. (1)", "B. (5)", "Answer: B"];
  const told =
    "(1) Cats purr. (2) Cats sleep. (3) Cats leap.\n(4) Dogs bark. (5) Dogs guard.\nWhich tells of guarding? | A (1), B (5) | B";
  expect(read("2. Read this:", "", ...passage, ...asked)).toEqual([
    `Read this:\n${told}`,
  ]);
  // The numbers of the questions may go on behind an explanation, or begin anew.
  for (const number of ["4", "1"]) {
    expect(
      read(
        ...["3. Red?", "A. Venus", "B. Mars", "Answer: B"],
        ...["Explanation: Rust.", "", `${number}. Read this:`, ""],
        ...[...passage, ...asked],
      ),
      number,
    ).toEqual([
      "Red? | A Venus, B Mars | B | \u2192 Rust.",
      `Read this:\n${told}`,
    ]);
  }
  expect(
    read(
      ...["3. Red?", "A. Venus", "B. Mars", "Answer: B"],
      ...["Explanation: Rust.", "", "1. Read this:", "", ...passage],
      ...["What do dogs do?", "Answer: They guard."],
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B | \u2192 Rust.",
    expect.stringMatching(/^Read this:\n\(1\)[^]+What do dogs do\?/),
  ]);
});

/** platform/staff-interface/questions#Rows of a spreadsheet */
test("rows of a spreadsheet are each a question", () => {
  expect(
    read(
      "Soal\tA\tB\tC\tD\tKunci",
      "Red?\tVenus\tMars\tJupiter\tSaturn\tB",
      "Nearest?\tEarth\tMercury\tMars\tVenus\tB",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars, C Jupiter, D Saturn | B",
    "Nearest? | A Earth, B Mercury, C Mars, D Venus | B",
  ]);
  const [row] = blocksOf("Soal\tA\tB\tKunci\nRed?\tVenus\tMars\tB");
  expect(row?.kind === "question" && row.question.labels).toBe(
    "capital_letters",
  );
});

test("the letters before the options of a row are of none of them, and one in some alone begins a name", () => {
  expect(
    read(
      "Soal\tA\tB\tC\tKunci",
      "Red?\tA. Venus\tB. Mars\t\tB",
      "Who was it?\tSoekarno\tB. J. Habibie\tMegawati\tB",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B",
    "Who was it? | A Soekarno, B B. J. Habibie, C Megawati | B",
  ]);
});

/** platform/staff-interface/questions#Column of explanations under a heading */
test("a column of explanations is read wherever its heading puts it, and the headings are no question", () => {
  const RED = "Red? | A Venus, B Mars | B | \u2192 Rust.\nMuch of it.";
  const BLUE = "Blue? | A Neptune, B Mars | A";
  const rows = [
    'Red?\tVenus\tMars\tB\t"Rust.\nMuch of it."',
    "Blue?\tNeptune\tMars\tA\t",
  ];
  expect(read("Soal\tA\tB\tKunci\tPembahasan", ...rows)).toEqual([RED, BLUE]);
  expect(
    read(
      "No\tQuestion\tA\tB\tExplanation\tAnswer key",
      '1\tRed?\tVenus\tMars\t"Rust.\nMuch of it."\tB',
      "2\tBlue?\tNeptune\tMars\t\tA",
    ),
  ).toEqual([RED, BLUE]);
});

/** platform/staff-interface/questions#Sheet with a column for the level */
test("the headings of a spreadsheet say what its columns hold, and one that they name otherwise is left out", () => {
  const MARS = "Red? | A Venus, B Mars | B";
  for (const [heads, row] of [
    ["No\tLevel\tSoal\tA\tB\tKunci", "1\tC1\tRed?\tVenus\tMars\tB"],
    ["Butir Soal\tLevel\tOpsi A\tOpsi B\tKey", "Red?\tC1\tVenus\tMars\tB"],
    ["Kunci\tB\tA\tLevel\tSoal", "B\tMars\tVenus\tC1\tRed?"],
  ] as const) {
    expect(read(heads, row), heads).toEqual(["unread: Level", MARS]);
  }
  expect(read("Question\tA\tB\tAnswer", "Red?\tVenus\tMars\t")).toEqual([
    "Red? | A Venus, B Mars | ?",
  ]);
});

test("options that are single letters, or that a heading might name, are options", () => {
  expect(
    read(
      "Soal\tA\tB\tKunci",
      "First unknown?\tx\ty\tA",
      "Which part of a report?\tPembahasan\tKunci\tB",
      "No key?\tKunci\tPembahasan\t",
    ),
  ).toEqual([
    "First unknown? | A x, B y | A",
    "Which part of a report? | A Pembahasan, B Kunci | B",
    "No key? | A Kunci, B Pembahasan | ?",
  ]);
  expect(
    read(
      "Soal\tA\tB\tKunci\tPembahasan",
      "Which part?\tPenutup\tPembahasan\tB\tIt discusses.",
      "Which opens?\tKunci\tPalu\tA\tA key does.",
    ),
  ).toEqual([
    "Which part? | A Penutup, B Pembahasan | B | \u2192 It discusses.",
    "Which opens? | A Kunci, B Palu | A | \u2192 A key does.",
  ]);
});

test("a row has its number, its lines, and its letters, and one with an empty option between others is not guessed at", () => {
  expect(
    read(
      "No\tQuestion\tA\tB\tC\tKey",
      '1\t"He said ""red"".\nWhich?"\tA. Venus\tB. Mars\t\tb',
      "2\tBlue?\tVenus\t\tNeptune\tC",
      "3\tNo key?\tVenus\tMars\tNeptune\t",
    ),
  ).toEqual([
    'He said "red".\nWhich? | A Venus, B Mars | B',
    "unread: 2 Blue? Venus Neptune C",
    "No key? | A Venus, B Mars, C Neptune | ?",
  ]);
});

/** platform/staff-interface/questions#Essay in a spreadsheet */
test("a row without options is an essay with the model answer or the explanation it has", () => {
  expect(
    read(
      "No\tSoal\tA\tB\tKunci\tPembahasan",
      "1\tRed?\tVenus\tMars\tB\tRust.",
      '2\tWhy?\t\t\t"1. Dust\n2. Rust"\t',
      "3\tHow far?\t\t\t\tSee page 3.",
      "4\tWhen?\t\t\t\t",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B | \u2192 Rust.",
    "Why? | essay | 1. Dust\n2. Rust",
    "How far? | essay | \u2192 See page 3.",
    "unread: 4 When?",
  ]);
});

test("the mark of what was left out is of no text, and names its question", () => {
  expect(
    read(
      "1. What is this? [picture]",
      "A. Venus",
      "B. Mars [rumus]",
      "2. And [sic] this?",
      "A. [picture]",
      "B. [picture]",
    ),
  ).toEqual([
    "What is this? | A Venus, B Mars | ? | picture | formula",
    "unread: And [sic] this? [picture] [picture]",
  ]);
});

test("a picture is a text or an option without a word, and one that did not come along leaves none", () => {
  const asked = "1. [picture 4]\nA. [gambar 5]\nB. [Picture 6]\nAnswer: B";
  const isHeld = (...numbers: readonly string[]) =>
    blocksOf(asked, (number) => numbers.includes(number)).map(told);
  expect(isHeld("4", "5", "6")).toEqual([
    "[picture 4] | A [gambar 5], B [Picture 6] | B",
  ]);
  expect(isHeld("4", "5")).toEqual([
    "unread: [picture 4] [gambar 5] [picture] B",
  ]);
  expect(
    blocksOf(asked.replace("A.", "A. Venus").replace("B.", "B. Mars")).map(
      told,
    ),
  ).toEqual(["unread: [picture] Venus [picture] Mars [picture] B"]);
});

/** platform/staff-interface/questions#Lines broken within a paragraph */
test.each(["\r\n", "\r", "\v", "\u2028"])(
  "a line ends where the program that copied it has it end: %j",
  (end) => {
    const lines = ["1. Which is red?", "A. Venus", "B. Mars", "Answer: B"];
    expect(read(lines.join(end))).toEqual([
      "Which is red? | A Venus, B Mars | B",
    ]);
  },
);

test("what no file holds is left out before anything is compared, and the lines of a cell are parted by a space", () => {
  const [question] = foundOf(
    blocksOf("1. Half \ud835 a sign\nA. x\nB. \u0002x\nAnswer: B"),
    {
      language: "en",
      topic: "",
      pictures: {},
      points: "1",
      ownPoints: {},
      rights: {},
      saved: {},
    },
  ).map((each) => each.question);
  expect(question && twinsOf(question, String)).toEqual([
    { name: "B", twin: "A" },
  ]);
  expect(question && questionOf(question, {}, "en").text).toBe(
    "<p>Half \ufffd a sign</p>",
  );
  const [cells] = blocksOf(
    'Soal\tA\tB\tKunci\nWhich is red?\t"Venus\n(hot)"\tMars\tB\n',
  );
  expect(
    cells?.kind === "question" && questionOf(cells.question, {}, "en"),
  ).toMatchObject({ options: [{ text: "Venus (hot)" }, { text: "Mars" }] });
});

test("the last line that says something names the options, and a picture beneath it stands before them", () => {
  const markup = askedOf(
    {
      text: "Look.\nWhich is it?\n[picture 1]",
      options: [
        { id: "A", text: "Venus" },
        { id: "B", text: "Mars" },
      ],
      labels: "capital_letters",
      right: ["B"],
    },
    { "1": { alt: "Mars", file: "mars.png" } },
  );
  expect(markup).toMatch(/^<p>Look\.<\/p><qti-choice-interaction /);
  expect(markup).toMatch(/<qti-prompt><p>Which is it\?/);
});

test("what a paste brings that XML does not hold is no part of a question", () => {
  const plain = {
    text: "Is a[b[1]]>2\u0002?",
    options: [
      { id: "A", text: "Yes\u000b" },
      { id: "B", text: "No" },
    ],
    labels: "capital_letters",
    right: ["A"],
  } as const;
  expect(questionOf(plain, {}, "en")).toMatchObject({
    text: "<p>Is a[b[1]]&gt;2?</p>",
    options: [
      { id: "A", text: "Yes" },
      { id: "B", text: "No" },
    ],
  });
});

describe("a text whose lines a pattern could try in many ways", () => {
  // Read once over, the slowest takes 1 s. A pattern that tries every way
  // takes 16 s and more, longer than a test may.
  const many = 200_000;
  const asked = "1. Red?\nA. Venus\nB. Mars\n";
  test.for([
    `Red${" ".repeat(many)}?`,
    `${asked}Jawaban${" ".repeat(many)}x`,
    `${asked}Jawaban: ${"a1".repeat(many)}x`,
    `${asked}Pembahasan${" soal 1".repeat(many)}`,
    `${asked}Jawaban: B\nPembahasan:\n${"3. x\n".repeat(many)}`,
    `Red?\nA. Venus\nB. Mars\nJawaban: B\nPembahasan:\n${"x\nA. y\n".repeat(many)}`,
    `Red?\t${'""'.repeat(many)}x\tMars\tB`,
    `${asked}Kunci: ${"1 a ".repeat(many)}x`,
    `${asked}Kunci: 1. a${" ".repeat(many)}x`,
    `${asked}${"Kunci\n".repeat(many)}`,
    `${asked}${"Kunci\n1. a\n".repeat(many)}`,
    `${asked}${"1. a\n".repeat(many)}`,
    "1. Io\n2. Mars\nKunci: 1. A 2. B\n".repeat(many),
    `1. Why?\nJawaban:\n${"2. x\n".repeat(many)}Pembahasan: y`,
    `Why?\n${"Jawaban:\nx\n".repeat(many)}`,
    `**${"a*".repeat(many)}`,
    `${"B. PG\n".repeat(many / 10)}${asked.repeat(many / 10)}Matching\n1. x\n2. y\nKunci\n1. A`,
  ])("is read at once (%#)", (text) => {
    blocksOf(text);
  });
});

/** platform/staff-interface/questions#Messages of a chat */
test("who sent a message of a chat and when is of no question, if the text begins with it", () => {
  const first = ["1. Red?", "A. Venus", "B. Mars", "Jawaban: B"];
  const second = ["2. Blue?", "A. Neptune", "B. Mars", "Jawaban: A"];
  const asked = ["Red? | A Venus, B Mars | B", "Blue? | A Neptune, B Mars | A"];
  for (const sent of [
    "[19.10, 2/1/2027] Ibu Sari: ",
    "[7:10\u202fPM, 1/2/2027] +62 812-3456: ",
    "[19:10, 2027-01-02] Sari (IPA): ",
  ]) {
    const [one = "", ...others] = first;
    const [two = "", ...rest] = second;
    expect(read(sent + one, ...others, sent + two, ...rest)).toEqual(asked);
    expect(read(...[...first, ...second].map((line) => sent + line))).toEqual(
      asked,
    );
  }
  const quoted = "[19.10, 2/1/2027] Sari: Mars is red.";
  expect(read("1. Who wrote this?", quoted, "A. Sari", "B. Budi")).toEqual([
    `Who wrote this?\n${quoted} | A Sari, B Budi | ?`,
  ]);
});
