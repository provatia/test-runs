/** How the options of pasted questions may be set out. */
import { describe, expect, test } from "vitest";

import { read } from "./told.ts";

/** The question that most of these texts ask, as it is told. */
const RED = "Which is red? | A Venus, B Mars, C Jupiter, D Saturn";

/** platform/staff-interface/questions#Options in columns */
/** platform/staff-interface/questions#Options behind the question */
test("options stand on one line, on two, or in columns, with tabs, spaces, or one space between them", () => {
  for (const lines of [
    ["1. Which is red?", "A. Venus\tC. Jupiter", "B. Mars\tD. Saturn"],
    ["1. Which is red?", "A. Venus   C. Jupiter", "B. Mars   D. Saturn"],
    ["1. Which is red?", "A. Venus C. Jupiter", "B. Mars D. Saturn"],
    ["1. Which is red?", "A. Venus\tB. Mars", "C. Jupiter\tD. Saturn"],
    ["1. Which is red?", "A. Venus B. Mars C. Jupiter D. Saturn"],
    ["1. Which is red?", "A. Venus\tC. Jupiter\tB. Mars\tD. Saturn"],
    ["1. Which is red?", "A. Venus, B. Mars, C. Jupiter, D. Saturn"],
    ["1. Which is red? A. Venus B. Mars C. Jupiter D. Saturn"],
    ["1. Which is red?\tA. Venus", "B. Mars", "C. Jupiter", "D. Saturn"],
  ]) {
    expect(read(...lines, "Answer: D")).toEqual([`${RED} | D`]);
  }
  expect(
    read(
      "1. Which is red?",
      "a) Venus\tc) Jupiter\te) Pluto",
      "b) Mars\td) Io",
    ),
  ).toEqual(["Which is red? | A Venus, B Mars, C Jupiter, D Io, E Pluto | ?"]);
});

test("options go on wherever a line is broken off, also behind a letter", () => {
  expect(
    read(
      ...[
        "1. Which is red? (A) Venus (B)",
        "Mars, which rusts (C) Jupiter, the",
      ],
      ...["largest (D) Saturn", "Answer: B", "2. Which is cold?", "A. Venus"],
      ...[
        "D. Jupiter",
        "B. Mars C. Io",
        "3. Which is hot? A. Venus B.",
        "Mars",
      ],
    ),
  ).toEqual([
    "Which is red? | A Venus, B Mars, which rusts, C Jupiter, the largest, D Saturn | B",
    "Which is cold? | A Venus, B Mars, C Io, D Jupiter | ?",
    "Which is hot? | A Venus, B Mars | ?",
  ]);
  // Those of the next question are its own.
  expect(
    read(
      ...["Which is red?", "a) Venus b) Mars", ""],
      ...["Which is cold? a) Venus b) Mars c) Pluto"],
    ),
  ).toEqual([
    "Which is red? | A Venus, B Mars | ?",
    "Which is cold? | A Venus, B Mars, C Pluto | ?",
  ]);
});

test("letters behind what asks for them are options, and those amid other words may be of a sentence", () => {
  expect(
    read(
      ...["1. Is it red? A. Yes B. No", "2. Compare a. rust and b. gold"],
      ...["3. Which of (a) rust, (b) gold and (c) lead is red?", "a. rust"],
      ...["b. gold", "4. Who was it? A. Gen. A. Yani B. M. Hatta"],
      "5. It is by: a. A. Navis b. B. Rahardjo c. C. Noer",
    ),
  ).toEqual([
    "Is it red? | A Yes, B No | ?",
    "unread: Compare a. rust and b. gold",
    "Which of (a) rust, (b) gold and (c) lead is red? | A rust, B gold | ?",
    "Who was it? | A Gen. A. Yani, B M. Hatta | ?",
    "It is by: | A A. Navis, B B. Rahardjo, C C. Noer | ?",
  ]);
});

/** platform/staff-interface/questions#Initial within an option */
test("a letter with a full stop within the words of an option is of these words", () => {
  const asked = "1. Which is it?";
  for (const options of [
    ["bacteria E. coli", "a virus", "yeast", "a worm"],
    ["Budi Darma", "Ahmad Tohari", "Pramoedya", "Prof. E. S. Suryadi"],
    ["Gen. A. Yani", "M. Hatta", "Gen. A. H. Nasution"],
    ["yeast", "Gen. D. I. Panjaitan", "Prof. E. S. Suryadi"],
  ]) {
    const letters = options.map((words, at) => ["ABCD".charAt(at), words]);
    const told = letters.map((each) => each.join(" ")).join(", ");
    for (const between of ["\n", "\t", "   "]) {
      expect(
        read(
          asked,
          ...letters
            .map((each) => each.join(". "))
            .join(between)
            .split("\n"),
          "Answer: B",
        ),
      ).toEqual([`Which is it? | ${told} | B`]);
    }
  }
});

