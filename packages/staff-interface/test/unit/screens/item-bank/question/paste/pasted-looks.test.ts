/** How words look in a pasted document, and what of it a question keeps. */
import { expect, test } from "vitest";

import { paragraphsOf } from "../../../../../../src/screens/item-bank/question/paste/plain-question.ts";
import { blocksOf } from "../../../../../../src/screens/item-bank/question/paste/reading/reading.ts";
import { pasted, read, told } from "./told.ts";

/** A look, by the letter of its mark, or what it is where it has none. */
type Look = "b" | "i" | "u" | "strike" | "red" | "yellow";

/** Words, and the looks that a program gives them. */
type Run = readonly [words: string, ...looks: readonly Look[]];

/** The styles of a look, in CSS. */
const STYLES: Readonly<Record<Look, string>> = {
  b: "font-weight:700",
  i: "font-style:italic",
  u: "text-decoration:underline",
  strike: "text-decoration:line-through",
  red: "color:#ff0000",
  yellow: "background-color:#ffff00",
};

/** The element of each look, or else its style, around `words`. */
function within(
  words: string,
  looks: readonly Look[],
  elements: Readonly<Partial<Record<Look, readonly [string, string]>>>,
): string {
  return looks.reduce((inner, look) => {
    const [before, behind] = elements[look] ?? [
      `<span style='${STYLES[look]}'>`,
      "</span>",
    ];
    return before + inner + behind;
  }, words);
}

const cellsOf = (rows: readonly (readonly string[])[]) =>
  rows
    .map((row) => `<tr>${row.map((cell) => `<td>${cell}</td>`).join("")}</tr>`)
    .join("\n");

/**
 * What each program copies of lines, each of which has some runs. Word and
 * Google Docs are after published captures of their clipboards; LibreOffice
 * Writer after the elements of its HTML; and Excel after the classes by which
 * its web pages set a part of a cell.
 */
const PROGRAMS: Readonly<
  Record<string, (lines: readonly (readonly Run[])[]) => string>
> = {
  Word: (lines) =>
    `<html><head><style>\n<!--\n@font-face\n\t{font-family:Calibri;\n\tmso-font-charset:0;}\np.MsoNormal, li.MsoNormal, div.MsoNormal\n\t{mso-style-unhide:no;\n\tfont-size:11.0pt;\n\tfont-family:"Calibri",sans-serif;}\n-->\n</style></head><body lang=EN-US><!--StartFragment-->\n${lines
      .map(
        (runs) =>
          `<p class=MsoNormal><span lang=IN style='mso-ansi-language:IN'>${runs
            .map(([words, ...looks]) =>
              within(words, looks, {
                b: ["<b style='mso-bidi-font-weight:normal'>", "</b>"],
                i: ["<i style='mso-bidi-font-style:\nnormal'>", "</i>"],
                u: ["<u><span lang=IN>", "</span></u>"],
                strike: ["<s>", "</s>"],
                yellow: [
                  "<span style='background:yellow;mso-highlight:yellow'>",
                  "</span>",
                ],
              }),
            )
            .join("")}<o:p></o:p></span></p>`,
      )
      .join("\n\n")}\n<!--EndFragment--></body></html>`,
  "Google Docs": (lines) =>
    `<meta charset='utf-8'><b style="font-weight:normal;" id="docs-internal-guid-6aba46e4">${lines
      .map(
        (runs) =>
          `<p dir="ltr" style="line-height:1.38;margin-top:0pt;margin-bottom:0pt;">${runs
            .map(([words, ...looks]) => {
              const has = (look: Look, value: string, otherwise: string) =>
                looks.includes(look) ? value : otherwise;
              const lines = [
                has("u", "underline", ""),
                has("strike", "line-through", ""),
              ];
              return `<span style="font-size:11pt;font-family:Arial,sans-serif;color:${has("red", "#ff0000", "#000000")};background-color:${has("yellow", "#ffff00", "transparent")};font-weight:${has("b", "700", "400")};font-style:${has("i", "italic", "normal")};font-variant:normal;text-decoration:${lines.join(" ").trim() || "none"};vertical-align:baseline;white-space:pre-wrap;">${words}</span>`;
            })
            .join("")}</p>`,
      )
      .join("")}</b>`,
  "LibreOffice Writer": (lines) =>
    `<html><head><style type="text/css">p { line-height: 115%; margin-bottom: 0.25cm; background: transparent }</style></head><body lang="id-ID" link="#000080" dir="ltr">${lines
      .map(
        (runs) =>
          `<p style="line-height: 100%; margin-bottom: 0cm">\n${runs
            .map(([words, ...looks]) =>
              within(words, looks, {
                b: ["<b>", "</b>"],
                i: ["<i>", "</i>"],
                u: ["<u>", "</u>"],
                strike: ["<strike>", "</strike>"],
                red: ['<font color="#ff0000">', "</font>"],
                yellow: ['<span style="background: #ffff00">', "</span>"],
              }),
            )
            .join("")}</p>`,
      )
      .join("\n")}</body></html>`,
  "a cell of Excel": (lines) =>
    `<html><head><style>\n<!--table\n\t{mso-displayed-decimal-separator:"\\.";}\n.font5\n\t{color:black;\n\tfont-size:11.0pt;\n\tfont-weight:400;\n\tfont-style:normal;\n\ttext-decoration:none;}\n${(
      Object.keys(STYLES) as Look[]
    )
      .map(
        (look) =>
          `.font${look}\n\t{color:black;\n\tfont-family:Calibri, sans-serif;\n\tmso-font-charset:0;\n\ttext-decoration:none;\n\t${STYLES[look]};}`,
      )
      .join(
        "\n",
      )}\n.xl65\n\t{color:black;\n\tfont-weight:400;\n\twhite-space:normal;}\n-->\n</style></head><body><table border=0 cellpadding=0><!--StartFragment-->${cellsOf(
      [
        lines.map((runs) =>
          runs
            .map(([words, ...looks]) =>
              looks.reduce(
                (inner, look) => `<font class="font${look}">${inner}</font>`,
                words,
              ),
            )
            .join(""),
        ),
      ],
    ).replaceAll(
      "<td>",
      "<td class=xl65>",
    )}<!--EndFragment--></table></body></html>`,
};

