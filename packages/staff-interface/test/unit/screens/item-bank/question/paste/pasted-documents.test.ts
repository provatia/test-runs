/** What the HTML that a program copies says, and the pictures in it. */
import { expect, test } from "vitest";

import { blocksOf } from "../../../../../../src/screens/item-bank/question/paste/reading/reading.ts";
import { BLUE, held, pasted, read, RED, told } from "./told.ts";

/** `lines`, a paragraph each. */
const paragraphs = (...lines: readonly string[]) =>
  lines.map((line) => `<p class=MsoNormal>${line}</p>`).join("\n");

/** A table of `rows`, whose cells a `|` parts. */
const table = (...rows: readonly string[]) =>
  `<table>${rows
    .map((cells) => `<tr><td>${cells.split("|").join("</td><td>")}</td></tr>`)
    .join("")}</table>`;

/** A table with one row of `cells`. */
const row = (...cells: readonly string[]) => table(cells.join("|"));

/** `words` in the font `font`, as Word sets a sign that it inserts. */
const signed = (font: string, words: string) =>
  `<span style='font-family:${font};mso-ascii-font-family:Aptos;mso-char-type:symbol;mso-symbol-font-family:${font}'><span style='mso-char-type:symbol;mso-symbol-font-family:${font}'>${words}</span></span>`;

/** The words of an item of a list as Word copies them, behind their number. */
const listed = (head: string, words: string) =>
  `<![if !supportLists]><span><span style='mso-list:Ignore'>${head}<span style='font:7.0pt "Times New Roman"'>&nbsp;&nbsp;&nbsp;&nbsp; </span></span></span><![endif]>${words}`;

/**
 * A picture as Word copies it, whose HTML has it by the address `source`, or a
 * shape that it draws.
 */
const byWord = (
  drawn: "imagedata" | "oval",
  alt = "",
  source = "file:///a.png",
) =>
  `<!--[if gte vml 1]><v:shape><v:${drawn} src="file:///a.png"/></v:shape><![endif]--><![if !vml]><img src="${source}" alt="${alt}"><![endif]>`;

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

/** What `pictures` hold, in base 64. */
async function bytesOf(pictures: ReturnType<typeof pasted>["pictures"]) {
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
    "1. Which is this? / # / A. Venus / B. Mars",
    "1. Which is this? / [picture 1] / A. Venus / B. Mars",
  ],
  [
    "among the words of a line",
    "1. Is # the sign of Mars? / A. # Yes / B. No # / C. This (#), or none",
    "1. Is [picture 1] the sign of Mars? / A. [picture 2] Yes / B. No [picture 3] / C. This ( [picture 4]), or none",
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
  const lines = document.replaceAll("#", held(RED)).split(" / ");
  expect(
    pasted(paragraphs(...lines))
      .text.split("\n")
      .join(" / "),
  ).toBe(marked);
});

/** platform/staff-interface/questions#Picture that a browser copies as its description */
test("what a browser copies in the place of a picture is no text, and describes the picture", () => {
  const { text, pictures } = pasted(
    paragraphs(
      ...["1. Which has three sides?", held(RED, "A red  dot")],
      ...[`A. ${held(BLUE, "Triangle")}`, `B. ${held(BLUE, "shapes/3.png")}`],
    ),
    { text: "1. Which has three sides?\n\nA red  dot\n\nA. Triangle\n\nB. " },
  );
  expect(text).toBe(
    "1. Which has three sides?\n[picture 1]\nA. [picture 2]\nB. [picture 3]",
  );
  expect(pictures.map(({ alt }) => alt)).toEqual([
    "A red dot",
    "Triangle",
    null,
  ]);
});

