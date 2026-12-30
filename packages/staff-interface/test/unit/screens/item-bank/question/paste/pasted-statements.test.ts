/** What is read of pasted tables whose statements belong in their columns. */
import { expect, test } from "vitest";

import { blocksOf } from "../../../../../../src/screens/item-bank/question/paste/reading/reading.ts";
import { held, pasted, read, RED } from "./told.ts";

/** The rows of a table, a bar between two cells, with tabs in the place of it. */
const rows = (...written: readonly string[]) =>
  written.map((row) => row.replaceAll(/ ?\| ?/g, "\t")).join("\n");

/** How a program copies a paragraph, a cell, and a table of rows of cells. */
interface Program {
  readonly paragraph: (words: string) => string;
  readonly table: (cells: string) => string;
  readonly row: (cells: string) => string;
  readonly cell: (paragraphs: string) => string;
}

/** After published captures, and so are those of Google Docs. */
const WORD: Program = {
  paragraph: (words) =>
    `<p class=MsoNormal>${words || "<o:p>&nbsp;</o:p>"}<o:p></o:p></p>\n`,
  table: (cells) =>
    `<table class=MsoTableGrid border=1 cellspacing=0 style='border:none;mso-yfti-tbllook:1184'>\n${cells}</table>\n`,
  row: (cells) => `<tr style='mso-yfti-irow:0'>\n${cells}</tr>\n`,
  cell: (paragraphs) =>
    `<td width=301 valign=top style='width:225.4pt;border:solid windowtext 1.0pt'>\n${paragraphs}</td>\n`,
};

const PROGRAMS: Readonly<Record<string, Program>> = {
  Word: WORD,
  "Google Docs": {
    paragraph: (words) =>
      `<p dir="ltr" style="line-height:1.38;margin-top:0pt"><span style="font-size:11pt;font-family:Arial">${words}</span></p>`,
    table: (cells) =>
      `<div dir="ltr" style="margin-left:0pt;" align="left"><table style="border:none;border-collapse:collapse"><colgroup><col /><col /></colgroup><tbody>${cells}</tbody></table></div>`,
    row: (cells) => `<tr style="height:0pt">${cells}</tr>`,
    cell: (paragraphs) =>
      `<td style="vertical-align:top;padding:5pt">${paragraphs}</td>`,
  },
  // As they copied it themselves.
  "LibreOffice Writer": {
    paragraph: (words) =>
      `<p lang="id-ID" class="western" style="margin-bottom: 0in">\n${words || "<br/>\n"}</p>\n`,
    table: (cells) =>
      `<table width="493" cellpadding="7" cellspacing="0">\n\t<col width="318"/>\n${cells}</table>\n`,
    row: (cells) => `\t<tr valign="top">\n${cells}\t</tr>\n`,
    cell: (paragraphs) =>
      `\t\t<td width="318" style="padding: 0in 0.08in">${paragraphs}\t\t</td>\n`,
  },
  "a program of macOS": {
    paragraph: (words) =>
      `<p class="p1"><span class="s1">${words}</span>${words && "<br>"}</p>\n`,
    table: (cells) =>
      `<table cellspacing="0" class="t1">\n  <tbody>\n${cells}  </tbody>\n</table>\n`,
    row: (cells) => `    <tr>\n${cells}    </tr>\n`,
    cell: (paragraphs) =>
      `      <td valign="middle" class="td1">\n${paragraphs}</td>\n`,
  },
};

/** A text with a table, as `program` puts it on the clipboard. */
function copied(
  { paragraph, table, row, cell }: Program,
  before: string,
  cells: readonly (readonly string[])[],
  after: string,
) {
  const written = cells.map((each) =>
    row(each.map((words) => cell(paragraph(words))).join("")),
  );
  return pasted(paragraph(before) + table(written.join("")) + paragraph(after));
}

/** platform/staff-interface/questions#Table of a word processor */
test.each(Object.entries(PROGRAMS))(
  "a table of statements that %s copies is read with its answers, and stands in the text by its rows",
  (_name, program) => {
    const { text } = copied(
      program,
      "7. Tentukan benar atau salah setiap pernyataan.",
      [
        ["Pernyataan", "Benar", "Salah"],
        ["Bumi mengelilingi Matahari.", "", ""],
        ["Bulan memancarkan cahayanya sendiri.", "", ""],
        ["Mars punya dua bulan.", "", ""],
      ],
      "Jawaban: Benar, Salah, Benar",
    );
    expect(text).toBe(
      rows(
        "7. Tentukan benar atau salah setiap pernyataan.",
        "Pernyataan | Benar | Salah",
        "Bumi mengelilingi Matahari. | | ",
        "Bulan memancarkan cahayanya sendiri. | | ",
        "Mars punya dua bulan. | | ",
        "Jawaban: Benar, Salah, Benar",
      ),
    );
    expect(blocksOf(text)).toMatchObject([{ number: 7 }]);
    expect(read(text)).toEqual([
      "Tentukan benar atau salah setiap pernyataan. | Benar/Salah | Bumi mengelilingi Matahari. Benar, Bulan memancarkan cahayanya sendiri. Salah, Mars punya dua bulan. Benar",
    ]);
  },
);