/** platform/staff-interface/questions#Letter that ends an option beside another */
test("a letter that ends the words of an option is of these where another option stands beside it", () => {
  expect(
    read(
      ...["1. Which is it?", "A. Vitamin A.\tC. Vitamin C."],
      ...["B. Vitamin B.\tD. Vitamin E.", "2. Which of (a) to (d) are red?"],
      ...["A. (a) and (b)\tC. (b) and (c)", "B. (a) and (c)\tD. (c) and (d)"],
      ...["3. Which of (a) and (b) is red?", "(A) only (a) (B) only (b)"],
    ),
  ).toEqual([
    "Which is it? | A Vitamin A., B Vitamin B., C Vitamin C., D Vitamin E. | ?",
    "Which of (a) to (d) are red? | A (a) and (b), B (a) and (c), C (b) and (c), D (c) and (d) | ?",
    "Which of (a) and (b) is red? | A only (a), B only (b) | ?",
  ]);
});

/**
 * platform/staff-interface/questions#Letter that may be of an option
 * platform/staff-interface/questions#Columns that a name may stand in
 */
test("a question is named where a letter within its options leaves open which they are", () => {
  for (const options of [
    ["A. Gen. A. Yani C. M. Hatta", "B. Sudirman"],
    ["A. yeast", "B. the mould A. niger", "C. bacteria E. coli", "D. a virus"],
    ["A. Budi", "B. General D. I. Panjaitan", "C. Tono"],
    ["A. bacteria E. coli B. a virus C. yeast D. a worm"],
    ["A. Block B. Floor 2 B. Station Road C. Mill Lane"],
    ["A. bacteria E. coli D. yeast", "B. a virus E. a worm", "C. a mould"],
    ["A. Vitamin K. D. iron", "B. Vitamin C. E. zinc", "C. rust"],
    ["A. Vitamin K. C. iron", "B. rust"],
    ["A. Vitamin C. C. iron", "B. rust D. zinc"],
    ["A. rust B. zinc", "C. Vitamin A. D. iron"],
    ["A. yeast C. bacteria E. coli", "B. a virus D. a worm"],
    ["A. Vitamin B. D. Vitamin D.", "B. rust (a) E. (b) and (d)", "C. (a)"],
  ]) {
    expect(read("1. Which is it?", ...options, "Answer: A")).toEqual([
      expect.stringMatching(/^unread: Which is it\? A\. /),
    ]);
  }
});

/** platform/staff-interface/questions#Letters in a sentence */
test("letters in a sentence, and the initials of a name, are no options", () => {
  expect(
    read(
      ...["1. Compare the pictures (a), (b), and (c).", "A. (a) is red."],
      ...["B. (b) is, as B. J. Habibie said.", "2. Which lack vitamin A.?"],
      ...["A. Rice", "B. Chairil A. wrote it"],
    ),
  ).toEqual([
    "Compare the pictures (a), (b), and (c). | A (a) is red., B (b) is, as B. J. Habibie said. | ?",
    "Which lack vitamin A.? | A Rice, B Chairil A. wrote it | ?",
  ]);
});

test("a list in the text of a question has small letters where its options have capital ones", () => {
  expect(
    read(
      ...["1. Look at these:", "a. Venus is hot.", "b. Mars is hot."],
      ...["Which are true?", "A. a alone", "B. a and b", "Answer: A"],
    ),
  ).toEqual([
    "Look at these:\na. Venus is hot.\nb. Mars is hot.\nWhich are true? | A a alone, B a and b | A",
  ]);
});

/** platform/staff-interface/questions#Option broken off in a PDF */
test("a line that goes on from an option is of it, and what else stands behind the last is named", () => {
  expect(
    read(
      ...[
        "1. Which of the planets below is as red as iron",
        "that has rusted?",
      ],
      ...[
        "A. Venus, whose clouds are of sulphuric acid",
        "B. Mars, the soil of",
      ],
      ...["which rusts", "C. Jupiter, whose storms last for hundreds of years"],
      ...["II. Essay", "Answer each in a sentence.", "2. Why is Mars red?"],
      "Answer: Its dust rusts.",
    ),
  ).toEqual([
    "Which of the planets below is as red as iron\nthat has rusted? | A Venus, whose clouds are of sulphuric acid, B Mars, the soil of which rusts, C Jupiter, whose storms last for hundreds of years | ?",
    "unread: II. Essay Answer each in a sentence.",
    "Why is Mars red? | essay | Its dust rusts.",
  ]);
});