/** platform/staff-interface/questions#Options that are pictures */
test("options that are pictures alone are read beside one another and in a table", () => {
  const cells = ["A", "B", "C"].map((letter) => [`${letter}.`, held(RED)]);
  for (const options of [
    paragraphs(cells.map((cell) => cell.join(" ")).join(" ")),
    row(...cells.map((cell) => cell.join(" "))),
    cells
      .map((cell) => row(...cell))
      .join("")
      .replaceAll("</table><table>", ""),
  ]) {
    const { text } = pasted(
      paragraphs("1. Which has three sides?") +
        options +
        paragraphs("Kunci: A"),
    );
    expect(blocksOf(text, () => true).map(told), text).toEqual([
      "Which has three sides? | A [picture 1], B [picture 2], C [picture 3] | A",
    ]);
  }
});

test("the cells of a spreadsheet keep their pictures, their lines, and the empty ones", () => {
  const cells = [`Which "one"?<br>${held(RED)}`, "A. Io", held(RED), "", "B"];
  expect(pasted(row(...cells)).text).toBe(
    '"Which ""one""?\n[picture 1]"\tA. Io\t[picture 2]\t\tB',
  );
});

/** platform/staff-interface/questions#Picture that stands small on its page */
test("the bytes of a picture come from the HTML, and from the RTF beside it for a word processor, where that has each of them", async () => {
  const [small, shape, last] = [
    byWord("imagedata", "A red\n dot", `data:image/png;base64,${BLUE}`),
    byWord("oval"),
    byWord("imagedata", "a.png"),
  ];
  const html = paragraphs("1. Which?", small, shape, last, "A. Io", "B. Mars");
  const { text, pictures } = pasted(html, { rtf: inRtf(RED, BLUE) }, 7);
  expect(text).toBe(
    "1. Which?\n[picture 7]\n[picture]\n[picture 8]\nA. Io\nB. Mars",
  );
  expect(pictures).toMatchObject([
    { number: 7, alt: "A red dot", file: { type: "image/png" } },
    { number: 8, alt: null, file: { type: "image/png" } },
  ]);
  expect(await bytesOf(pictures)).toEqual([RED, BLUE]);
  // What its HTML holds is as small as it is shown on the page.
  for (const rtf of ["", inRtf(RED)]) {
    expect(pasted(html, { rtf })).toMatchObject({
      text: "1. Which?\n[picture]\n[picture]\n[picture]\nA. Io\nB. Mars",
      pictures: [],
    });
  }
  const { pictures: own } = pasted(held(BLUE, "Neptune"), { rtf: inRtf(RED) });
  expect(own).toMatchObject([{ alt: "Neptune" }]);
  expect(await bytesOf(own)).toEqual([BLUE]);
});

/** platform/staff-interface/questions#Picture that cannot be read */
test("a picture whose bytes are not there is named beside its question, also where it stands behind the answer of another", () => {
  const first = ["1. Red?", "A. Venus", "B. Mars", "Answer: B"];
  const second = ["A. Earth", "B. Mars", "Answer: A"];
  for (const source of [
    "https://pictures.example/a.png",
    "blob:https://pictures.example/1",
    "data:image/gif;base64,R0lGODlhAQABAAAAACw=",
    "data:image/png;base64,%",
  ]) {
    const picture = `<img src="${source}">`;
    for (const lines of [
      [...first, "2. Which?", picture, ...second],
      [...first, picture, "2. Which?", ...second],
    ]) {
      const { text, pictures } = pasted(paragraphs(...lines));
      expect(pictures).toEqual([]);
      expect(read(text)).toEqual([
        "Red? | A Venus, B Mars | B",
        "Which? | A Earth, B Mars | A | picture",
      ]);
    }
  }
});

/** A formula as Word copies it, with the picture that it shows of it. */
const formula = (markup: string) =>
  `<!--[if gte msEquation 12]><m:oMath>${markup}</m:oMath><![endif]--><![if !msEquation]><span><!--[if gte vml 1]><v:shape><v:imagedata src="file:///b.emz"/></v:shape><![endif]--><![if !vml]><img src="data:image/emf;base64,/9j/"><![endif]></span><![endif]>`;