/**
 * platform/staff-interface/questions#Column of numbers
 * platform/staff-interface/questions#Ticks in the cells
 */
test("the number of a statement, a cell of two paragraphs, headings in two rows, and the signs of a font of signs are read from the cells", () => {
  const sign = (font: string, letter: string) =>
    `<span style='font-family:"${font}";mso-char-type:symbol'>${letter}</span>`;
  const { text } = pasted(
    `<p>3. Tentukan!</p><table>
<tr><td rowspan=2><p>No</p></td><td rowspan=2><p>Pernyataan</p></td><td colspan=2><p>Jawaban</p></td></tr>
<tr><td><p>Sesuai</p></td><td><p>Tidak sesuai</p></td></tr>
<tr><td><p>1.</p></td><td><p>Uap air</p><p>adalah gas.</p></td><td><p>${sign("Wingdings", "\u00fc")}</p></td><td><p>&nbsp;</p></td></tr>
<tr><td><p>2.</p></td><td><p>Es berat.</p></td><td><p>&nbsp;</p></td><td><p>${sign("Wingdings 2", "P")}</p></td></tr>
<tr><td><p>3.</p></td><td><p>Es dingin.</p></td><td><p><font face="Wingdings, serif">\uf0fc</font></p></td><td><p>${sign("Wingdings", "\u00a8")}</p></td></tr>
<tr><td colspan=4><p>Pembahasan: Es terapung.</p></td></tr></table><p>4. Apa?</p>`,
  );
  expect(text).toBe(
    rows(
      "3. Tentukan!",
      "No | Pernyataan | Sesuai | Tidak sesuai",
      "1. | Uap air adalah gas. | \u2713 | ",
      "2. | Es berat. |  | \u2713",
      "3. | Es dingin. | \u2713 | ",
      "Pembahasan: Es terapung.",
      "4. Apa?",
    ),
  );
  expect(read(text)).toEqual([
    "Tentukan! | Sesuai/Tidak sesuai | Uap air adalah gas. Sesuai, Es berat. Tidak sesuai, Es dingin. Sesuai | \u2192 Es terapung.",
    "unread: Apa?",
  ]);
});

test("a picture and a formula stay in their statement, and what follows the table stands behind it", () => {
  const { text, pictures } = copied(
    WORD,
    "1. Tentukan!",
    [
      ["Pernyataan", "Benar", "Salah"],
      [`Bendera ${held(RED, "Merah")} ini merah.`, "\u221a", ""],
      ["Nilai <math><mn>2</mn></math> genap.", "\u221a", ""],
    ],
    held(RED, "Titik"),
  );
  expect(text.split("\n").slice(2)).toEqual([
    "Bendera [picture 1] ini merah.\t\u2713\t",
    "Nilai 2 [formula] genap.\t\u2713\t",
    "[picture 2]",
  ]);
  expect(pictures.map(({ alt }) => alt)).toEqual(["Merah", "Titik"]);
});

/**
 * platform/staff-interface/questions#Table of figures
 * platform/staff-interface/questions#Table that a question with options asks about
 */
test("a table whose cells hold figures, or that options follow, is left out and named", () => {
  const figures = copied(
    WORD,
    "5. Berapa kenaikan ekspor?",
    [
      ["Tahun", "Ekspor", "Impor"],
      ["2022", "120", "95"],
      ["2023", "135", "110"],
    ],
    "A. 10",
  ).text;
  expect(read(figures, "B. 15", "C. 20", "D. 25", "Jawaban: B")).toEqual([
    "Berapa kenaikan ekspor? | A 10, B 15, C 20, D 25 | B | table",
  ]);
  expect(
    read(
      rows(
        "6. Perhatikan tabel!",
        "Hewan | Bertulang | Tidak bertulang",
        "Ikan | v | ",
        "Cacing | | v",
        "Yang bertulang adalah \u2026",
        "A. ikan",
        "B. cacing",
        "Jawaban: A",
      ),
    ),
  ).toEqual([
    "Perhatikan tabel! / Hewan Bertulang Tidak bertulang / Ikan v / Cacing v / Yang bertulang adalah \u2026 | A ikan, B cacing | A | table".replaceAll(
      " / ",
      "\n",
    ),
  ]);
});