test("a line that had no room for its next word goes on in the next, whatever that begins with", () => {
  expect(
    read(
      ...[
        "1. Which of the planets below is as red as iron",
        "that has rusted?",
      ],
      ...["A. The one that was first seen by somebody named", "Galileo"],
      ...["B. Mars", "Galileo saw it too."],
    ),
  ).toEqual([
    "Which of the planets below is as red as iron\nthat has rusted? | A The one that was first seen by somebody named Galileo, B Mars | ?",
    "unread: Galileo saw it too.",
  ]);
});

/** platform/staff-interface/questions#Letter that stands twice */
test("options are read up to a letter that stands twice or is left out, and the others are named", () => {
  const asked = ["1. Which is red?", "A. Venus", "B. Mars"];
  expect(read(...asked, "C. Jupiter", "C. Saturn", "Answer: B")).toEqual([
    "Which is red? | A Venus, B Mars, C Jupiter | ?",
    "unread: C. Saturn",
    "unread: Answer: B",
  ]);
  expect(read(...asked, "D. Saturn")).toEqual([
    "Which is red? | A Venus, B Mars | ?",
    "unread: D. Saturn",
  ]);
  expect(read("1. Which is red?", "A. Venus\tC. Jupiter")).toEqual([
    "unread: Which is red? A. Venus C. Jupiter",
  ]);
});

/** platform/staff-interface/questions#Foot of a page */
test("the foot of a page is of no option", () => {
  const paper = (foot: string) =>
    [1, 2, 3].flatMap((number) => [
      ...[`${String(number)}. Which is red?`, "A. Venus", foot, "B. Mars"],
    ]);
  for (const foot of ["Halaman 2 dari 4", "Page 3", "www.example.com"]) {
    expect(read(...paper(foot))).toEqual(
      Array.from({ length: 3 }, () => "Which is red? | A Venus, B Mars | ?"),
    );
  }
  // Once it may be anything, and a source belongs to the text above it.
  expect(
    read("1. Which is this?", "A. www.example.com", "B. a page of it"),
  ).toEqual(["Which is this? | A www.example.com, B a page of it | ?"]);
  const source = "Sumber: www.example.com";
  expect(
    read(
      ...[1, 2, 3].flatMap((number) => [
        ...[`${String(number)}. Read this.`, source, "A. Venus", "B. Mars"],
      ]),
    ),
  ).toEqual(
    Array.from(
      { length: 3 },
      () => `Read this.\n${source} | A Venus, B Mars | ?`,
    ),
  );
});

/** platform/staff-interface/questions#Number of a page between two options */
test("a line that holds a number alone, or stands on several pages, is of no option", () => {
  for (const foot of ["3", "- 3 -", "3 | Halaman", "Page | 3"]) {
    expect(
      read("1. How many?", "A. 12", foot, "B. 15", "Answer: A").filter(
        (block) => !block.startsWith("unread: "),
      ),
      foot,
    ).toEqual([]);
    expect(
      read("1. How many?", "A. 12", "B. 15", foot, "2. Why?", "A. x", "B. y"),
      foot,
    ).toEqual([
      "How many? | A 12, B 15 | ?",
      `unread: ${foot}`,
      "Why? | A x, B y | ?",
    ]);
  }
  // Behind a letter without words, it is what the option says.
  expect(read("1. How many?", "A.", "12", "B.", "15", "Answer: A")).toEqual([
    "How many? | A 12, B 15 | A",
  ]);
  const head = "Final test of grade seven";
  expect(
    read(
      ...["1. Red?", "A. Venus", "B. Mars", head, "2. Hot?", "A. Venus", head],
      ...["B. Mars", "3. Cold?", "A. Venus", "B. Mars", head],
    ).filter((block) => !block.startsWith("unread: ")),
  ).toEqual(["Red? | A Venus, B Mars | ?", "Cold? | A Venus, B Mars | ?"]);
});

/** platform/staff-interface/questions#Tick beside an option */
test("a question is named where a tick stands beside an option, and one that an option shows is of it", () => {
  for (const options of [
    ["\u2610 A. Venus", "\u2612 B. Mars", "\u2610 C. Io"],
    ["\u2610 A. Venus  \u2611 B. Mars  \u2610 C. Io"],
    ["[ ] A. Venus", "[x] B. Mars", "[ ] C. Io"],
    ["[x] A. Venus", "[ ] B. Mars", "[ ] C. Io"],
    ["A. Venus", "x B. Mars", "C. Io"],
    ["A. Venus", "B. Mars \u2714\ufe0f", "C. Io"],
    ["A. Venus", "B. Mars\t\u2714 right", "C. Io"],
    ["\u2713 A. Venus", "B. Mars", "C. Io"],
    ["A. Venus", "\u2713\tB. Mars", "C. Io"],
    ["\tA. Venus", "v\tB. Mars", "\tC. Io"],
    ["A. Venus", "B. Mars \u2713", "C. Io"],
    ["A. Venus", "B. Mars\tx", "C. Io"],
    ["A. Venus", "B. Mars \u221a", "C. Io"],
  ]) {
    expect(
      read("1. Which is red?", ...options, "Answer: B"),
      options.join(),
    ).toEqual([expect.stringMatching(/^unread: Which is red\? /)]);
  }
  expect(
    read("1. Which sign?", "A. \u2713", "B. \u2717", "C. \u221a4", "D. 2 x"),
  ).toEqual(["Which sign? | A \u2713, B \u2717, C \u221a4, D 2 x | ?"]);
  expect(read("1. Which reads it?", "A. row[x]", "B. row(x)")).toEqual([
    "Which reads it? | A row[x], B row(x) | ?",
  ]);
});