/** A run of `words` in a formula, slanted as Word writes it. */
const run = (words: string) =>
  `<i style='mso-bidi-font-style:normal'><span style='font-family:"Cambria Math",serif'><m:r>${words}</m:r></span></i>`;

/** platform/staff-interface/questions#Formula of a word processor */
test("a formula stands on one line, and is named beside its question", () => {
  const third = `<m:f><m:fPr><span><m:ctrlPr></m:ctrlPr></span></m:fPr><m:num>${run("1")}</m:num><m:den>${run("3")}</m:den></m:f>`;
  for (const [one, picture] of [
    [formula(third), byWord("imagedata")],
    ["<math><mfrac><mn>1</mn><mn>3</mn></mfrac></math>", held(RED)],
  ] as const) {
    const { text, pictures } = pasted(
      paragraphs(
        ...[`1. Is it ${one}, or`, picture],
        ...[`A. ${one}`, "B. 2", "Jawaban: A"],
      ),
      { rtf: inRtf(RED) },
    );
    expect(text.split("\n")[0]).toBe("1. Is it 1/3 [formula], or");
    expect(pictures).toHaveLength(1);
    expect(blocksOf(text, () => true).map(told)).toEqual([
      "Is it 1/3, or\n[picture 1] | A 1/3, B 2 | A | formula",
    ]);
  }
});

const X = run("x");
const TWO = run("2");
test.each([
  ["10x+5=0", run("1") + run("0") + X + run("+5=0")],
  [
    "(x+2)/(2x)",
    `<m:f><m:num>${X}${run("+2")}</m:num><m:den>${TWO}${X}</m:den></m:f>`,
  ],
  [
    "x; 2",
    `<m:f><m:fPr><m:type m:val="noBar"/></m:fPr><m:num>${X}</m:num><m:den>${TWO}</m:den></m:f>`,
  ],
  [
    "√(x+2)",
    `<m:rad><m:radPr><m:degHide m:val="on"/></m:radPr><m:deg></m:deg><m:e>${X}${run("+2")}</m:e></m:rad>`,
  ],
  ["∛x", `<m:rad><m:deg>${run("3")}</m:deg><m:e>${X}</m:e></m:rad>`],
  ["x²", `<m:sSup><m:e>${X}</m:e><m:sup>${TWO}</m:sup></m:sSup>`],
  ["x₂", `<m:sSub><m:e>${X}</m:e><m:sub>${TWO}</m:sub></m:sSub>`],
  [
    "x₂³",
    `<m:sSubSup><m:e>${X}</m:e><m:sub>${TWO}</m:sub><m:sup>${run("3")}</m:sup></m:sSubSup>`,
  ],
  [
    "²x",
    `<m:sPre><m:sub></m:sub><m:sup>${TWO}</m:sup><m:e>${X}</m:e></m:sPre>`,
  ],
  [
    "∑ᵢ₌₁² x",
    `<m:nary><m:naryPr><m:chr m:val="∑"/></m:naryPr><m:sub>${run("i=1")}</m:sub><m:sup>${TWO}</m:sup><m:e>${X}</m:e></m:nary>`,
  ],
  ["∫ x", `<m:nary><m:sub></m:sub><m:sup></m:sup><m:e>${X}</m:e></m:nary>`],
  ["sin x", `<m:func><m:fName>${run("sin")}</m:fName><m:e>${X}</m:e></m:func>`],
  [
    "lim_(x→2) x",
    `<m:func><m:fName><m:limLow><m:e>${run("lim")}</m:e><m:lim>${run("x→2")}</m:lim></m:limLow></m:fName><m:e>${X}</m:e></m:func>`,
  ],
  ["x²", `<m:limUpp><m:e>${X}</m:e><m:lim>${TWO}</m:lim></m:limUpp>`],
  ["x\u0302", `<m:acc><m:e>${X}</m:e></m:acc>`],
  [
    "x\u0305",
    `<m:bar><m:barPr><m:pos m:val="top"/></m:barPr><m:e>${X}</m:e></m:bar>`,
  ],
  ["x\u0332", `<m:bar><m:e>${X}</m:e></m:bar>`],
  [
    "[x|2]",
    `<m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/></m:dPr><m:e>${X}</m:e><m:e>${TWO}</m:e></m:d>`,
  ],
  [
    "(x 2; 2 x)",
    `<m:d><m:e><m:m><m:mr><m:e>${X}</m:e><m:e>${TWO}</m:e></m:mr><m:mr><m:e>${TWO}</m:e><m:e>${X}</m:e></m:mr></m:m></m:e></m:d>`,
  ],
  ["x; 2", `<m:eqArr><m:e>${X}</m:e><m:e>${TWO}</m:e></m:eqArr>`],
])("a word processor's formula reads %s on one line", (line, markup) => {
  expect(pasted(paragraphs(formula(markup))).text).toBe(`${line} [formula]`);
});