/** platform/staff-interface/questions#Cells to tick or to circle */
test("a cell that shows a box, or names what candidates choose from, states no answer", () => {
  const right = "Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah";
  for (const [heads, cells] of [
    ["Pernyataan | Benar | Salah", "\u2610 | \u2610"],
    ["Pernyataan | Benar | Salah", "O | O"],
    ["Pernyataan | Benar | Salah", "B | S"],
    ["Pernyataan | Jawaban", "Benar / Salah"],
    ["Pernyataan | Benar/Salah", "Benar - Salah"],
    ["Pernyataan | Kategori", "Benar atau Salah"],
  ] as const) {
    const table = rows(
      ...["7. Tentukan!", heads, `Satu. | ${cells}`, `Dua. | ${cells}`],
    );
    expect(read(table, "Kunci: B, S"), cells).toEqual([right]);
  }
  // Where the cells differ, they answer what the table says of them.
  expect(
    read(rows("7. Tentukan!", "Kota | Jalan", "Satu | A/B", "Dua | C/D")),
  ).toEqual(["unread: Tentukan! Kota Jalan Satu A/B Dua C/D"]);
});

/** platform/staff-interface/questions#Cells to tick or to circle */
test("a picture in each cell that is to be ticked is a box, and neither brought nor missed", () => {
  const { text, pictures } = copied(
    WORD,
    "1. Tentukan!",
    [
      ["Pernyataan", "Benar", "Salah"],
      [`Bendera ${held(RED, "Merah")} ini merah.`, held(RED), held(RED)],
      ["Dua itu genap.", held(RED), held(RED)],
    ],
    `Jawaban: B, B ${held(RED, "Titik")}`,
  );
  expect(text.split("\n").slice(2)).toEqual([
    "Bendera [picture 1] ini merah.\t\t",
    "Dua itu genap.\t\t",
    "Jawaban: B, B [picture 2]",
  ]);
  expect(pictures.map(({ alt }) => alt)).toEqual(["Merah", "Titik"]);
});

/** Three statements, whose answers follow. */
const THREE = rows(
  "7. Tentukan!",
  "Pernyataan | Benar | Salah",
  "Satu. | | ",
  "Dua. | | ",
  "Tiga. | | ",
);

/** platform/staff-interface/questions#Letters of the headings */
test("the answers of statements are read by their order or their numbers, on a line or on several, and up to the next question", () => {
  const next = ["8. Mana?", "A. Satu", "B. Dua", "Jawaban: B"];
  for (const answer of [
    ...["Kunci: B, S, B", "Jawaban: B-S-B", "Jawaban: 1. B 2. S 3. B"],
    ...["Jawaban: (1) Benar (2) Salah (3) Benar", "Kunci: BSB", "Kunci: b s b"],
    ...["Jawaban: 1) Benar; 2) Salah; 3) Benar", "Jawaban: 1-B, 2-S, 3-B"],
    ...["Jawaban: Benar, salah, dan benar.", "1. B 2. S 3. B"],
    ...["Jawaban: Pernyataan 1 benar, 2 salah, 3 benar"],
    ...["Jawaban:\n1. Benar\n2. Salah\n3. Benar", "Kunci\nB\nS\nB"],
    ...["Kunci\t1. Benar\n2. Salah\n3. Benar"],
  ]) {
    expect(read(THREE, answer, ...next), answer).toEqual([
      "Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah, Tiga. Benar",
      "Mana? | A Satu, B Dua | B",
    ]);
  }
  expect(read(THREE, "Beri tanda centang!", "Kunci: BBS", ...next)).toEqual([
    "Tentukan!\nBeri tanda centang! | Benar/Salah | Satu. Benar, Dua. Benar, Tiga. Salah",
    "Mana? | A Satu, B Dua | B",
  ]);
});

test("answers beneath a table that are counted as the next question is are of the table", () => {
  expect(
    read(
      ...[THREE, "Jawaban:", "1. B", "2. S", "3. B"],
      ...["4. Mana?", "A. Satu", "B. Dua", "Jawaban: B"],
    ),
  ).toEqual([
    "Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah, Tiga. Benar",
    "Mana? | A Satu, B Dua | B",
  ]);
});