/** `text` with each cell of a row on a line of its own. */
const cellsApart = (text: string) => text.replaceAll("\t", "\n");

/** platform/staff-interface/questions#Underlined word of a document */
test.for(Object.entries(PROGRAMS))(
  "words keep their look in a question and an option from %s, and what it cannot have is named",
  ([, copied]) => {
    const { text } = pasted(
      copied([
        [["The word closest to "], ["rapid", "u"], [" in line 2"]],
        [["very "], ["slow", "b", "i"]],
        [["quick"]],
        [["not "], ["late", "red"], [" or "], ["old", "strike"]],
        [["still "], ["there", "yellow"]],
      ]),
    );
    expect(cellsApart(text)).toBe(
      [
        "The word closest to [u]rapid[/u] in line 2",
        "very [b][i]slow[/i][/b]",
        "quick",
        "not [colour]late[/colour] or [strike]old[/strike]",
        "still [colour]there[/colour]",
      ].join("\n"),
    );
  },
);

/** platform/staff-interface/questions#Underlined word of a document */
test("candidates see the words between marks with their look", () => {
  expect(
    paragraphsOf("a [u]b[/u] [b]c [i]d[/i][/b] < 2[sup]n+1[/sup]\nx [b]y", {}),
  ).toBe(
    '<p>a <span class="qti-underline">b</span> <strong>c <em>d</em></strong> &lt; 2<sup>n+1</sup></p><p>x [b]y</p>',
  );
});

/**
 * platform/staff-interface/questions#Words in a colour
 * platform/staff-interface/questions#Right option in bold
 */
test("a look on a part of a question, an option, or an explanation is of it, and one on the whole is none", () => {
  expect(
    read(
      "[b]1. The [u]number[/u] of students [u]are[/u] rising.[/b]",
      "A. h[u]ea[/u]t",
      "[b]B. Mars[/b]",
      "C. [i]E. coli[/i] lives",
      "D. [u]number of[/u] [u]students[/u], too",
      "Pembahasan: karena [colour]number[/colour] satu.",
      "2. [i]Kota mana?[/i]",
      "A. [strike]Bali[/strike] Bogor",
      "[colour]B. Bandung[/colour]",
      "[b]Jawaban:[/b] [b]B[/b]",
      "3. Kata [warna]merah[/warna] berarti?",
      "[b]A.[/b] satu [b]B.[/b] d[b]u[/b]a",
      "Kunci: [colour]B[/colour]",
    ),
  ).toEqual([
    "The [u]number[/u] of students [u]are[/u] rising. | A h[u]ea[/u]t, B Mars, C [i]E. coli[/i] lives, D [u]number of[/u] [u]students[/u], too | ? | \u2192 karena number satu. | color",
    "Kota mana? | A Bali Bogor, B Bandung | B | strike",
    "Kata merah berarti? | A satu, B d[b]u[/b]a | B | color",
  ]);
});