/** platform/staff-interface/questions#List of a web page */
test("the items of a list have the number or the letter that it shows where a browser copies them without", () => {
  const html = `<ol start="6"><li><p>Which is red?</p><ol type="A"><li>Venus</li><li>Mars</li></ol></li><li>Which are true?<ol type="I"><li>Mars is red.</li><li>Venus is blue.</li></ol><ol style="list-style-type: lower-alpha"><li>I</li><li>I and II</li></ol></li><li value="9">Why?</li><li><ol type="a"><li>How?</li></ol></li></ol><ol style="list-style: none"><li>That is</li></ol><ul><li>all.</li></ul>`;
  expect(pasted(html).text.split("\n")).toEqual([
    ...["6. Which is red?", "A. Venus", "B. Mars", "7. Which are true?"],
    ...["I. Mars is red.", "II. Venus is blue.", "a. I", "b. I and II"],
    ...["9. Why?", "a. How?", "That is", "all."],
  ]);
});

/** platform/staff-interface/questions#Letters that a program copies as numbers */
test("a list has the letters that its document shows, and goes on from the number that a program copies with it", () => {
  const { text } = pasted(
    `<ol><li>Which is red?</li></ol><ol style="list-style-type:upper-alpha"><li>Venus</li></ol><ol style="list-style-type:upper-alpha"><li>Mars</li><li>1 of them</li></ol><ol><li>Why?</li></ol>`,
    { text: "7. Which is red?\n1. Venus\n2. Mars\n3. 1 of them\n8. Why?" },
  );
  expect(text.split("\n")).toEqual([
    ...["7. Which is red?", "A. Venus", "B. Mars", "C. 1 of them", "8. Why?"],
  ]);
});

test("the items of a word processor's list have its numbers and letters, whatever begins their words, and no bullet but one that marks an answer", () => {
  const { text } = pasted(
    paragraphs(
      ...[listed("1.", "Which makes yoghurt?"), listed("A.", "E. coli")],
      ...[
        listed("B.", "L. bulgaricus"),
        listed(signed("Symbol", "·"), "Kunci: B"),
      ],
      ...[listed("o", "Second"), listed(signed("Wingdings", "ü"), "Third")],
    ),
    { text: "\tWhich makes yoghurt?\n\tE. coli\n\tL. bulgaricus\n\tKunci: B" },
  );
  expect(text.split("\n")).toEqual([
    ...["1. Which makes yoghurt?", "A. E. coli", "B. L. bulgaricus"],
    ...["Kunci: B", "Second", "✓ Third"],
  ]);
});