/**
 * platform/staff-interface/questions#One answer missing
 * platform/staff-interface/questions#Letter that two headings begin with
 */
test("a statement is without an answer where none is stated, or two, or one that may be of two columns", () => {
  const columns = "Tentukan! | Benar/Salah";
  for (const [answer, rights, stated] of [
    ["", "???", ""],
    ["Jawaban: Benar, Salah", "BS?", "Benar, Salah"],
    ["Jawaban: 1. B 3. S", "B?S", "1. B 3. S"],
    ["Jawaban: 1. B 1. S 2. S 3. B", "?SB", "1. B 1. S 2. S 3. B"],
    ["Jawaban: B, S, B, S", "???", "B, S, B, S"],
    ["Jawaban: semua benar", "???", "semua benar"],
    ["Jawaban: 1 dan 3 benar", "???", "1 dan 3 benar"],
    ["Jawaban: B, S, B\nKunci: B, B, B", "B?B", "B, S, B / B, B, B"],
  ] as const) {
    const [one, two, three] = Array.from(
      rights,
      (letter) => ({ B: "Benar", S: "Salah" })[letter] ?? "?",
    );
    expect(read(THREE, answer), answer).toEqual([
      `${columns} | Satu. ${String(one)}, Dua. ${String(two)}, Tiga. ${String(three)}${stated && ` | ? ${stated}`}`,
    ]);
  }
  expect(
    read(
      rows("1. Setuju?", "Pernyataan | Setuju | Sangat setuju", "Satu. | | "),
      "Jawaban: S",
      rows("2. Setuju?", "Pernyataan | Setuju | Sangat setuju", "Dua. | | "),
      "Jawaban: SS",
      rows("3. Benar?", "Pernyataan | Benar | Salah", "Tiga. | v | \u2713"),
    ),
  ).toEqual([
    "Setuju? | Setuju/Sangat setuju | Satu. ? | ? S",
    "Setuju? | Setuju/Sangat setuju | Dua. Sangat setuju",
    "Benar? | Benar/Salah | Tiga. ?",
  ]);
});

test("reasons beside the answers of all statements explain them, and an explanation before the answer stays one", () => {
  const right =
    "Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah, Tiga. Benar";
  expect(
    read(THREE, "Jawaban:", "1. Benar, sebab ini.", "2. Salah.", "3. Benar."),
  ).toEqual([`${right} | \u2192 1. Benar, sebab ini.\n2. Salah.\n3. Benar.`]);
  expect(
    read(THREE, "Pembahasan: Karena.", "Jawaban: B, S, B", "8. Apa?"),
  ).toEqual([`${right} | \u2192 Karena.`, "unread: Apa?"]);
});

/** platform/staff-interface/questions#Key at the end */
test("keys behind all questions are of statements too, and of no other question's number", () => {
  const before = ["1. Mana?", "A. Satu", "B. Dua", "C. Tiga", "D. Empat"];
  const table = rows(
    "2. Tentukan!",
    "| Pernyataan | Benar | Salah",
    "a. | Ini. | | ",
    "b. | Itu. | | ",
  );
  for (const keys of [
    ["Kunci: 1. B 2. B, S"],
    ["Kunci jawaban", "1. B", "2. B-S"],
    ["Kunci jawaban", "1. B", "2. Benar, Salah"],
    ["No\tKunci", "1\tB", "2\tBS"],
  ]) {
    expect(read(...before, table, ...keys)).toEqual([
      "Mana? | A Satu, B Dua, C Tiga, D Empat | B",
      "Tentukan! | Benar/Salah | Ini. Benar, Itu. Salah",
    ]);
  }
  expect(read(...before, table, "Kunci: 1. B, D 2. B, S")).toEqual([
    "Mana? | A Satu, B Dua, C Tiga, D Empat | B D",
    "Tentukan! | Benar/Salah | Ini. Benar, Itu. Salah",
  ]);
});

