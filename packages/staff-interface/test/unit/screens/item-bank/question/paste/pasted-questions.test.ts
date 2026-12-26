/** What is read of questions pasted from a document or a spreadsheet. */
import { describe, expect, test } from "vitest";

import { pastedFrom } from "../../../../../../src/screens/item-bank/question/paste/clipboard.ts";
import {
  foundOf,
  twinsOf,
} from "../../../../../../src/screens/item-bank/question/paste/found.tsx";
import {
  askedOf,
  questionOf,
} from "../../../../../../src/screens/item-bank/question/paste/plain-question.ts";
import {
  type Block,
  blocksOf,
} from "../../../../../../src/screens/item-bank/question/paste/reading.ts";

/**
 * `block` in one line: its text, its options, with their points where it has
 * those, the right one, or a question mark and what was stated in its place;
 * or that it is an essay, and its guide; its explanation after a \u2192, and
 * what is lost.
 */
function told(block: Block): string {
  if (block.kind === "unread") {
    return `unread: ${block.start}`;
  }
  const { text, options, right, guide, explanation } = block.question;
  const answered = [
    options
      .map(({ id, text: option, points }) =>
        [id, option, ...(points === undefined ? [] : [points])].join(" "),
      )
      .join(", "),
    right.join(" ") || ["?", block.unclear].join(" ").trim(),
  ];
  return [
    text,
    ...(options.length > 0 ? answered : ["essay"]),
    ...(guide === undefined ? [] : [guide]),
    ...(explanation === undefined ? [] : [`\u2192 ${explanation}`]),
    ...block.leftOut,
  ].join(" | ");
}

const read = (...lines: readonly string[]) =>
  blocksOf(lines.join("\n")).map(told);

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

test("options that a document puts on one line, and tabs after its numbers, are read", () => {
  expect(
    read(
      "1.\tWhich planet is red?",
      "A.\tVenus\tC. Jupiter",
      "Jawaban: A",
      "2.\tWhich is blue?",
      "A. Mars\tB. Neptune   C. Venus",
      "Jawaban B",
    ),
  ).toEqual([
    "unread: Which planet is red? Venus C. Jupiter",
    "Which is blue? | A Mars, B Neptune, C Venus | B",
  ]);
});

/** platform/staff-interface/questions#Answer in a short word or in a sentence */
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
    ["Jawab: Mars", "? Mars"],
    ["Answer:", "?"],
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

const IRON = ["Which hold iron?", "A. Mars", "B. Gold", "C. Rust", "D. Lead"];

/** platform/staff-interface/questions#Answer that names two letters */
test("letters that an answer joins are right together, and what it says behind them explains", () => {
  const asked = "Which hold iron? | A Mars, B Gold, C Rust, D Lead";
  for (const line of [
    ...["Answer: A and C", "Answer: A, C", "Answers: C & A", "Key: A + C."],
    ...["Jawaban: c; a", "Jawaban A dan C", "Kunci: (A), (C)"],
    "Kunci: A dan C, A",
    "The right answers are A and C",
    "Jawaban yang benar adalah A, C",
    "Answer: A. Mars, C. Rust",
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
    ...["A. Mars, C. Vesta", "A, E", "A, B, atau C"],
  ]) {
    expect(read(...IRON, `Answer: ${stated}`)).toEqual([
      `Which hold iron? | A Mars, B Gold, C Rust, D Lead | ? ${stated}`,
    ]);
  }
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
    "Who is it? | A The one who gave the answer in part of a test, B A man Key terms: planet | ?",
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
      "unread: Blue? Mars",
    ]);
  }
  expect(
    read(
      ...["1. Red?", "A. Venus", "B. Mars", "Jawaban: B. It rusts."],
      ...["Pembahasan:", "As iron does."],
    ),
  ).toEqual(["Red? | A Venus, B Mars | B | \u2192 It rusts.\nAs iron does."]);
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