/** platform/staff-interface/questions#Powers and molecules */
test("what a document raises or lowers is written so, wherever it stands, and a line that it raises as a whole is not", () => {
  for (const [sup, sub, end] of [
    ["<sup>", "<sub>", ["</sup>", "</sub>"]],
    ...[
      [
        `<span style="font-size:0.6em;vertical-align:super;">`,
        `<span style="vertical-align:sub">`,
        ["</span>", "</span>"],
      ] as const,
    ],
  ] as const) {
    const [up, down] = end;
    const lines = [
      `1. An area of 5 m${sup}2${up} holds 3,2 x 10${sup}-4${up} g of`,
      `A. H${sub}2${down}O, at 20 ${sup}o${up}C`,
      ...[`B. ${sup}14${up}C`, `C. x${sup}a+b${up}`, `D. ${sup}none${up}`],
    ];
    expect(pasted(paragraphs(...lines)).text.split("\n")).toEqual([
      "1. An area of 5 m² holds 3,2 x 10⁻⁴ g of",
      ...["A. H₂O, at 20 °C", "B. ¹⁴C", "C. x[sup]a+b[/sup]", "D. none"],
    ]);
  }
});

/** platform/staff-interface/questions#Words deleted in a review */
test("what a review deletes, what is hidden, and a comment are no text", () => {
  expect(
    pasted(
      `${paragraphs(
        `1. Bumi <span class=msoDel><del>tidak </del></span>bulat.<span style='display:none;mso-hide:all'> (Benar)</span><span class=MsoCommentReference>[A1]</span>`,
      )}<div style='mso-element:comment-list'><p>Salah!</p></div>`,
    ).text,
  ).toBe("1. Bumi bulat.");
});

/** platform/staff-interface/questions#Signs of the font Symbol */
test("a sign that only its font draws is the character that Unicode has for it, and one that Unicode has none for is named", () => {
  const { text } = pasted(
    paragraphs(
      `1. Hambatannya 10 ${signed("Symbol", "W")}, dan 5 ${signed("Symbol", "\uf0a3")} 7?`,
      `A. <font face="Wingdings">à</font> air`,
      `B. ${signed("Symbol", "\uf0e6")} <span style="font-family:'Segoe UI Symbol'">W</span>`,
    ),
  );
  expect(text).toBe("1. Hambatannya 10 Ω, dan 5 ≤ 7?\nA. → air\nB. \uf0e6 W");
  expect(read(text)).toEqual([
    "Hambatannya 10 Ω, dan 5 ≤ 7? | A → air, B W | ? | formula",
  ]);
});

test("the space of a font that draws signs and the euro sign of Symbol are no formula", () => {
  const { text } = pasted(
    paragraphs(
      `1. Jika ${signed("Symbol", "\uf061\uf020\uf03d\uf020\uf062")}, berapa?`,
      `A. ${signed("Symbol", "\uf0a0")}5${signed("Symbol", "&nbsp;")}saja`,
      `B. ${signed("Wingdings", "\uf0e0\uf020")}air${signed("Wingdings 3", "\uf020")}laut`,
    ),
  );
  expect(text).toBe("1. Jika α = β, berapa?\nA. €5 saja\nB. → air laut");
  expect(pasted("", { text: "1. Berapa\uf020α?" }).text).toBe("1. Berapa α?");
  expect(read(text)).toEqual([
    "Jika α = β, berapa? | A €5 saja, B → air laut | ?",
  ]);
});

test("a text alone is pasted as it is, but for the signs that are certain without their font", () => {
  const copied =
    "1. Which is this?\n\ufffc\nA. Venus\t\uf0fc\nB. Mars\t\uf0fb\n\uf0b7\tSo.";
  expect(pasted("", { text: copied }).text).toBe(
    "1. Which is this?\n[picture]\nA. Venus\t✓\nB. Mars\t✗\n•\tSo.",
  );
});

test("a browser that copies no style leaves what stands apart to its plain text, unless something else would be lost", () => {
  const html = `<div>1. Red? <span class="a">A. Io</span> <span class="a">B. Mars</span></div>`;
  const text = "1. Red?\nA. Io\nB. Mars";
  expect(pasted(html, { text }).text).toBe(text);
  expect(pasted(html + held(RED), { text }).text).toBe(
    "1. Red? A. Io B. Mars\n[picture 1]",
  );
  const apart = html.replaceAll('class="a"', 'style="display: block"');
  expect(pasted(apart).text).toBe(text);
});