/** platform/staff-interface/questions#Table that an essay asks about */
test("a table that the words behind it ask about is of the text of that question, and named", () => {
  const salt = rows("Zat | Larut | Tidak larut", "Garam | v | ", "Pasir | | v");
  const held = "Zat Larut Tidak larut\nGaram v\nPasir v";
  const asks = "Bagaimana memisahkan keduanya?";
  for (const answer of [
    ["Jawaban: Dengan air."],
    ["Jawaban:", "Dengan air."],
    ["Jawaban: Garam larut, pasir tidak larut, jadi dengan air."],
    ["Pembahasan: Dengan air."],
  ]) {
    expect(
      read("1. Perhatikan!", salt, asks, ...answer, "2. Apa?"),
      answer.join(),
    ).toEqual([
      expect.stringContaining(`Perhatikan!\n${held}\n${asks} | essay | `),
      "unread: Apa?",
    ]);
  }
  expect(read("1. Perhatikan!", salt, asks, "2. Apa?")).toEqual([
    expect.stringMatching(/^unread: Perhatikan! /),
    "unread: Apa?",
  ]);
  // One to fill in has a model answer too, and what heads the next part is of
  // no table.
  expect(
    read(
      ...["1. Lengkapi!", rows("Benda | Wujud | Warna", "Es | | ", "Uap | | ")],
      "Jawaban: Es padat dan putih, uap gas.",
    ),
  ).toEqual([
    "Lengkapi!\nBenda Wujud Warna\nEs\nUap | essay | Es padat dan putih, uap gas. | table",
  ]);
  expect(read("1. Tentukan!", salt, "Bagian II", "2. Apa?")).toEqual([
    "Tentukan!\nZat | Larut/Tidak larut | Garam Larut, Pasir Tidak larut",
    "unread: Bagian II",
    "unread: Apa?",
  ]);
});

/** platform/staff-interface/questions#Judgements without a table */
test("an answer that only judges is no model answer", () => {
  for (const answer of [
    ...["Benar, Salah", "Benar", "1. Benar 2. Salah", "True, false and true"],
    ...["Ya, Tidak", "Tidak sesuai, sesuai"],
  ]) {
    expect(
      read(
        "1. Tentukan!",
        "(1) Es dingin.",
        "(2) Uap dingin.",
        `Jawaban: ${answer}`,
      ),
      answer,
    ).toEqual([expect.stringMatching(/^unread: Tentukan! /)]);
  }
  expect(read("1. Berapa jauhnya?", "Jawaban: 5 m")).toEqual([
    "Berapa jauhnya? | essay | 5 m",
  ]);
});

/** platform/staff-interface/questions#Key that may be of questions or of statements */
test("numbered keys behind a table are of the questions before it that have these numbers, or of none", () => {
  const before = (answer: string) => [
    ...["1. Mana?", "A. Satu", "B. Dua", answer],
    ...["2. Apa?", "A. Es", "B. Uap", answer],
  ];
  const table = (one: string, two: string) =>
    rows(
      ...["3. Tentukan!", "Pernyataan | Benar | Salah"],
      ...[`Ini. | ${one}`, `Itu. | ${two}`],
    );
  const key = "Kunci: 1. B 2. B";
  const open = [
    "Mana? | A Satu, B Dua | ?",
    "Apa? | A Es, B Uap | ?",
    "Tentukan! | Benar/Salah | Ini. ?, Itu. ?",
  ];
  expect(read(...before(""), table(" | ", " | "), key)).toEqual([
    ...open,
    `unread: ${key}`,
  ]);
  expect(read(...before(""), table("v | ", " | v"), key)).toEqual([
    "Mana? | A Satu, B Dua | B",
    "Apa? | A Es, B Uap | B",
    "Tentukan! | Benar/Salah | Ini. Benar, Itu. Salah",
  ]);
  expect(read(...before("Kunci: A"), table(" | ", " | "), key)).toEqual([
    "Mana? | A Satu, B Dua | A",
    "Apa? | A Es, B Uap | A",
    "Tentukan! | Benar/Salah | Ini. Benar, Itu. Benar",
  ]);
});

/** platform/staff-interface/questions#Table for several questions */
test("a table without a question, for several, or of answers to others is named and is none", () => {
  const statements = rows(
    "No | Pernyataan | Benar | Salah",
    "1. | Satu. | v | ",
    "2. | Dua. | | v",
  );
  expect(read(statements)).toEqual(["unread: Benar Salah Satu. Dua."]);
  expect(
    read(
      "Tabel ini untuk soal nomor 6-8.",
      statements,
      ...["6. Mana?", "A. Satu", "B. Dua", "Jawaban: B"],
    ),
  ).toEqual([
    "unread: Tabel ini untuk soal nomor 6-8. Benar Salah \u2026",
    "Mana? | A Satu, B Dua | B",
  ]);
  expect(
    read("5. Jelaskan!", rows("No | A | B | C", "1 | v | | ", "2 | | v | ")),
  ).toEqual(["unread: Jelaskan! No A B C 1 v 2 \u2026"]);
  const many = Array.from(
    { length: 21 },
    (_, index) => `Pernyataan ${String(index)}\t\t`,
  );
  expect(read("1. Tentukan!", "Soal\tBenar\tSalah", ...many)).toEqual([
    "unread: Tentukan! Benar Salah Pernyataan 0 Pernyataan 1 Pernyataan \u2026",
  ]);
});