/** platform/staff-interface/questions#Underlined word of a document */
test("a look is kept where the words may also head answers, behind a table of statements, and in a row of a spreadsheet", () => {
  expect(
    read(
      "1. Choose the [u]answer[/u]",
      "A. The [u]answer[/u] of a pupil",
      "B. a text that gives",
      "[u]penjelasan[/u] yang rinci",
      "2. Tentukan!",
      "Pernyataan\tBenar\tSalah",
      "Ikan [u]paus[/u] bernapas.\t\t",
      "Hiu mamalia.\t\t",
      "Jawaban: B, S",
      "3. Mana?",
      "A. ikan [u]paus[/u]",
      "B. [u]ikan[/u] hiu",
    ),
  ).toEqual([
    "Choose the [u]answer[/u] | A The [u]answer[/u] of a pupil, B a text that gives [u]penjelasan[/u] yang rinci | ?",
    "Tentukan! | Benar/Salah | Ikan [u]paus[/u] bernapas. Benar, Hiu mamalia. Salah",
    "Mana? | A ikan [u]paus[/u], B [u]ikan[/u] hiu | ?",
  ]);
  expect(
    read(
      "Soal\tA\tB\tKunci",
      "Arti [u]rapid[/u]?\tcepat\tlambat\tA",
      "Arti [u]slow[/u]?\tcepat\tla[b]m[/b]bat\tB",
    ),
  ).toEqual([
    "Arti [u]rapid[/u]? | A cepat, B lambat | A",
    "Arti [u]slow[/u]? | A cepat, B la[b]m[/b]bat | B",
  ]);
});

/** platform/staff-interface/questions#Underlined word of a document */
test("a look makes no line longer, by which those of a PDF are joined", () => {
  expect(
    read(
      "1. Which of the planets below is as red as iron",
      "that has rusted?",
      "A. Venus, whose clouds are [u]of[/u] [u]sulphuric[/u] [u]acid[/u]",
      "B. Mars, which was first seen by",
      "Galileo",
      "2. Which is blue?",
      "A. Io",
      "B. Neptune",
    ),
  ).toEqual([
    "Which of the planets below is as red as iron\nthat has rusted? | A Venus, whose clouds are [u]of[/u] [u]sulphuric[/u] [u]acid[/u], B Mars, which was first seen by Galileo | ?",
    "Which is blue? | A Io, B Neptune | ?",
  ]);
});

/** platform/staff-interface/questions#Underlined word of a document */
test("a look is kept in a line that each question repeats, and the foot of a page is left out with its own", () => {
  const three = ["1", "2", "3"];
  expect(
    read(
      ...three.flatMap((number) => [
        `${number}. Kalimat ${number}?`,
        "Pilih yang [u]salah[/u]!",
        "A. satu",
        "B. dua",
        `\u00a9 SMA [b]Provatia[/b] www.sma.example.id`,
      ]),
    ),
  ).toEqual(
    three.map(
      (number) =>
        `Kalimat ${number}?\nPilih yang [u]salah[/u]! | A satu, B dua | ?`,
    ),
  );
});

/** platform/staff-interface/questions#Underlined punctuation */
test("punctuation keeps its look behind a word, between words, and where each option has some, but spaces and a line have none", () => {
  const { text } = pasted(
    "<p>1. Ibu membeli apel<u>,</u> jeruk<u>; </u>dan mangga<u>.</u> Mana<u> </u>yang salah<u>____</u>?</p><p>A. apel<u>,</u> jeruk</p><p>B. apel <u>&ndash;</u> jeruk</p><p>C. <u>E.</u> coli\tD. <u>&ldquo;</u>apel&rdquo;</p>",
  );
  expect(text).toBe(
    "1. Ibu membeli apel[u],[/u] jeruk[u];[/u] dan mangga[u].[/u] Mana yang salah____?\nA. apel[u],[/u] jeruk\nB. apel [u]\u2013[/u] jeruk\nC. [u]E.[/u] coli\tD. [u]\u201c[/u]apel\u201d",
  );
  expect(read(text)).toEqual([
    "Ibu membeli apel[u],[/u] jeruk[u];[/u] dan mangga[u].[/u] Mana yang salah____? | A apel[u],[/u] jeruk, B apel [u]\u2013[/u] jeruk, C [u]E.[/u] coli, D [u]\u201c[/u]apel\u201d | ?",
  ]);
});

/** platform/staff-interface/questions#Underlined punctuation */
test("options that are punctuation alone have no look that all of them has, and one of a part is named where it is not kept", () => {
  expect(
    read(
      "1. Tanda mana?",
      "A. [u]:[/u]",
      "B. [u]?[/u]",
      "2. Tanda mana?",
      "A. : [u];[/u]",
      "B. ? [u],[/u]",
      "3. Kalimat mana?",
      "A. (1)",
      "B. (2[u])[/u]",
    ),
  ).toEqual([
    "Tanda mana? | A :, B ? | ?",
    "Tanda mana? | A : ;, B ? , | ? | look",
    "Kalimat mana? | A (1), B (2) | ? | look",
  ]);
});

