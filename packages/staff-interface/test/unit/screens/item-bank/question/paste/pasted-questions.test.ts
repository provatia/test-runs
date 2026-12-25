/** What is read of questions pasted from a document or a spreadsheet. */
import { expect, test } from "vitest";

import { markedText } from "../../../../../../src/screens/item-bank/question/paste/clipboard.ts";
import {
  type Block,
  blocksOf,
} from "../../../../../../src/screens/item-bank/question/paste/reading.ts";

/**
 * `block` in one line: its text, its options, with their points where it has
 * those, the right one, its explanation after a \u2192, and what is lost.
 */
function told(block: Block): string {
  if (block.kind === "unread") {
    return `unread: ${block.start}`;
  }
  const { text, options, right = "?", explanation } = block.question;
  return [
    text,
    options
      .map(({ id, text: option, points }) =>
        [id, option, ...(points === undefined ? [] : [points])].join(" "),
      )
      .join(", "),
    right,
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

test("a line that names the answer in other words is never a part of an option, and marks one letter alone", () => {
  for (const [line, right] of [
    ["Answer: B. Mars", "B"],
    ["Jawaban yang benar: b", "B"],
    ["The correct answer: B", "B"],
    ["Answer: B and C", "?"],
    ["Answer: B, C", "?"],
    ["Answer: Mars", "?"],
    ["Answer:", "?"],
    ["Answer: E", "?"],
  ] as const) {
    expect(read("Red?", "A. Venus", "B. Mars", line)).toEqual([
      `Red? | A Venus, B Mars | ${right}`,
    ]);
  }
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

/** platform/staff-interface/questions#Question with a picture */
test("a picture between a question and its options is named beside that question, and one after an answer beside the next", () => {
  for (const html of [WORD.html(PICTURE), WORD.html("", "", PICTURE)]) {
    const blocks = blocksOf(markedText(WORD.text, html, MARKS));
    expect(blocks.map((block) => told(block))).toEqual([
      "Which planet is red? | A Venus, B Mars | B",
      "Which is this? | A Earth, B Mars | A | picture",
      "What is it worth? | A 1, B 2 | ?",
    ]);
  }
});

/** platform/staff-interface/questions#Formula of a word processor */
test("a formula that arrives as no text is named beside its question, and not as the picture Word shows of it", () => {
  const formula = `<!--[if gte msEquation 12]><m:oMath><m:r>x</m:r></m:oMath><![endif]--><![if !msEquation]><span><![if !vml]><img src="file:///b.png"><![endif]></span><![endif]>`;
  for (const html of [formula, "<math><mfrac><mn></mn></mfrac></math>"]) {
    expect(
      blocksOf(markedText(WORD.text, WORD.html("", html), MARKS)).map(told),
    ).toEqual([
      "Which planet is red? | A Venus, B Mars | B",
      "Which is this? | A Earth, B Mars | A",
      "What is it worth? | A 1, B 2 | ? | formula",
    ]);
  }
});

test("a table is named beside its question, and neither the cells of a spreadsheet nor options or an explanation set out in a table are one", () => {
  const table = (...cells: readonly string[]) =>
    `<table><tr>${cells.map((cell) => `<td>${cell}</td>`).join("")}</tr></table>`;
  const rows = "Red?\tVenus\tMars\tB";
  expect(markedText(rows, table("Red?", "Venus", "Mars", "B"), MARKS)).toBe(
    rows,
  );
  const options = "1. Red?\nA. Venus\tB. Mars";
  expect(
    markedText(options, `<p>1. Red?</p>${table("A. Venus", "B. Mars")}`, MARKS),
  ).toBe(options);
  expect(
    markedText(
      "1. Which mass is this?\nMars\t0.642\nA. Venus\nB. Mars",
      `<ol><li>Which mass is this?</li></ol>${table("Mars", "0.642")}<p>A. Venus</p><p>B. Mars</p>`,
      MARKS,
    ),
  ).toBe("1. Which mass is this?\nMars\t0.642 [table]\nA. Venus\nB. Mars");
  const explained = "1. Red?\nA. Venus\nB. Mars\nPembahasan: Rust.\tKunci";
  const red = "<p>1. Red?</p><p>A. Venus</p><p>B. Mars</p>";
  expect(
    markedText(explained, red + table("Pembahasan: Rust.", "Kunci"), MARKS),
  ).toBe(explained);
  const headed = "1. Red?\nIstilah\tPenjelasan\nA. Venus\nB. Mars";
  expect(
    markedText(
      headed,
      `<p>1. Red?</p>${table("Istilah", "Penjelasan")}<p>A. Venus</p>`,
      MARKS,
    ),
  ).toContain("Penjelasan [table]");
});

test("a text whose lines a pattern could try in many ways is read at once", () => {
  const many = 50_000;
  const asked = "1. Red?\nA. Venus\nB. Mars\n";
  for (const text of [
    `Red${" ".repeat(many)}?`,
    `${asked}Jawaban${" ".repeat(many)}x`,
    `${asked}Jawaban: ${"a1".repeat(many)}x`,
    `${asked}Pembahasan${" soal 1".repeat(many)}`,
    `${asked}Jawaban: B\nPembahasan:\n${"3. x\n".repeat(many)}`,
    `Red?\nA. Venus\nB. Mars\nJawaban: B\nPembahasan:\n${"x\nA. y\n".repeat(many)}`,
    `Red?\t${'""'.repeat(many)}x\tMars\tB`,
    `**${"a*".repeat(many)}`,
  ]) {
    const start = performance.now();
    blocksOf(text);
    // Read once over, each takes under 100 ms; in every way, over 2 s.
    expect(performance.now() - start).toBeLessThan(1_000);
  }
});