test("the cells of a spreadsheet hold a question of statements, and questions with an empty cell beside one another", () => {
  expect(
    read(
      rows(
        "7. Tentukan! | | | ",
        "No | Pernyataan | Benar | Salah",
        "1 | Satu. | B | S",
        "2 | Dua. | B | S",
        "Kunci: B, S | | | ",
      ),
    ),
  ).toEqual(["Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah"]);
  expect(
    read(
      rows(
        "Soal | A | B | C | Kunci",
        "Jelaskan! | | | | ",
        "Mana? | Satu | Dua | Tiga | B",
      ),
    ),
  ).toEqual(["unread: Jelaskan!", "Mana? | A Satu, B Dua, C Tiga | B"]);
});

/** platform/staff-interface/questions#Ticks and crosses */
test("a cross is no answer where another statement has a tick, and one where none has", () => {
  const table = (...signs: readonly string[]) =>
    rows(
      ...["1. Tentukan!", "Pernyataan | Benar | Salah"],
      ...signs.map((cells, index) => `Ke-${String(index + 1)}. | ${cells}`),
    );
  const columns = "Tentukan! | Benar/Salah";
  expect(read(table("\u2713 | ", "\u2717 | ", "v | "))).toEqual([
    `${columns} | Ke-1. Benar, Ke-2. ?, Ke-3. Benar`,
  ]);
  expect(read(table("\u2713 | \u2717", "\u2717 | \u2713"))).toEqual([
    `${columns} | Ke-1. Benar, Ke-2. Salah`,
  ]);
  for (const cross of ["\u2717", "x", "\u2612"]) {
    expect(read(table(`${cross} | \u2610`, `\u2610 | ${cross}`))).toEqual([
      `${columns} | Ke-1. Benar, Ke-2. Salah`,
    ]);
  }
});

/** platform/staff-interface/questions#Table without headings */
test("the first row of a table without headings is a statement, and one that may be either leaves the table unread", () => {
  const told = "Lingkari! | Benar/Salah | Bumi bulat. Benar, Mars panas. Salah";
  for (const cells of ["Benar / Salah", "Benar | Salah"]) {
    const two = [`Bumi bulat. | ${cells}`, `Mars panas. | ${cells}`];
    expect(read("1. Lingkari!", rows(...two), "Jawaban: B, S")).toEqual([told]);
    expect(
      read(
        "1. Lingkari!",
        rows(...two.map((row, index) => `${String(index + 1)}. | ${row}`)),
        "Jawaban: 1. B 2. S",
      ),
    ).toEqual([told]);
    expect(
      read(
        "1. Lingkari!",
        rows(`Pernyataan | ${cells}`, ...two),
        "Jawaban: B, S",
      ),
    ).toEqual([told]);
    expect(
      read(
        "1. Lingkari!",
        rows(`Peristiwa tahun 1945 | ${cells}`, ...two),
        "Jawaban: B, S",
      ),
    ).toEqual([expect.stringMatching(/^unread: Lingkari! /)]);
  }
});

/** platform/staff-interface/questions#Column for reasons */
test("a table with a column for something else than an answer is not read", () => {
  for (const head of ["Alasan", "Keterangan", "Tulis buktinya", "Reason"]) {
    expect(
      read(
        "1. Tentukan, lalu beri alasan!",
        rows(
          `Pernyataan | Benar | Salah | ${head}`,
          "Bumi bulat. | | | ",
          "Mars panas. | | | ",
        ),
        "Jawaban: Benar, Salah",
      ),
      head,
    ).toEqual([expect.stringMatching(/^unread: Tentukan, /)]);
  }
});

/** platform/staff-interface/questions#Table that breaks off */
test("a table that a row breaks off is not read, and one row may lack its last cells", () => {
  const heads = ["1. Tentukan!", "Pernyataan | Benar | Salah"];
  for (const broken of [
    ["Satu. | | ", "Dua adalah angka", "yang genap. | | ", "Tiga. | | "],
    ["Satu. | v | ", "Dua. | mungkin | ", "Tiga. | | v"],
    ["Satu. | v | ", "Dua. | v | | tebakan"],
    ["Satu. | v | ", "", "Dua. | | v", "Tiga. | v | "],
  ]) {
    expect(
      read(rows(...heads, ...broken), "Jawaban: Benar, Salah, Benar"),
    ).toEqual([expect.stringMatching(/^unread: Tentukan! /)]);
  }
  expect(
    read(rows(...heads, "Satu. | | ", "Dua. | "), "Jawaban: B, S"),
  ).toEqual(["Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah"]);
});