/** platform/staff-interface/questions#Boxes to tick */
test("a box or a bullet beside the letter of each option is of none, and one that an option shows is of it", () => {
  for (const lines of [
    ["1. Which is red?", "\u2610 A. Venus", "\u2610 B. Mars"],
    ["1. Which is red?", "\u2610 A. Venus", "", "\u2610 B. Mars"],
    ["1. Which is red?", "[ ] A. Venus  [ ] B. Mars"],
    ["1. Which is red? \u2610 A. Venus \u2610 B. Mars"],
    ["1. Which is red?", "A. Venus \u2610", "B. Mars \u2610"],
    ["1. Which is red?", "A. Venus \u2610 B. Mars \u2610"],
    ["1. Which is red?", "\u2022 A. Venus", "\u2022 B. Mars"],
    // The letters by which fonts of signs draw a bullet and a box.
    ["1. Which is red?", "\u00b7\tA. Venus", "\uf0a8\tB. Mars"],
  ]) {
    expect(read(...lines)).toEqual(["Which is red? | A Venus, B Mars | ?"]);
  }
  expect(
    read("1. Which is next?", "A. \u25a1 \u25cb", "B. \u25cb \u25a1"),
  ).toEqual(["Which is next? | A \u25a1 \u25cb, B \u25cb \u25a1 | ?"]);
  // Neither is a bullet the minus of a formula.
  expect(
    read("1. What is x?", "\u21d4 x(30 \u2013 x) = 200", "A. 10", "B. 25"),
  ).toEqual(["What is x?\n\u21d4 x(30 \u2013 x) = 200 | A 10, B 25 | ?"]);
});

/** platform/staff-interface/questions#Options that are signs */
test("a comma or a semicolon behind the letter that begins a line is its option, and in a series of letters none is", () => {
  expect(
    read(
      "1. Tanda apa?",
      "A. ,",
      "B. ;",
      "C. :",
      "Kunci: B",
      "2. Compare",
      "(a), (b),",
      "and (c).",
      "A. Vitamin A, vitamin C.,",
      "B. Iron",
    ),
  ).toEqual([
    "Tanda apa? | A ,, B ;, C : | B",
    "Compare\n(a), (b),\nand (c). | A Vitamin A, vitamin C.,, B Iron | ?",
  ]);
});

/** platform/staff-interface/questions#Options that are signs */
test("options that are signs, or begin with one, are read beside one another as beneath", () => {
  const signs = [":", ".", ",", ";"];
  const pairs = [", dan ;", "; dan .", ": dan ,", ". dan !"];
  for (const options of [signs, pairs]) {
    const [first, second, third, fourth] = options.map(
      (sign, at) => `${"ABCD"[at] ?? ""}. ${sign}`,
    );
    const asked = `Tanda apa? | ${options.map((sign, at) => `${"ABCD"[at] ?? ""} ${sign}`).join(", ")} | A`;
    for (const lines of [
      [first, second, third, fourth].join("  "),
      [first, second, third, fourth].join("\t"),
      `${first ?? ""}\t${second ?? ""}\n${third ?? ""}\t${fourth ?? ""}`,
      [first, second, third, fourth].join("\n"),
    ]) {
      expect(read("1. Tanda apa?", lines, "Jawaban: A")).toEqual([asked]);
    }
  }
});

describe("options that could be set out in many ways", () => {
  // As the texts of `pasted-questions.test.ts`.
  const many = 200_000;
  test.for([
    `1. Red?\nA. Venus\n${"C. Mars\n".repeat(many)}`,
    `1. Red?\nA. Venus\n${"x\n".repeat(many)}`,
    `1. Red?\n${"A. x B. y ".repeat(many)}`,
    `1. Red?\n${"A. x\tC. y\n".repeat(many)}`,
    `1. Red?\n${"A. x\nB. 1. y\n2. z\n".repeat(many)}`,
    "www.example.com ".repeat(many),
  ])("are read at once (%#)", (text) => {
    read(text);
  });
});