/** platform/staff-interface/questions#Keys at the end of a document */
test("keys that stand together after the questions are the answers of those with their numbers, however they are written", () => {
  for (const keys of [
    ["Kunci: 1. B 2. A 3. A"],
    ["Kunci jawaban", "1. B", "2. A", "3. A"],
    ["", "KUNCI JAWABAN TRYOUT SKD PAKET 2", "", "3-A, 1-B, 2-A"],
    ["Answers:", "1) B  2) A  3) A"],
    ["No\tKunci", "1\tB", "2\tA", "3\tA [table]"],
    ["1. B 2. A", "3. A"],
    ["Kunci Jawaban", "Kelas XII", "1 (b); 2 (a); 3 (a)"],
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
test("a key whose number no question has, or two have, is named and is no answer", () => {
  expect(read(...WITHOUT_KEYS, "Kunci: 1. B 2. A 4. A")).toEqual([
    ...withKeys("B", "A", "?"),
    "unread: Kunci: 4. A",
  ]);
  expect(
    read(...WITHOUT_KEYS, ...WITHOUT_KEYS.slice(0, 3), "Kunci: 1. B 2. A"),
  ).toEqual([
    ...withKeys("?", "A", "?"),
    "Red? | A Venus, B Mars | ?",
    "unread: Kunci: 1. B",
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

/** What is found of `lines`, one of each question that stands there twice. */
const found = (...lines: readonly string[]) =>
  foundOf(blocksOf(lines.join("\n")), {
    language: "en",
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
    "Which is red? | A Venus 5, B Mars | ?",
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
  expect(read("Red?\tVenus\tMars\tA2,5 B0", "Blue?\tVenus\tMars\tB")).toEqual([
    "Red? | A Venus 2,5, B Mars 0 | ?",
    "Blue? | A Venus, B Mars | B",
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
      "Because its dust is iron oxide.",
      "3. Is Venus?",
      "A. Yes",
      "B. No",
    ),
  ).toEqual([
    "unread: Science, year 7",
    "unread: Explain why Mars is red, in your own",
    "Is Mars red? | A Yes, B No | A",
    "unread: Because its dust is iron oxide.",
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
    "unread: KUNCI JAWABAN DAN PEMBAHASAN 1. Jawaban: B Its",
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
    ).toEqual([`${RED} | \u2192 Mars is rusty.`, "unread: Blue? Neptune"]);
  }
  expect(
    read(
      "1. Red?",
      "A. Venus",
      "B. Mars",
      "Pembahasan: Its dust is iron oxide,",
      "",
      "as rust is.",
      "Kunci: B",
      "2. Blue?",
      "A. Neptune",
      "B. Mars",
      "Kunci: A",
    ),
  ).toEqual([
    `${RED} | \u2192 Its dust is iron oxide,\nas rust is.`,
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
      "Pembahasan: Its dust is iron oxide. [gambar]",
      "3. Explain why.",
      "4. Blue?",
      "A. Neptune",
      "B. a text that gives",
      "penjelasan yang rinci",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars | B",
    "Rusty? | A Venus, B Mars | ? | \u2192 Its dust is iron oxide. | picture",
    "unread: Explain why.",
    "Blue? | A Neptune, B a text that gives penjelasan yang rinci | ?",
  ]);
});

/** platform/staff-interface/questions#Essays with a model answer */
test("a question without options is an essay where a model answer or an explanation follows, among others and beneath a heading", () => {
  expect(
    read(
      ...["1. Is it red?", "A. Yes", "B. No", "Answer: A", "Part two"],
      ...["1. Why is Mars red?", "Answer: Its dust is iron oxide."],
      ...["Explanation: Iron rusts.", "2. Why is it cold?"],
      ...["Jawaban: It is far from the Sun,", "", "and has little air."],
      ...["3. How far is it?", "Explanation: See page 3.", "Answer: Far."],
      ...["4. Is it dry?", "A. Yes", "B. No", "Answer: A", "5. Why?"],
    ),
  ).toEqual([
    "Is it red? | A Yes, B No | A",
    "unread: Part two",
    "Why is Mars red? | essay | Its dust is iron oxide. | \u2192 Iron rusts.",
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
    "unread: Red?",
    "unread: Blue?",
    "unread: KUNCI DAN PEMBAHASAN 1. Jawaban: B Its dust",
    "unread: C",
  ]);
  expect(
    read(
      ...["1. Which rusts?", "1. Iron", "2. Gold", "Answer: 1"],
      ...["2. How many rust?", "Answer: 1"],
    ),
  ).toEqual([
    "unread: Which rusts? 1. Iron 2. Gold",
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
    "a heading over answers that are not filled in is named, as a question that ends in its last word would be",
    ["Question\tA\tB\tAnswer", "Red?\tVenus\tMars\t"],
    "unread: Question A B Answer",
    "Red? | A Venus, B Mars | ?",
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
    "unread: Red?",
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

/** platform/staff-interface/questions#Rows of a spreadsheet */
test("rows of a spreadsheet are each a question", () => {
  expect(
    read(
      "Red?\tVenus\tMars\tJupiter\tSaturn\tB",
      "Nearest?\tEarth\tMercury\tMars\tVenus\tB",
    ),
  ).toEqual([
    "Red? | A Venus, B Mars, C Jupiter, D Saturn | B",
    "Nearest? | A Earth, B Mercury, C Mars, D Venus | B",
  ]);
  const [row] = blocksOf("Red?\tVenus\tMars\tB");
  expect(row?.kind === "question" && row.question.labels).toBe(
    "capital_letters",
  );
});

/** platform/staff-interface/questions#Column of explanations under a heading */
test("a column of explanations is read with a heading or without one, wherever that puts it, and the heading is no question", () => {
  const RED = "Red? | A Venus, B Mars | B | \u2192 Rust.\nMuch of it.";
  const BLUE = "Blue? | A Neptune, B Mars | A";
  const rows = [
    'Red?\tVenus\tMars\tB\t"Rust.\nMuch of it."',
    "Blue?\tNeptune\tMars\tA\t",
  ];
  expect(read(...rows)).toEqual([RED, BLUE]);
  expect(read(rows[0] ?? "")).toEqual([RED]);
  expect(read("Soal\tA\tB\tKunci\tPembahasan", ...rows)).toEqual([RED, BLUE]);
  expect(
    read(
      "No\tQuestion\tA\tB\tExplanation\tAnswer key",
      '1\tRed?\tVenus\tMars\t"Rust.\nMuch of it."\tB',
      "2\tBlue?\tNeptune\tMars\t\tA",
    ),
  ).toEqual([RED, BLUE]);
});

test("options that are single letters, or that a heading might name, are options", () => {
  expect(
    read(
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
    "unread: Blue? Venus Neptune",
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
    "unread: When?",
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

/** The marks of the interface in English. */
const MARKS = {
  picture: "[picture]",
  formula: "[formula]",
  table: "[table]",
};

/** What is pasted as `text`, copied beside `html` and `rtf`. */
function pasted(text: string, html: string, rtf = "", first = 1) {
  const data = new DataTransfer();
  data.setData("text/plain", text);
  data.setData("text/html", html);
  data.setData("text/rtf", rtf);
  return pastedFrom(data, MARKS, first);
}

/** Three questions as Word copies them, the numbers of its lists text. */
const WORD = {
  text: [
    "1.\tWhich planet is red?",
    "A.\tVenus",
    "B.\tMars",
    "Answer: B",
    "2.\tWhich is this?",
    "A.\tEarth",
    "B.\tMars",
    "Answer: A",
    "3.\tWhat is it worth?",
    "A.\t1",
    "B.\t2",
  ].join("\r\n"),
  html: (inSecond: string, inThird = "", between = "") => `<html><head>
<style><!-- p.MsoNormal {margin:0} --></style></head><body><!--StartFragment-->
<p><![if !supportLists]><span>1.<span>&nbsp;&nbsp;</span></span><![endif]>Which planet is <b>red</b>?</p>
<p><![if !supportLists]>A.<![endif]>Venus</p><p>B. Mars</p><p>Answer: B</p>${between}
<p>2. Which is this?</p>${inSecond}<p>A. Earth</p><p>B. Mars</p><p>Answer: A</p>
<p>3. What is it ${inThird}worth?</p><p>A. 1</p><p>B. 2</p><!--EndFragment--></body></html>`,
};

const PICTURE = `<p><!--[if gte vml 1]><v:shape><v:imagedata src="file:///a.png"/></v:shape><![endif]--><![if !vml]><img src="file:///a.png"><![endif]></p>`;

/** A red and a blue picture of one pixel each, in base 64. */
const RED =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR42mM4oSECAALAAQU6AZO3AAAAAElFTkSuQmCC";
const BLUE =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR42mMQ0TgBAAFYAQU6H8+JAAAAAElFTkSuQmCC";

/** The HTML of the picture `data`, held in its address. */
const held = (data: string, alt = "") =>
  `<img src="data:image/png;base64,${data}" alt="${alt}">`;

/** What `pictures` hold, in base 64. */
async function heldBy(pictures: ReturnType<typeof pasted>["pictures"]) {
  return Promise.all(
    pictures.map(async ({ file }) =>
      btoa(String.fromCharCode(...new Uint8Array(await file.arrayBuffer()))),
    ),
  );
}

/**
 * platform/staff-interface/questions#Picture between a question and its options
 * platform/staff-interface/questions#Options that are pictures
 */
test.for([
  [
    "on a line of its own between a question and its options",
    "1.\tWhich is this? / # / A.\tVenus / B.\tMars",
    "1.\tWhich is this? / [picture 1] / A.\tVenus / B.\tMars",
  ],
  [
    "among the words of a line",
    "1. Is # the sign of Mars? / A. # Yes / B. No #",
    "1. Is [picture 1] the sign of Mars? / A. [picture 2] Yes / B. No [picture 3]",
  ],
  [
    "behind the letter of an option that has no words",
    "1. Which is Mars? / # / A. # / B. # / Answer: B",
    "1. Which is Mars? / [picture 1] / A. [picture 2] / B. [picture 3] / Answer: B",
  ],
  [
    "in the question whose number it stands above",
    "1. Red? / A. Venus / B. Mars / Answer: B / # / 2. Which? / A. Venus / B. Mars / # / 3. And this?",
    "1. Red? / A. Venus / B. Mars / Answer: B /  / 2. [picture 1] / Which? / A. Venus / B. Mars /  / 3. [picture 2] / And this?",
  ],
  [
    "in the explanation it stands behind",
    "1. Red? / A. Venus / B. Mars / Answer: B / Explanation: Rust. / # / 2. Blue?",
    "1. Red? / A. Venus / B. Mars / Answer: B / Explanation: Rust. / [picture 1] / 2. Blue?",
  ],
] as const)("a picture stands %s", ([, document, marked]) => {
  const lines = document.split(" / ");
  const text = lines.map((line) => line.replaceAll(/ ?#/g, "")).join("\r\n");
  const html = lines.map((line) => `<p>${line.replaceAll("#", held(RED))}</p>`);
  expect(pasted(text, html.join("\n")).text.split("\n").join(" / ")).toBe(
    marked,
  );
});

test("a picture in a spreadsheet stays in its cell", () => {
  const cells = ["Which is this? #", "A. # Venus", "B. Mars", "#", "B"];
  expect(
    pasted(
      cells.map((cell) => cell.replaceAll(/# ?/g, "").trim()).join("\t"),
      `<table><tr>${cells.map((cell) => `<td>${cell.replaceAll("#", held(RED))}</td>`).join("")}</tr></table>`,
    ).text,
  ).toBe(
    "Which is this? [picture 1]\tA. [picture 2] Venus\tB. Mars [picture 3]\t\tB",
  );
});

test("a picture is a text or an option without a word, and one that did not come along leaves none", () => {
  const asked = "1. [picture 4]\nA. [gambar 5]\nB. [Picture 6]\nAnswer: B";
  const isHeld = (...numbers: readonly string[]) =>
    blocksOf(asked, (number) => numbers.includes(number)).map(told);
  expect(isHeld("4", "5", "6")).toEqual([
    "[picture 4] | A [gambar 5], B [Picture 6] | B",
  ]);
  expect(isHeld("4", "5")).toEqual([
    "unread: [picture 4] [gambar 5] [picture]",
  ]);
  expect(
    blocksOf(asked.replace("A.", "A. Venus").replace("B.", "B. Mars")).map(
      told,
    ),
  ).toEqual(["unread: [picture] Venus [picture] Mars [picture]"]);
});

/** The pictures `data` as Word has them in RTF, each with a copy for old programs. */
const inRtf = (...data: readonly string[]) =>
  `{\\rtf1\\ansi{\\*\\listtable{\\*\\listpicture{\\*\\shppict{\\pict\\pngblip 00}}}}\\pard 1. Which?${data
    .map((each) => {
      const digits = Array.from(atob(each), (byte) =>
        (byte.codePointAt(0) ?? 0).toString(16).padStart(2, "0"),
      ).join("");
      return `{\\*\\shppict{\\pict{\\*\\picprop{\\sp{\\sn pibName}{\\sv a\\}.png}}}\\picw26\\pich26\\pngblip\\bliptag-12{\\*\\blipuid 89ab}${digits.replaceAll(/.{128}/g, "$&\r\n")}}}{\\nonshppict{\\pict\\wmetafile8 0100}}`;
    })
    .join("\\par ")}}`;

/** What Word has in its HTML for a picture, or for a shape it draws. */
const byWord = (drawn: "imagedata" | "oval", alt = "") =>
  `<p><!--[if gte vml 1]><v:shape><v:${drawn} src="file:///a.png"/></v:shape><![endif]--><![if !vml]><img src="file:///a.png" alt="${alt}"><![endif]></p>`;

/** platform/staff-interface/questions#Picture between a question and its options */
test("the bytes of a picture come from the HTML, or from the RTF beside it where that has each of them", async () => {
  const text = "1. Which?\nA. Venus\nB. Mars";
  const html = `<p>1. Which?</p>${byWord("imagedata", "A red\n dot")}${byWord("oval")}${byWord("imagedata", "a.png")}<p>A. Venus</p>`;
  const { text: marked, pictures } = pasted(text, html, inRtf(RED, BLUE), 7);
  expect(marked).toBe(
    "1. Which?\n[picture 7]\n[picture]\n[picture 8]\nA. Venus\nB. Mars",
  );
  expect(pictures).toMatchObject([
    { number: 7, alt: "A red dot", file: { type: "image/png" } },
    { number: 8, alt: null, file: { type: "image/png" } },
  ]);
  expect(await heldBy(pictures)).toEqual([RED, BLUE]);

  const fewer = pasted(text, html + held(BLUE, "Neptune"), inRtf(RED));
  expect(await heldBy(fewer.pictures)).toEqual([BLUE]);
  expect(fewer.pictures).toMatchObject([{ alt: "Neptune" }]);
  for (const unread of [
    `<img src="https://pictures.example/a.png">`,
    `<img src="blob:https://pictures.example/1">`,
    `<img src="data:image/gif;base64,R0lGODlhAQABAAAAACw=">`,
    `<img src="data:image/png;base64,%">`,
  ]) {
    expect(pasted(text, `<p>1. Which?</p>${unread}`, inRtf(RED, RED))).toEqual({
      text: "1. Which?\n[picture]\nA. Venus\nB. Mars",
      pictures: [],
    });
  }
});

/** platform/staff-interface/questions#Picture that cannot be read */
test("a picture between a question and its options is named beside that question, and one after an answer beside the next", () => {
  for (const html of [WORD.html(PICTURE), WORD.html("", "", PICTURE)]) {
    const blocks = blocksOf(pasted(WORD.text, html).text);
    expect(blocks.map((block) => told(block))).toEqual([
      "Which planet is red? | A Venus, B Mars | B",
      "Which is this? | A Earth, B Mars | A | picture",
      "What is it worth? | A 1, B 2 | ?",
    ]);
  }
});

/** platform/staff-interface/questions#Formula of a word processor */
/** A formula as Word copies it, with the picture that it shows of it. */
const FORMULA = `<!--[if gte msEquation 12]><m:oMath><m:r>x</m:r></m:oMath><![endif]--><![if !msEquation]><span><![if !vml]><img src="file:///b.png"><![endif]></span><![endif]>`;

test("a formula that arrives as no text is named beside its question, and not as the picture Word shows of it", () => {
  for (const html of [FORMULA, "<math><mfrac><mn></mn></mfrac></math>"]) {
    expect(
      blocksOf(pasted(WORD.text, WORD.html("", html)).text).map(told),
    ).toEqual([
      "Which planet is red? | A Venus, B Mars | B",
      "Which is this? | A Earth, B Mars | A",
      "What is it worth? | A 1, B 2 | ? | formula",
    ]);
  }
});

test("an option that is a formula in the HTML is not taken for the same number in the explanation, whose picture stays there", () => {
  const { text } = pasted(
    "1. How many?\nA. 12\nB. 13\nAnswer: A\nExplanation: There are 12.",
    `<p>1. How many?</p><p>A. ${FORMULA}</p><p>B. 13</p><p>Answer: A</p><p>Explanation: ${held(RED)} There are 12.</p>`,
  );
  expect(text.split("\n").at(-1)).toBe(
    "Explanation: [picture 1] There are 12.",
  );
});

test("a table is named beside its question, and neither the cells of a spreadsheet nor options or an explanation set out in a table are one", () => {
  const table = (...cells: readonly string[]) =>
    `<table><tr>${cells.map((cell) => `<td>${cell}</td>`).join("")}</tr></table>`;
  const rows = "Red?\tVenus\tMars\tB";
  expect(pasted(rows, table("Red?", "Venus", "Mars", "B")).text).toBe(rows);
  const options = "1. Red?\nA. Venus\tB. Mars";
  expect(
    pasted(options, `<p>1. Red?</p>${table("A. Venus", "B. Mars")}`).text,
  ).toBe(options);
  expect(
    pasted(
      "1. Which mass is this?\nMars\t0.642\nA. Venus\nB. Mars",
      `<ol><li>Which mass is this?</li></ol>${table("Mars", "0.642")}<p>A. Venus</p><p>B. Mars</p>`,
    ).text,
  ).toBe("1. Which mass is this?\nMars\t0.642 [table]\nA. Venus\nB. Mars");
  const explained = "1. Red?\nA. Venus\nB. Mars\nPembahasan: Rust.\tKunci";
  const red = "<p>1. Red?</p><p>A. Venus</p><p>B. Mars</p>";
  expect(
    pasted(explained, red + table("Pembahasan: Rust.", "Kunci")).text,
  ).toBe(explained);
  const headed = "1. Red?\nIstilah\tPenjelasan\nA. Venus\nB. Mars";
  expect(
    pasted(
      headed,
      `<p>1. Red?</p>${table("Istilah", "Penjelasan")}<p>A. Venus</p>`,
    ).text,
  ).toContain("Penjelasan [table]");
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
      pictures: {},
      points: "1",
      ownPoints: {},
      rights: {},
      saved: {},
    },
  ).map((each) => each.question);
  expect(question && twinsOf(question)).toEqual([{ id: "B", twin: "A" }]);
  expect(question && questionOf(question, {}, "en").text).toBe(
    "<p>Half \ufffd a sign</p>",
  );
  const [cells] = blocksOf('Which is red?\t"Venus\n(hot)"\tMars\tB\n');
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
      { id: "C", text: "\u0002" },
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
    `${asked}${"Kunci\n1. a\n".repeat(many)}`,
    `${asked}${"1. a\n".repeat(many)}`,
    `1. Why?\nJawaban:\n${"2. x\n".repeat(many)}Pembahasan: y`,
    `Why?\n${"Jawaban:\nx\n".repeat(many)}`,
    `**${"a*".repeat(many)}`,
  ])("is read at once (%#)", (text) => {
    blocksOf(text);
  });
});