test("statements are counted by numbers, by letters, and by Roman numbers, in a column of their own or before them", () => {
  for (const [one, two, three] of [
    ["1.", "2.", "3."],
    ["a)", "b)", "c)"],
    ["i.", "ii.", "iii."],
    ["(i)", "(ii)", "(iii)"],
  ] as const) {
    for (const between of [" | ", " "]) {
      const table = rows(
        ...[
          "7. Tentukan!",
          `${between === " " ? "" : "No | "}Pernyataan | B | S`,
        ],
        ...[`${one}${between}Satu. | | `, `${two}${between}Dua. | | `],
        `${three}${between}Tiga. | | `,
      );
      for (const answer of ["B, S, B", `${one} B ${two} S ${three} B`]) {
        expect(read(table, `Jawaban: ${answer}`), one + between).toEqual([
          "Tentukan! | B/S | Satu. B, Dua. S, Tiga. B",
        ]);
      }
    }
  }
  // One letter counts nothing, and is an initial.
  expect(
    read(
      "7. Tentukan!",
      rows("Pernyataan | B | S", "A. Yani gugur pada 1965. | v | "),
    ),
  ).toEqual(["Tentukan! | B/S | A. Yani gugur pada 1965. B"]);
  // Two that have the same number leave open which one an answer means.
  expect(
    read(
      "7. Tentukan!",
      rows("No | Pernyataan | B | S", "1 | Satu. | | ", "1 | Dua. | | "),
      "Jawaban: 1. B",
    ),
  ).toEqual([expect.stringMatching(/^unread: Tentukan! /)]);
});

/** platform/staff-interface/questions#Heading that says more */
test("what the heading of the statements says stands in the text of the question, unless that says it", () => {
  const table = (head: string) =>
    rows(`${head} | Asam | Basa`, "Cuka | v | ", "Sabun | | v");
  const read3 = "| Asam/Basa | Cuka Asam, Sabun Basa";
  expect(read("1. Tentukan!", table("Larutan di dapur"))).toEqual([
    `Tentukan!\nLarutan di dapur ${read3}`,
  ]);
  for (const head of ["Larutan", "Pernyataan", "No. soal", ""]) {
    expect(read("1. Tentukan sifat larutan!", table(head)), head).toEqual([
      `Tentukan sifat larutan! ${read3}`,
    ]);
  }
  expect(read(table("1. Tentukan sifatnya!"), "2. Apa?")).toEqual([
    `Tentukan sifatnya! ${read3}`,
    "unread: Apa?",
  ]);
});

/** platform/staff-interface/questions#Answers in a column of their own */
test("a column of answers beside the statements answers them, and is none to choose", () => {
  const right = "Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah";
  for (const [heads, one, two] of [
    ["Pernyataan | Benar | Salah | Kunci", " | | B", " | | S"],
    ["Pernyataan | Benar | Salah | Jawaban", " | | Benar", " | | Salah"],
    ["Pernyataan | Benar/Salah", "Benar", "Salah"],
    ["Pernyataan | Benar/Salah", "B", "S"],
    ["Pernyataan | Kunci", "Benar", "Salah"],
  ] as const) {
    expect(
      read(rows("1. Tentukan!", heads, `Satu. | ${one}`, `Dua. | ${two}`)),
      heads,
    ).toEqual([right]);
  }
  for (const heads of ["No | Pernyataan | B/S", "No | Pernyataan | Kunci"]) {
    expect(
      read(rows("1. Tentukan!", heads, "1 | Satu. | B", "2 | Dua. | S")),
      heads,
    ).toEqual(["Tentukan! | B/S | Satu. B, Dua. S"]);
  }
  expect(
    read(rows("1. Judge!", "Statement | T/F", "One. | T", "Two. | F")),
  ).toEqual(["Judge! | T/F | One. T, Two. F"]);
  // A tick that says otherwise leaves the statement open.
  expect(
    read(
      rows(
        ...["1. Tentukan!", "Pernyataan | Benar | Salah | Kunci"],
        ...["Satu. | v | | S", "Dua. | | v | S"],
      ),
    ),
  ).toEqual(["Tentukan! | Benar/Salah | Satu. ?, Dua. Salah"]);
  // Other letters are those of options, and so may "B" be beside a question.
  for (const [head, one, two] of [
    ["Pernyataan", "A", "C"],
    ["Soal", "B", "B"],
  ] as const) {
    expect(
      read(
        "1. Mana?",
        rows(`No | ${head} | Kunci`, `1 | Satu. | ${one}`, `2 | Dua. | ${two}`),
      ).filter((block) => !block.startsWith("unread: ")),
    ).toEqual([]);
  }
});