/** platform/staff-interface/questions#Underlined word of a document */
test("a look on a letter of the key costs no question its own, nor gives it those of another that reads the same", () => {
  const asked = (question: string, key: string) => [
    question,
    "A. Mars",
    "B. Gold",
    "C. Rust",
    `Jawaban: A) Mars dan ${key} Rust`,
  ];
  expect(
    read(
      ...asked("1. Which hold [b]iron[/b]?", "[b]C)[/b]"),
      ...asked("1. [u]Which[/u] hold iron?", "C)"),
    ),
  ).toEqual([
    "Which hold [b]iron[/b]? | A Mars, B Gold, C Rust | A C",
    "[u]Which[/u] hold iron? | A Mars, B Gold, C Rust | A C",
  ]);
});

/** platform/staff-interface/questions#Look that could not be kept */
test("a question of which a look could not be kept is named", () => {
  expect(
    read(
      "1. Which?",
      "Jawaban yang [u]benar[/u]:",
      "A. Venus",
      "B. Mars",
      "2. [u]Why[/u] so?",
      "A. x",
      "B. y",
    ),
  ).toEqual([
    "Which?\nJawaban yang benar: | A Venus, B Mars | ? | look",
    "[u]Why[/u] so? | A x, B y | ?",
  ]);
});

/** platform/staff-interface/questions#Bold words that a line begins with */
test("no look changes what is read as a question, an option, or an answer", () => {
  const lines = [
    "1. Which is red?",
    "A. Venus B. Mars, C. Io",
    "Jawaban yang benar adalah B",
    "2. Kota mana?",
    "A. Bali",
    "B. Bogor",
    "Penjelasan: Bogor.",
    "Kunci: 2. A",
  ];
  const bare = read(...lines);
  expect(bare[0]).toMatch(/B$/);
  for (const name of ["b", "u", "colour"]) {
    const marked = lines.map((line) => `[${name}]${line}[/${name}]`);
    expect(read(...marked), name).toEqual(bare);
    const words = lines.map((line) =>
      line.replaceAll(/\S+/g, `[${name}]$&[/${name}]`),
    );
    expect(
      read(...words).map((each) =>
        each.replaceAll(/\[\/?u\]|\[\/?b\]| \| color$/g, ""),
      ),
      name,
    ).toEqual(bare);
  }
});

test("a mark without the other is of the words", () => {
  expect(read("1. a[b] = [i]?", "A. x[b]", "B. y[/i]")).toEqual([
    "a[b] = [i]? | A x[b], B y[/i] | ?",
  ]);
});

test("a link is not underlined for being one, and neither black nor a grey is a colour", () => {
  const { text } = pasted(
    `<style>a:link, span.MsoHyperlink {color:#0563C1; text-decoration:underline;}</style><p>1. See <a href="https://a.example/"><span style="color:#1155cc;text-decoration:underline"><u>this</u></span></a> <span style="color:windowtext">and</span> <span style="color:#222">that</span> <span style="background:white">now</span>?</p>`,
  );
  expect(text).toBe("1. See this and that now?");
});

/** platform/staff-interface/questions#Underlined room for a word */
test("spaces and tabs that are underlined leave their room, and one between two words is of their underline", () => {
  const { text } = pasted(
    "<p>1. Mars is <u><span style='mso-spacerun:yes'>\u00a0\u00a0\u00a0\u00a0 </span></u> and <u><span style='mso-tab-count:2'>\u00a0\u00a0\u00a0 </span></u>.</p><p>A.<span style='mso-tab-count:1'> </span><u>very</u><u> </u><u>red</u></p>",
  );
  expect(text).toBe("1. Mars is ____ and ____.\nA.\t[u]very red[/u]");
});

test("a power that Unicode has no characters for stands raised", () => {
  const { text } = pasted(
    "<p>1. 2<sup>ab+q</sup> is <u>x<sub>i,j</sub></u>?</p>",
  );
  expect(text).toBe("1. 2[sup]ab+q[/sup] is [u]x[sub]i,j[/sub][/u]?");
  expect(
    blocksOf([text, "A. m[sup]q[/sup] ab", "B. 2", "Answer: B"].join("\n")).map(
      told,
    ),
  ).toEqual([
    "2[sup]ab+q[/sup] is [u]x[sub]i,j[/sub][/u]? | A m[sup]q[/sup] ab, B 2 | B",
  ]);
});