test("spaces and line ends are shown as the document sets them", () => {
  expect(
    pasted(
      `<div>One\n   line<br>and <b>\n another</b><br></div><pre>Kept\n  so</pre><div style="white-space: pre-wrap">a\tb<span style="white-space: normal">\n c</span></div><p>&nbsp;</p><p>End<span style='mso-tab-count:2'>   </span>.</p>`,
    ).text,
  ).toBe("One line\nand [b]another[/b]\nKept\nso\na\tb c\n\nEnd\t\t.");
});

/** platform/staff-interface/questions#Table of figures */
test("a table is named where it stood, unless it sets out options or an explanation, or is all that is copied", () => {
  const asked = paragraphs("1. Which mass is this?", "&nbsp;");
  const options = paragraphs("A. Venus", "B. Mars");
  for (const cells of [
    ["Mars", "0.642"],
    ["Istilah", "Penjelasan"],
    ["E. coli", "S. cerevisiae"],
  ]) {
    expect(pasted(asked + row(...cells) + options).text).toBe(
      "1. Which mass is this? [table]\nA. Venus\nB. Mars",
    );
  }
  expect(pasted(asked + row("A. Venus", "B. Mars")).text).toBe(
    "1. Which mass is this?\n\nA. Venus\tB. Mars",
  );
  expect(pasted(options + row("Pembahasan: Rust.", "Kunci")).text).toBe(
    "A. Venus\nB. Mars\nPembahasan: Rust.\tKunci",
  );
  expect(pasted(row("Red?", "Venus", "Mars", "B")).text).toBe(
    "Red?\tVenus\tMars\tB",
  );
});

/** platform/staff-interface/questions#Keys in a table of a document */
test("a table of keys behind the questions answers them, in columns and in rows", () => {
  const asked = [1, 2, 3].flatMap((number) => [
    `${number}. Ask ${number}?`,
    ...["A. Venus", "B. Mars", "C. Io"],
  ]);
  const answered = (...right: readonly string[]) =>
    right.map(
      (each, index) => `Ask ${index + 1}? | A Venus, B Mars, C Io | ${each}`,
    );
  for (const keys of [
    ["No|Kunci", "1|B", "2|A", "3|C"],
    ["1.|<b>B</b>", "2.|<b>A</b>", "3.|<b>C</b>"],
    ["No|Jawaban|Skor", "1|B|2", "2|A|2", "3|C|1"],
    ["No|Kunci|No|Kunci", "1|B|3|C", "2|A||"],
    ["1. B|2. A|3. C"],
    [`No. Soal${"|Jawaban|No. Soal".repeat(3)}|Jawaban`, "1|B|2|A|3|C||"],
    ["No|1|2|3", "Kunci|B|A|C"],
    ["1|2|3|", "B|A|C|"],
    ["Nomor Soal|1|2", "Kunci Jawaban|B|A", "Nomor Soal|3|", "Kunci|C|"],
  ]) {
    const { text } = pasted(paragraphs(...asked) + table(...keys));
    expect(blocksOf(text).map(told)).toEqual(answered("B", "A", "C"));
  }
  // None is of a number by its place, and figures are no keys.
  for (const figures of [
    ["No|1|2|3", "Kunci|B||C"],
    ["No|1|2|", "Kunci||B|A"],
    ["x|1|2|3", "y|B|A|C"],
    ["No|Variabel|Nilai", "1|a|5", "2|b|7", "3|c|9"],
  ]) {
    const { text } = pasted(paragraphs(...asked) + table(...figures));
    expect(blocksOf(text).map(told)).toEqual(answered("?", "?", "? | table"));
  }
});