test("a question behind numbered statements is none of these, though its number goes on from theirs", () => {
  expect(
    read(
      rows(
        ...["2. Tentukan!", "No | Pernyataan | Benar | Salah"],
        ...["1. | Satu. | v | ", "2. | Dua. | | v", "3. | Mana?"],
      ),
      ...["A. Bogor", "B. Bandung", "Kunci: B"],
    ),
  ).toEqual([
    "Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah",
    "Mana? | A Bogor, B Bandung | B",
  ]);
});

/** platform/staff-interface/questions#Table of a sheet */
test("a table of a sheet ends where something else begins beneath it", () => {
  const sheet = (...written: readonly string[]) =>
    rows(
      ...written.map((row) => {
        const missing = 5 - row.split("|").length;
        return `${row}${" | ".repeat(missing)}`;
      }),
    );
  const statements = "Tentukan! | Benar/Salah | Satu. Benar, Dua. Salah";
  const mana = "Mana? | A Bogor, B Bandung | B";
  const table = ["1. Tentukan!", "Pernyataan | Benar | Salah"];
  const ticked = [...table, "Satu. | v", "Dua. | | v"];
  const asked = ["2. Mana?", "A. Bogor", "B. Bandung", "Kunci: B"];
  for (const written of [
    [...table, "Satu.", "Dua.", "Kunci: B, S", ...asked],
    [...ticked, ...asked],
    [...ticked, "", ...asked],
  ]) {
    expect(read(sheet(...written))).toEqual([statements, mana]);
  }
  expect(read(sheet(...ticked, "2. Tentukan!", ...ticked.slice(1)))).toEqual([
    statements,
    statements,
  ]);
  // The words above headings that come again are of the next question.
  expect(
    read(sheet(...ticked, "Tentukan!", ...ticked.slice(1))).slice(0, 1),
  ).toEqual([statements]);
  // The number of a question may stand in a column of its own.
  for (const stop of ["", "."]) {
    expect(
      read(
        sheet(
          ...[`1${stop} | Tentukan!`, " | Pernyataan | Benar | Salah"],
          ...[" | Satu. | v", " | Dua. | | v"],
          ...[
            `2${stop} | Mana?`,
            " | A. Bogor",
            " | B. Bandung",
            " | Kunci: B",
          ],
        ),
      ),
    ).toEqual([statements, mana]);
    expect(
      read(
        sheet(
          ...[`1${stop} | Tentukan!`, " | No | Pernyataan | Benar | Salah"],
          ...[" | 1 | Satu. | v", " | 2 | Dua. | | v", `2${stop} | Mana?`],
          ...[" | A. Bogor", " | B. Bandung", " | Kunci: B"],
        ),
      ),
    ).toEqual([statements, mana]);
  }
});

test("a cell of a sheet that has lines or quotation marks stands in its row, and a quoted line keeps its marks", () => {
  expect(
    read(
      rows(
        ...["1. Tentukan! | | ", "Pernyataan | Benar | Salah"],
        ...['"Uap air\nadalah ""gas""." | v | ', '"Es" dingin. | | v'],
      ),
    ),
  ).toEqual([
    'Tentukan! | Benar/Salah | Uap air adalah "gas". Benar, "Es" dingin. Salah',
  ]);
  expect(
    read("1. Siapa berkata:", '"Merdeka', 'atau mati!"', "A. Ani", "B. Budi"),
  ).toEqual(['Siapa berkata:\n"Merdeka\natau mati!" | A Ani, B Budi | ?']);
});

/** platform/staff-interface/questions#Options in a row of a sheet */
test("a row of options heads no table", () => {
  expect(
    read(
      rows(
        ...["1. Mana? | | ", "A. Bogor | B. Bandung | C. Bekasi"],
        ...["Kunci: B | | ", "2. Apa? | | ", "A. Es | B. Uap | C. Air"],
        "Kunci: C | | ",
      ),
    ),
  ).toEqual([
    "Mana? | A Bogor, B Bandung, C Bekasi | B",
    "Apa? | A Es, B Uap, C Air | C",
  ]);
});
