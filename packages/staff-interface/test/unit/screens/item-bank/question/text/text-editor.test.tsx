import "@provatia/tokens/tokens.css";
import "../../../../../../src/components/components.css";
import { WCAG_TAGS, wcagFindings } from "@provatia/browser-testing/wcag";
import axe from "axe-core";
import { beforeAll, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as WORDS } from "../../../../../../src/locales/english.ts";
import { ENGLISH as FORMULA } from "../../../../../../src/locales/formula-editor/english.ts";
import {
  formulaEditorStrings,
  textEditorStrings,
} from "../../../../../../src/locales/part-strings.ts";
import { ENGLISH } from "../../../../../../src/locales/text-editor/english.ts";
import {
  LINE_SCHEMA,
  readMarkup,
  TEXT_SCHEMA,
  writeMarkup,
} from "../../../../../../src/screens/item-bank/question/text/markup.ts";
import { mathmlOf } from "../../../../../../src/screens/item-bank/question/formula/convert.ts";
import {
  buttonOf,
  drawn,
  moveCursor,
  press,
  settle,
} from "../../../../../support.tsx";
import {
  beginFormula,
  choose,
  clipboard,
  compose,
  formulaField,
  MARK,
  paste,
  SELECT_ALL,
  show,
  UNDO,
} from "./support.tsx";

beforeAll(async () => {
  await textEditorStrings.load("en");
  await formulaEditorStrings.load("en");
});

/** Where the last letter of `field` ends on the page. */
function rangeOfEnd(field: HTMLElement): DOMRect {
  const range = document.createRange();
  range.selectNodeContents(field.lastElementChild ?? field);
  return range.getBoundingClientRect();
}

/** A picture as a file, as a clipboard holds a screenshot. */
function pictureFile(): DataTransfer {
  const held = new DataTransfer();
  held.items.add(new File(["a"], "mars.png", { type: "image/png" }));
  return held;
}

test.for([
  "<p>Which <strong>red</strong> planet, H<sub>2</sub>O?</p><p>a &lt; b</p>",
  '<p>The <strong>word <span class="qti-underline">rapid</span></strong> is <span xml:lang="fr">un <span class="qti-underline">mot</span></span></p>',
  "<ul><li>one</li><li>two<ol><li>three</li></ol></li></ul>",
  "<table><tbody><tr><th>Planet</th></tr><tr><td>Mars</td></tr></tbody></table>",
  "<p>one<br />two</p>",
  '<p>Half: <math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math>.</p>',
  "",
])("a text is written as it was read: %s", (markup) => {
  expect(writeMarkup(readMarkup(TEXT_SCHEMA, markup))).toBe(markup);
});

test("a line is written as it was read", () => {
  const line =
    '10 m/s<sup>2</sup> &amp; <em>more</em> <span class="qti-underline">now</span>';
  expect(writeMarkup(readMarkup(LINE_SCHEMA, line))).toBe(line);
});

/** platform/staff-interface/questions#Japanese composed */
test("a word composed by an input method and confirmed with Enter stands in the text once, in one paragraph", async () => {
  const { field, value } = show();
  field.focus();
  await compose(["か", "かせ", "かせい", "火星"], "火星");
  await expect.poll(value).toBe("<p>火星</p>");
  await compose(["ㅎ", "하", "한"], "한");
  await expect.poll(value).toBe("<p>火星한</p>");
});

/** platform/staff-interface/questions#Arabic question */
test("a text in Arabic runs from right to left, and what stands around it does not", () => {
  const { host, field } = show("<p>ما هو؟</p>", { language: "ar" });
  expect(getComputedStyle(field).direction).toBe("rtl");
  expect(field.lang).toBe("ar");
  expect(getComputedStyle(host).direction).toBe("ltr");
  const line = show("", { language: "ar-EG", isLine: true });
  expect(getComputedStyle(line.field).direction).toBe("rtl");
});

/** platform/staff-interface/questions#Sound in an Arabic question */
test("what the editor calls a part of a text is in the interface's language, in a text of another", () => {
  const { field } = show(
    '<div class="qti-layout-row">ما هو؟</div><audio src="a.mp3"></audio><video src="b.mp4"></video>',
    { language: "ar" },
  );
  expect(
    [...field.querySelectorAll("small")].map(({ lang, textContent }) => [
      lang,
      textContent,
    ]),
  ).toEqual([
    ["en", ENGLISH.kept],
    ["en", ENGLISH.sound],
    ["en", ENGLISH.video],
  ]);
});

/** platform/staff-interface/questions#Language that only a school knows */
test("a text in a language of private use is written from left to right, and its words are marked", async () => {
  const { field, made, host } = show("<p>Kala mai</p>", {
    language: "x-school",
    marks: "word",
  });
  expect(getComputedStyle(field).direction).toBe("ltr");
  expect(field.lang).toBe("x-school");
  await choose(field, 2, 2);
  press(buttonOf(host, MARK));
  await expect.poll(() => made.map(({ words }) => words)).toEqual(["Kala"]);
});

/** platform/staff-interface/questions#Paragraph of a word processor */
test("a paragraph of a word processor keeps its bold word and no colour, and its picture is said to be left out", async () => {
  const { host, field, value } = show();
  field.focus();
  paste(
    field,
    '<p class="MsoNormal" style="color:red">Mars is <b>red</b>.<img src="file:///C:/mars.png"></p><script>alert(1)</script>',
  );
  await expect.poll(value).toBe("<p>Mars is <strong>red</strong>.</p>");
  const status = host.querySelector("[role=status]");
  await expect.poll(() => status?.textContent).toBe(ENGLISH.leftOut.picture);
  paste(field, "<p>It is small.</p>");
  await expect.poll(() => status?.textContent).toBe("");
});

/** platform/staff-interface/questions#Underlined word and one in red */
test.for([
  ["an element", "<u>rapid</u>", '<span style="color:red">slow</span>'],
  [
    "a style",
    '<span style="text-decoration:underline">rapid</span>',
    '<span style="background-color:#ffff00">slow</span>',
  ],
  [
    "a class of a style sheet",
    '<style>.font5 {color:black; text-decoration:underline;}</style><font class="font5">rapid</font>',
    "<style>.font6 {color:#FF0000; text-decoration:none;}</style><font class=font6>slow</font>",
  ],
] as const)(
  "a word that another program underlines by %s stays underlined, and one in a colour loses it, which is said",
  async ([, underlined, colored]) => {
    const { host, field, value } = show();
    const status = () => host.querySelector("[role=status]")?.textContent;
    field.focus();
    paste(field, `<p>the word ${underlined}</p>`);
    await expect
      .poll(value)
      .toBe('<p>the word <span class="qti-underline">rapid</span></p>');
    const word = field.querySelector(".qti-underline") ?? field;
    expect(getComputedStyle(word).textDecorationLine).toBe("underline");
    expect(getComputedStyle(word).textUnderlinePosition).toBe("under");
    expect(status()).toBe("");
    paste(field, `<p>, the word ${colored}</p>`);
    await expect.poll(status).toBe(ENGLISH.leftOut.color);
    expect(value()).toContain("the word slow");
  },
);

test("the words of a link that another program underlines and colours stay plain", async () => {
  const { host, field, value } = show();
  field.focus();
  paste(
    field,
    '<p>see <a href="https://a.example/"><u><span style="color:#0563C1">this</span></u></a></p>',
  );
  await expect.poll(value).toBe("<p>see this</p>");
  expect(host.querySelector("[role=status]")?.textContent).toBe("");
});

test("the button and the key of an underline set what is typed next, and take it away again", async () => {
  const { host, field, value } = show();
  field.focus();
  press(buttonOf(host, ENGLISH.styles.underline));
  await userEvent.keyboard("rapid{ControlOrMeta>}u{/ControlOrMeta} now");
  await expect
    .poll(value)
    .toBe('<p><span class="qti-underline">rapid</span> now</p>');
});

test("a text that takes no pictures offers none among what it inserts", async () => {
  const words = ENGLISH;
  const { host } = show("", { takesPictures: false });
  buttonOf(host, words.insert).click();
  await expect.poll(() => buttonOf(host, words.table)).toBeDefined();
  expect(() => buttonOf(host, words.picture)).toThrow();
});

test("a text of Google Docs is not bold for the element it comes in", async () => {
  const { field, value } = show();
  field.focus();
  paste(
    field,
    '<b style="font-weight:normal"><p>Mars is <span style="font-weight:700">red</span>, <strong>and <span style="font-weight:400">small</span></strong></p></b>',
  );
  await expect
    .poll(value)
    .toBe("<p>Mars is <strong>red</strong>, <strong>and </strong>small</p>");
});

test("a table pasted into a line leaves its words, apart, and is said to be left out", async () => {
  const { host, field, value } = show("", { isLine: true });
  field.focus();
  paste(
    field,
    "<table><tr><td>Mars</td><td>red</td></tr><tr><td>Venus</td></tr></table>",
  );
  await expect.poll(value).toMatch(/^Mars red Venus\s*$/);
  expect(host.querySelector("[role=status]")?.textContent).toBe(
    ENGLISH.leftOut.table,
  );
});

/** A table of `rows`, each the markup of its cells. */
const tableOf = (...rows: readonly string[]) =>
  `<table><tbody>${rows.map((cells) => `<tr>${cells}</tr>`).join("")}</tbody></table>`;

/**
 * Puts the cursor after the words of the cell `at` of `field`, and chooses
 * cells from there on with the arrow keys `arrows`.
 */
async function chooseCells(
  field: HTMLElement,
  at: number,
  arrows = "",
): Promise<void> {
  const cell = field.querySelectorAll<HTMLElement>("td")[at] ?? field;
  await choose(field, 0, 0);
  getSelection()?.selectAllChildren(cell.querySelector("p") ?? cell);
  getSelection()?.collapseToEnd();
  await drawn();
  if (arrows !== "") {
    await userEvent.keyboard(`{Shift>}${arrows}{/Shift}`);
    await expect.poll(() => cell.className).toBe("selectedCell");
  }
}

/** platform/staff-interface/questions#Screenshot pasted over chosen cells */
test.for([
  ["a screenshot", ""],
  ["a picture of a page", '<img src="https://example.org/mars.png">'],
  ["a picture of a word processor", '<p><img src="mars.png"><br><br></p>'],
] as const)(
  "%s pasted over chosen cells or words leaves them, and is said to be left out",
  async ([, html]) => {
    const pastePicture = (field: HTMLElement) => {
      const clipboardData = pictureFile();
      clipboardData.setData("text/html", html);
      field.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData,
          bubbles: true,
          cancelable: true,
        }),
      );
    };
    const text = tableOf("<td>Mars</td><td>red</td>");
    const { host, field, value } = show(text);
    await chooseCells(field, 0, "{ArrowRight}");
    pastePicture(field);
    await expect
      .poll(() => host.querySelector("[role=status]")?.textContent)
      .toBe(ENGLISH.leftOut.picture);
    expect(value()).toBe(text);

    const line = show("Mars", { isLine: true });
    await choose(line.field, 0, 4);
    pastePicture(line.field);
    expect(line.value()).toBe("Mars");
  },
);

test("a picture dropped on a text is said to be left out, and the browser does not open it", async () => {
  const { host, field, value } = show("<p>Mars</p>");
  const { x, y } = field.getBoundingClientRect();
  const drop = new DragEvent("drop", {
    dataTransfer: pictureFile(),
    clientX: x + 20,
    clientY: y + 10,
    bubbles: true,
    cancelable: true,
  });
  field.dispatchEvent(drop);
  expect(drop.defaultPrevented).toBe(true);
  expect(value()).toBe("<p>Mars</p>");
  await expect
    .poll(() => host.querySelector("[role=status]")?.textContent)
    .toBe(ENGLISH.leftOut.picture);
});

/** platform/staff-interface/questions#Merged cells pasted into a table */
test.for([
  {
    title: "a cell merged down at the right edge",
    before: [
      "<td>a</td><td>b</td><td>c</td>",
      "<td>d</td><td>e</td><td>f</td>",
    ],
    at: 1,
    pasted: ['<td>1</td><td rowspan="2">2</td>', "<td>3</td>"],
    after: [
      '<td>a</td><td>1</td><td rowspan="2">2</td>',
      "<td>d</td><td>3</td>",
    ],
  },
  {
    title: "a row across a merged cell",
    before: ['<td>a</td><td rowspan="3">b</td>', "<td>c</td>", "<td>d</td>"],
    at: 2,
    pasted: ["<td>1</td><td>2</td>"],
    after: [
      "<td>a</td><td>b</td>",
      "<td>1</td><td>2</td>",
      "<td>d</td><td></td>",
    ],
  },
  {
    title: "a table over fewer rows than it has",
    before: ["<td>a</td><td>b</td>", "<td>c</td><td>d</td>"],
    at: 0,
    arrows: "{ArrowRight}{ArrowDown}",
    pasted: [
      '<td>1</td><td rowspan="3">2</td>',
      "<td>3</td>",
      "<td>4</td>",
      "<td>5</td><td>6</td>",
    ],
    after: ['<td>1</td><td rowspan="2">2</td>', "<td>3</td>"],
  },
  {
    title: "a table with a row without cells",
    before: ["<td>a</td><td>b</td>"],
    at: 0,
    pasted: ["<td>1</td>", "", "<td>2</td>"],
    after: [
      "<td>1</td><td>b</td>",
      "<td></td><td></td>",
      "<td>2</td><td></td>",
    ],
  },
  {
    title: "a row of empty cells",
    before: ["<td>a</td><td>b</td>", "<td>c</td><td>d</td>"],
    at: 0,
    pasted: ["<td></td><td></td>"],
    after: ["<td></td><td></td>", "<td>c</td><td>d</td>"],
  },
])(
  "$title is pasted into a table, and undone, and the words around stay",
  async ({ before, at, arrows, pasted, after }) => {
    const text = `<p>Planets</p>${tableOf(...before)}`;
    const { field, value } = show(text);
    await chooseCells(field, at, arrows);
    paste(field, tableOf(...pasted));
    await expect.poll(value).toBe(`<p>Planets</p>${tableOf(...after)}`);
    await userEvent.keyboard(UNDO);
    await expect.poll(value).toBe(text);
  },
);

test("merged cells are cut and pasted elsewhere in their table", async () => {
  const { field, value } = show(
    `<p>Planets</p>${tableOf('<td>a</td><td rowspan="2">b</td>', "<td>c</td>", "<td>d</td><td>e</td>")}`,
  );
  const act = clipboard();
  await chooseCells(field, 0, "{ArrowRight}");
  act("cut", field);
  await chooseCells(field, 3);
  act("paste", field);
  await expect
    .poll(value)
    .toBe(
      `<p>Planets</p>${tableOf('<td></td><td rowspan="2"></td>', "<td></td>", '<td>a</td><td rowspan="2">b</td>', "<td>c</td>")}`,
    );
});

test("Enter does nothing in a line, and begins a paragraph in a text", async () => {
  const line = show("", { isLine: true });
  line.field.focus();
  await userEvent.keyboard("4{Enter}2");
  expect(line.value()).toBe("42");
  const text = show();
  text.field.focus();
  await userEvent.keyboard("4{Enter}2");
  expect(text.value()).toBe("<p>4</p><p>2</p>");
});

test("the buttons are one stop of the Tab key, and what one of them turns on is typed next", async () => {
  const { host, field, value } = show();
  const bold = buttonOf(host, ENGLISH.styles.strong);
  const superscript = buttonOf(host, ENGLISH.styles.sup);
  bold.focus();
  await userEvent.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}");
  expect(document.activeElement).toBe(superscript);
  await userEvent.keyboard("{Tab}");
  expect(document.activeElement).toBe(field);
  await userEvent.keyboard("m{Shift>}{Tab}{/Shift}{Enter}2");
  expect(value()).toBe("<p>m<sup>2</sup></p>");
  expect(superscript.ariaPressed).toBe("true");
  await userEvent.keyboard("{ArrowLeft}{ArrowLeft}");
  await expect.poll(() => superscript.ariaPressed).toBe("false");
});

test("a list is made, given its other kind, and taken away by its buttons", async () => {
  const { host, field, value } = show("<p>one</p>");
  field.focus();
  press(buttonOf(host, ENGLISH.insert));
  buttonOf(host, ENGLISH.insert).click();
  await drawn();
  press(buttonOf(host, ENGLISH.bulletedList));
  expect(value()).toBe("<ul><li>one</li></ul>");
  press(buttonOf(host, ENGLISH.numberedList));
  expect(value()).toBe("<ol><li>one</li></ol>");
  press(buttonOf(host, ENGLISH.numberedList));
  expect(value()).toBe("<p>one</p>");
});

test("a new table is written from its first cell on, and the text goes on after it", async () => {
  const { host, field, value } = show("<p>Planets</p>");
  await moveCursor(field, "{End}");
  buttonOf(host, ENGLISH.insert).click();
  await drawn();
  press(buttonOf(host, ENGLISH.table));
  await userEvent.keyboard("Name");
  expect(value()).toContain(
    "<p>Planets</p><table><tbody><tr><th>Name</th><th></th></tr>",
  );
  await drawn();
  press(buttonOf(host, ENGLISH.addRow));
  expect(value().match(/<tr>/g)).toHaveLength(4);
  await userEvent.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}After");
  expect(value()).toMatch(/<\/table><p>After<\/p>$/);
  await userEvent.keyboard("{ArrowUp}");
  await drawn();
  press(buttonOf(host, ENGLISH.deleteTable));
  expect(value()).not.toContain("<table>");
});

test("another value given replaces the text, and the editor's own does not move the cursor", async () => {
  const { host, field, value } = show("<p>ab</p>");
  await moveCursor(field, "{ArrowRight}");
  await userEvent.keyboard("x");
  await userEvent.keyboard("y");
  expect(value()).toBe("<p>axyb</p>");
  buttonOf(host, "Replace").click();
  await expect.poll(() => field.textContent).toBe("Another");
});

test("a formula is written by its keys, stands in the text as MathML, is opened and changed again, and is taken out when emptied", async () => {
  const { host, field, value } = show("<p>Half is </p>");
  await moveCursor(field, "{End}");
  expect((await beginFormula(host)).ariaLabel).toBe(FORMULA.formula);
  await userEvent.keyboard("1/2{Enter}");
  await expect.poll(value).toContain("<mfrac><mn>1</mn><mn>2</mn></mfrac>");
  expect(host.querySelector("math-field")).toBeNull();
  expect(document.activeElement).toBe(field);
  await userEvent.keyboard(".");
  expect(value()).toMatch(/^<p>Half is ?<math .*<\/math>\.<\/p>$/);

  await userEvent.keyboard("{ArrowLeft}{ArrowLeft}{Enter}");
  await formulaField(host);
  await userEvent.keyboard("{End}+x{Enter}");
  await expect.poll(value).toContain("<mi>x</mi>");
  expect(value().match(/<math /g)).toHaveLength(1);
  expect(value()).toContain("</mfrac>");

  await userEvent.keyboard("{ArrowLeft}{Enter}");
  await formulaField(host);
  await userEvent.keyboard(`${SELECT_ALL}{Backspace}{Enter}`);
  await expect.poll(value).not.toContain("<math");
});

test("the formulas of a text are drawn in the font of formulas, which the page takes once", async () => {
  const half =
    '<math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math>';
  const { host } = show(`<p>${half} and ${half}</p>`);
  // The formula editor, once it is loaded, brings fonts of its own.
  const fonts = () =>
    [...document.fonts].filter(({ family }) => !family.startsWith("KaTeX"));
  await expect.poll(() => fonts().length).toBeGreaterThan(0);
  await document.fonts.ready;
  const [font, ...others] = fonts();
  expect(others).toEqual([]);
  const shown = host.querySelector("[role=textbox] math");
  expect(shown && getComputedStyle(shown).fontFamily).toContain(font?.family);
});

test("a formula being written is drawn in the fonts it needs, and no other is fetched", async () => {
  const { host, field } = show();
  field.focus();
  await beginFormula(host);
  await userEvent.keyboard("x+1");
  const fetched = () =>
    performance
      .getEntriesByType("resource")
      .map(({ name }) => /KaTeX_\w+-\w+(?=\.woff2)/.exec(name)?.[0])
      .filter((name) => name !== undefined);
  await expect.poll(fetched).toContain("KaTeX_Main-Regular");
  await expect.poll(fetched).toContain("KaTeX_Math-Italic");
  expect(fetched().join(" ")).not.toMatch(/Fraktur|Script|Typewriter/);
});

test("a formula given up leaves the text as it was", async () => {
  const { host, field, value } = show("<p>Half</p>");
  await moveCursor(field, "{End}");
  await beginFormula(host);
  await userEvent.keyboard("x{Escape}");
  await expect.poll(() => host.querySelector("math-field")).toBeNull();
  expect(value()).toBe("<p>Half</p>");
  expect(document.activeElement).toBe(field);
});

/** platform/staff-interface/questions#Menu left open over a text */
test("the Escape key in a text closes the menu that stands over it", async () => {
  const { host, field } = show("<p>Half</p>");
  const menu = () => host.querySelector(":popover-open");
  buttonOf(host, ENGLISH.insert).click();
  await expect.poll(menu).not.toBeNull();
  field.focus();
  await userEvent.keyboard("{Escape}");
  await expect.poll(menu).toBeNull();
  expect(document.activeElement).toBe(field);
});

test("a formula of another program loses its links and scripts, and says that it is replaced", async () => {
  const { host, field, value } = show();
  field.focus();
  paste(
    field,
    '<p><math onclick="alert(1)"><mi href="javascript:alert(1)" style="color:red">x</mi><annotation-xml encoding="text/html"><img src="x" onerror="alert(1)"></annotation-xml></math></p>',
  );
  await expect.poll(value).toContain("<mi>x</mi>");
  expect(value()).not.toMatch(/alert|javascript|style|img/);
  await userEvent.click(field.querySelector("mi") ?? field);
  await formulaField(host);
  expect(host.textContent).toContain(FORMULA.written);
});

test("the buttons of a formula write its parts around what stands before", async () => {
  const { host, field, value } = show();
  field.focus();
  await beginFormula(host);
  await userEvent.keyboard("x");
  press(buttonOf(host, FORMULA.names.power));
  await userEvent.keyboard("2");
  await expect
    .poll(() => host.querySelector(".staff-formula math msup")?.textContent)
    .toBe("x2");
  press(buttonOf(host, FORMULA.done));
  await expect.poll(value).toContain("<msup><mi>x</mi><mn>2</mn></msup>");
});

/** How many children MathML gives each element that has a fixed number. */
const CHILDREN: Readonly<Record<string, number>> = {
  mfrac: 2,
  mover: 2,
  mroot: 2,
  msub: 2,
  msubsup: 3,
  msup: 2,
  munder: 2,
  munderover: 3,
};

test.for([
  String.raw`\frac{l}{g}`,
  String.raw`\frac{1}{}`,
  "f'(x)",
  String.raw`\overline{AB}`,
  String.raw`{}^{14}_{6}C`,
  String.raw`\sum_{i=1}^{n}x_i^2`,
  String.raw`\int_0^1 x\,\differentialD x`,
  String.raw`\begin{pmatrix}1&2\\3&4\end{pmatrix}`,
])("a formula is valid MathML without a style: %s", (latex) => {
  const markup = mathmlOf(latex);
  const formula = new DOMParser().parseFromString(
    markup,
    "application/xml",
  ).documentElement;
  expect(formula.localName).toBe("math");
  expect(formula.querySelector("annotation")?.textContent).toBe(latex);
  for (const element of formula.querySelectorAll("*")) {
    expect(element.children).toHaveLength(
      CHILDREN[element.localName] ?? element.children.length,
    );
  }
  expect(markup).not.toMatch(/ (?:class|style)=/);
});

test.for<readonly [typed: string, latex: string]>([
  ["1/2", String.raw`\frac12`],
  ["l/g", String.raw`\frac{l}{g}`],
  ["x^2", "x^2"],
  ["a<b", "a<b"],
  ["f'(x)", String.raw`f^{\prime}\left(x\right)`],
])(
  "a formula typed as %s is given back as it was typed when it is opened from what is stored",
  async ([typed, latex]) => {
    const first = show();
    first.field.focus();
    const written = (await beginFormula(first.host)) as HTMLElement & {
      value: string;
    };
    await userEvent.keyboard(typed);
    const shown = written.value;
    expect(shown).toBe(latex);
    press(buttonOf(first.host, FORMULA.done));
    await expect.poll(first.value).toContain("<math");
    const stored = first.value();

    const second = show(stored);
    const formula = second.host.querySelector("[role=textbox] math");
    if (formula === null) {
      throw new Error("the text shows no formula");
    }
    await userEvent.click(formula);
    const opened = (await formulaField(second.host)) as HTMLElement & {
      value: string;
    };
    expect(opened.value).toBe(shown);
    press(buttonOf(second.host, FORMULA.done));
    await drawn();
    expect(second.value()).toBe(stored);
  },
);

/** platform/staff-interface/questions#Words written behind a formula */
test.for(["going on in the text", "Tab"])(
  "a formula is part of its text from its first letter, and is left where it was begun by %s",
  async (way) => {
    const { host, field, value } = show("<p>Half is less</p>");
    await moveCursor(field, "{Home}");
    await userEvent.keyboard("{ArrowRight>4/}");
    await beginFormula(host);
    await userEvent.keyboard("x");
    await expect.poll(value).toMatch(/^<p>Half<math .*<\/math> is less<\/p>$/);
    await userEvent.keyboard("+1");
    const written =
      /^<p>Half<math .*<mi>x<\/mi><mo>\+<\/mo><mn>1<\/mn>.*<\/math> is less<\/p>$/;
    await expect.poll(value).toMatch(written);
    if (way === "Tab") {
      await userEvent.tab();
      expect(value()).toMatch(written);
      return;
    }
    const { right, top, height } = rangeOfEnd(field);
    await userEvent.click(field, {
      position: {
        x: right - field.getBoundingClientRect().left - 1,
        y: top + height / 2 - field.getBoundingClientRect().top,
      },
    });
    await expect.poll(() => host.querySelector("math-field")).toBeNull();
    expect(value()).toMatch(written);
    await userEvent.keyboard("!");
    expect(value()).toMatch(/<\/math> is less!<\/p>$/);
    await userEvent.keyboard(UNDO);
    expect(value()).toMatch(written);
    await userEvent.keyboard(UNDO);
    expect(value()).toBe("<p>Half is less</p>");
  },
);

/** platform/staff-interface/questions#Second formula begun within one */
test("a formula that is begun or opened while another is written leaves that in the text", async () => {
  const { host, field, value } = show("<p>a</p>");
  await moveCursor(field, "{End}");
  await beginFormula(host);
  await userEvent.keyboard("x");
  await beginFormula(host);
  await userEvent.keyboard("y");
  await expect.poll(value).toMatch(/<mi>x<\/mi>.*<mi>y<\/mi>/);
  expect(host.querySelectorAll("math-field")).toHaveLength(1);
  await userEvent.click(field.querySelector("mi") ?? field);
  await expect
    .poll(() => host.querySelector<HTMLInputElement>("math-field")?.value)
    .toBe("x");
  await formulaField(host);
  await userEvent.keyboard("{End}z{Enter}");
  await expect
    .poll(value)
    .toMatch(/<mi>x<\/mi><mi>z<\/mi>.*<\/math><math .*<mi>y<\/mi>/);
});

/** platform/staff-interface/questions#Command typed and left */
test.for<readonly [way: string, leave: (host: HTMLElement) => Promise<void>]>([
  ["Enter", () => userEvent.keyboard("{Enter}")],
  ["Tab", () => userEvent.tab()],
  [
    "a press elsewhere",
    (host) => userEvent.click(host.querySelector("label, [id$=label]") ?? host),
  ],
])(
  "a command of LaTeX is in the text once it is left by %s",
  async ([, leave]) => {
    const { host, field, value } = show();
    field.focus();
    const formula = await beginFormula(host);
    await userEvent.keyboard(String.raw`x+\alpha`);
    await expect.poll(value).toContain("<mi>x</mi><mo>+</mo>");
    expect(value()).not.toContain("<mi>α</mi>");
    await leave(host);
    await expect.poll(value).toContain("<mi>α</mi>");
    expect(document.activeElement).not.toBe(formula);
  },
);

/** platform/staff-interface/questions#Formula given up */
test.for(["{Escape}", FORMULA.formula])(
  "a formula that was changed is as it was once that is given up with %s",
  async (way) => {
    const text = `<p>${mathmlOf("x")} is</p>`;
    const { host, field, value } = show(text);
    await userEvent.click(field.querySelector("mi") ?? field);
    await formulaField(host);
    await userEvent.keyboard("{End}+1");
    await expect.poll(value).toContain("<mn>1</mn>");
    if (way === "{Escape}") {
      await userEvent.keyboard(way);
    } else {
      press(buttonOf(host, WORDS.cancel));
    }
    await expect.poll(value).toBe(text);
    expect(document.activeElement).toBe(field);
    await userEvent.keyboard("!");
    expect(value()).toBe(text.replace(" is", "! is"));
  },
);

/** platform/staff-interface/questions#Formula of another program opened */
test("a formula of another program stays as it was where nothing is written instead of it", async () => {
  const foreign =
    '<p><math xmlns="http://www.w3.org/1998/Math/MathML"><mi>q</mi></math></p>';
  const { host, field, value } = show(foreign);
  await userEvent.click(field.querySelector("mi") ?? field);
  await formulaField(host);
  await userEvent.keyboard("x");
  await expect.poll(value).not.toContain("<mi>q</mi>");
  await userEvent.keyboard("{Backspace}");
  await expect.poll(value).toBe(foreign);
  press(buttonOf(host, FORMULA.done));
  expect(value()).toBe(foreign);
});

/** platform/staff-interface/questions#Formula with a part that is not known */
test("a formula with a part that is not known is kept as it is written, and says so until it is completed", async () => {
  const { host, field, value } = show();
  field.focus();
  const formula = await beginFormula(host);
  await userEvent.keyboard(String.raw`x+\unknown`);
  press(buttonOf(host, FORMULA.done));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(FORMULA.incomplete);
  expect(formula.getAttribute("aria-describedby")).toBe(
    host.querySelector("[role=alert]")?.id,
  );
  expect(host.textContent).not.toContain(ENGLISH.unreadFormula);

  const again = show(value());
  expect(again.field.ariaInvalid).toBe("true");
  expect(again.host.textContent).toContain(ENGLISH.unreadFormula);
  await userEvent.click(again.field.querySelector("mtext") ?? again.field);
  const opened = (await formulaField(again.host)) as HTMLInputElement;
  expect(opened.value).toBe(String.raw`x+\unknown`);
  await userEvent.keyboard("{End}{Backspace}1{Enter}");
  await expect.poll(again.value).toContain("<mo>+</mo><mn>1</mn>");
  expect(again.field.ariaInvalid).not.toBe("true");
  expect(again.host.textContent).not.toContain(ENGLISH.unreadFormula);
});

test("the buttons of a text keep the axe-core rules of WCAG 2.2 level AA, and the icon of a pressed one is drawn in the ink of its fill", async () => {
  const { host } = show("<p>Mars</p>");
  const toolbar = host.querySelector<HTMLElement>("[role=toolbar]");
  if (toolbar === null) {
    throw new Error("the editor has no toolbar");
  }
  expect(
    wcagFindings(await axe.run(toolbar, { runOnly: WCAG_TAGS }), []),
  ).toEqual([]);

  const bold = buttonOf(host, ENGLISH.styles.strong);
  press(bold);
  await expect.poll(() => bold.ariaPressed).toBe("true");
  await Promise.all(bold.getAnimations().map(({ finished }) => finished));
  const icon = bold.querySelector("svg");
  expect(icon && getComputedStyle(icon).stroke).toBe(
    getComputedStyle(bold).color,
  );
});

test("what no button makes is kept as it is written, in a text and in a line", () => {
  const text = [
    '<p>Which <span class="term">planet</span> is <a href="mars.html">this</a>?</p>',
    '<p>Is <span class="qti-underline qti-italic">Mars</span> red?</p>',
    '<div class="columns"><div>One</div><div>Two</div></div>',
    '<audio src="a.mp3"></audio>',
    '<p><img src="b.png" alt="Mars" width="40"/></p>',
    "<table><caption>Moons</caption><tbody><tr><td>2</td></tr></tbody></table>",
  ].join("");
  const again = (
    schema: typeof LINE_SCHEMA | typeof TEXT_SCHEMA,
    markup: string,
  ) => writeMarkup(readMarkup(schema, markup)).replaceAll(" />", "/>");
  expect(again(TEXT_SCHEMA, text)).toBe(text);
  const line = 'The <ruby>\u706b<rt>ka</rt></ruby> <img src="b.png" alt=""/>';
  expect(again(LINE_SCHEMA, line)).toBe(line);
});

/** platform/staff-interface/questions#List in a cell of an imported table */
test.for([
  "<table><tbody><tr><td><ul><li>One</li></ul></td></tr></tbody></table>",
  '<table><tbody><tr><td class="qti-align-right">1</td></tr></tbody></table>',
  '<table><tbody class="a"><tr><td>1</td></tr></tbody></table>',
  '<table><tbody><tr><td>1<p class="a">2</p></td></tr></tbody></table>',
  '<ul><li class="a">One</li></ul>',
  "<ul><li> <ol><li>One</li></ol></li></ul>",
])(
  "a list or a table that holds what the editor has no place for is kept whole: %s",
  (whole) => {
    const text = `<p>One</p>${whole}`;
    expect(writeMarkup(readMarkup(TEXT_SCHEMA, text))).toBe(text);
  },
);

/** platform/staff-interface/questions#Two columns of an imported question */
test("two columns stand side by side and named as kept, and are as they were once the last sentence is another, once they are moved with the keyboard, and once their deletion is undone", async () => {
  const columns =
    '<div class="qti-layout-row"><div class="qti-layout-col6">One</div><div class="qti-layout-col6">Two</div></div>';
  await page.viewport(1024, 640);
  const { host, field, value } = show(`${columns}<p>hich is it</p>`);
  const kept = host.querySelector(".staff-text-kept");
  expect(kept?.textContent).toBe(ENGLISH.kept);
  const [one, two] = [
    ...(kept?.shadowRoot?.querySelectorAll("[class^=qti-layout-col]") ?? []),
  ].map((column) => column.getBoundingClientRect());
  expect(two?.top).toBe(one?.top);
  expect(two?.left).toBeGreaterThanOrEqual(one?.right ?? Infinity);

  host.querySelector<HTMLElement>(".provatia-field-label")?.click();
  await userEvent.keyboard("W{End}?");
  expect(value()).toBe(`${columns}<p>Which is it?</p>`);

  const act = clipboard();
  await userEvent.keyboard("{Home}{ArrowUp}");
  await expect
    .poll(() => kept?.classList.contains("ProseMirror-selectednode"))
    .toBe(true);
  act("cut", field);
  await expect.poll(value).toBe("<p>Which is it?</p>");
  await userEvent.keyboard("{End}");
  act("paste", field);
  await expect.poll(value).toBe(`<p>Which is it?</p>${columns}`);

  // What is done within half a second is undone together.
  settle(600);
  await choose(field.querySelector("p") ?? field, 12, 12);
  await userEvent.keyboard("{ArrowDown}{Backspace}");
  await expect.poll(value).toBe("<p>Which is it?</p>");
  await userEvent.keyboard(UNDO);
  await expect.poll(value).toBe(`<p>Which is it?</p>${columns}`);
});

test("a picture is moved within its text, and what another question holds or a copy forges is left out, which is said", async () => {
  const picture = '<p>One <img src="a.png" alt="Mars"/></p>';
  const box =
    '<div class="qti-well"><p>In a box</p><p>Mars</p><img src="b.png" alt=""/></div>';
  const { field, value } = show(`${picture}${box}`);
  const act = clipboard();
  await moveCursor(field, SELECT_ALL);
  act("cut", field);
  await expect.poll(value).toBe("");
  act("paste", field);
  await expect
    .poll(() => value().replaceAll(" />", "/>"))
    .toBe(`${picture}${box}`);

  const other = show();
  other.field.focus();
  act("paste", other.field);
  await expect.poll(other.value).toBe("<p>One </p><p>In a box</p><p>Mars</p>");
  await expect
    .poll(() => other.host.querySelector("[role=status]")?.textContent)
    .toBe(`${ENGLISH.leftOut.picture} ${ENGLISH.leftOut.kept}`);
});

test.for([
  ["a selection with the space after it", 6, 13, "planet"],
  ["the word the cursor is in", 8, 8, "planet"],
  ["several words", 0, 12, "Which planet"],
] as const)(
  "a gap takes the place of %s, and the text around it stays",
  async ([, from, to, words]) => {
    const { host, field, made, value } = show("<p>Which planet is red?</p>", {
      marks: "gap",
    });
    await choose(field, from, to);
    press(buttonOf(host, MARK));
    expect(made.map((place) => place.words)).toEqual([words]);
    const gap = `<span id="${made[0]?.id ?? ""}"></span>`;
    expect(value()).toBe(
      `<p>${"Which planet is red?".replace(words, gap)}</p>`,
    );
  },
);

test("a gap keeps the markup of its words, is led to with the button that made it, and is words again", async () => {
  const text = "<p>Water is H<sub>2</sub>O.</p>";
  const { host, field, made, sought, handle, value } = show(text, {
    marks: "gap",
  });
  await choose(field, 9, 9);
  await moveCursor(
    field,
    "{Shift>}{ArrowRight}{ArrowRight}{ArrowRight}{/Shift}",
  );
  press(buttonOf(host, MARK));
  const [{ id, words } = { id: "", words: "" }] = made;
  expect(words).toBe("H<sub>2</sub>O");
  expect(value()).toBe(`<p>Water is <span id="${id}"></span>.</p>`);
  press(buttonOf(host, MARK));
  expect(made).toHaveLength(1);
  expect(sought).toEqual([id, id]);
  handle.current?.unmake("gap", id);
  expect(value()).toBe(text);
});

test("the button leads to a marked word that is chosen whole, though part of it is bold", async () => {
  const { host, field, value, sought } = show(
    '<p><span id="w1">pla<strong>net</strong></span></p>',
    { marks: "word" },
  );
  await moveCursor(field, SELECT_ALL);
  press(buttonOf(host, MARK));
  expect(sought).toEqual(["w1"]);
  expect(value()).toContain('id="w1"');
});

test("the button leads to a marked word from its start, from within it, and from its end", async () => {
  const text = '<p><span id="w1">red</span></p>';
  for (const keys of ["{Home}", "{Home}{ArrowRight}", "{End}"]) {
    const { host, field, value, sought } = show(text, { marks: "word" });
    await moveCursor(field, keys);
    press(buttonOf(host, MARK));
    expect(sought, keys).toEqual(["w1"]);
    expect(value()).toBe(text);
  }
});

test("a gap is made where no word stands, and a word is marked only where one does", async () => {
  for (const [marks, count, said] of [
    ["gap", 1, ""],
    ["word", 0, ENGLISH.unmarked],
  ] as const) {
    const { host, field, made } = show("", { marks });
    await moveCursor(field, "{Home}");
    press(buttonOf(host, MARK));
    await drawn();
    expect(made.map(({ words }) => words)).toEqual(Array(count).fill(""));
    expect(host.querySelector("[role=status]")?.textContent).toBe(said);
  }
});

test("the words of a gap leave out a gap among them", async () => {
  const { host, field, made } = show('<p>red <span id="g1"/> dust</p>', {
    marks: "gap",
  });
  await moveCursor(field, SELECT_ALL);
  press(buttonOf(host, MARK));
  expect(made.map(({ words }) => words)).toEqual(["red  dust"]);
});

test("the button marks a word that is written in or chosen beside one that is marked", async () => {
  const { host, field, value, sought } = show(
    '<p>one <span id="w1">two</span> three</p>',
    { marks: "word" },
  );
  // The end of a word is in it.
  await moveCursor(field, "{Home}{ArrowRight}{ArrowRight}{ArrowRight}");
  press(buttonOf(host, MARK));
  expect(value()).toMatch(/^<p><span id="[^"]+">one<\/span> <span id="w1">two/);
  await moveCursor(
    field,
    "{End}{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift}",
  );
  press(buttonOf(host, MARK));
  expect(value()).toMatch(/two<\/span> <span id="[^"]+">three<\/span><\/p>$/);
  expect(sought).not.toContain("w1");
});

test("words of two paragraphs are no place, which is said until something is chosen", async () => {
  const { host, field, value } = show("<p>one</p><p>two</p>", {
    marks: "word",
  });
  await moveCursor(field, SELECT_ALL);
  press(buttonOf(host, MARK));
  const status = host.querySelector("[role=status]");
  await expect.poll(() => status?.textContent).toBe(ENGLISH.unmarked);
  expect(value()).toBe("<p>one</p><p>two</p>");
  // Back where the focus came to, ProseMirror takes the cursor for unmoved
  // within 20 ms of that focus, and chooses both paragraphs again.
  await userEvent.keyboard("{ArrowRight}");
  await expect.poll(() => status?.textContent).toBe("");
});

test("a sentence with a gap that is cut and put in elsewhere keeps the gap, and what is put in again or in another question has its words", async () => {
  const { host, field, made, value } = show("<p>The planet is red.</p>", {
    marks: "gap",
  });
  await choose(field, 4, 10);
  press(buttonOf(host, MARK));
  const gap = `<span id="${made[0]?.id ?? ""}"></span>`;
  const act = clipboard();
  await moveCursor(field, SELECT_ALL);
  act("cut", field);
  await expect.poll(value).toBe("");
  act("paste", field);
  await expect.poll(value).toBe(`<p>The ${gap} is red.</p>`);
  act("paste", field);
  await expect
    .poll(() => value().replace("</p><p>", ""))
    .toBe(`<p>The ${gap} is red.The planet is red.</p>`);
  const other = show("", { marks: "gap" });
  other.field.focus();
  act("paste", other.field);
  await expect.poll(other.value).toBe("<p>The planet is red.</p>");
});

test("copied words keep their help in their text and leave it in another, and a copied video is not in a text twice", async () => {
  const helped = '<p><span data-catalog-idref="h1">Mars</span></p>';
  const video = '<video src="a.mp4"></video>';
  const { host, field, value } = show(`${helped}${video}`, { marks: "help" });
  const act = clipboard();
  await moveCursor(field, SELECT_ALL);
  act("copy", field);
  await moveCursor(field, "{ArrowRight}");
  act("paste", field);
  await expect
    .poll(() => value().match(/data-catalog-idref="h1"/g)?.length)
    .toBe(2);
  expect(value().match(/<video/g)?.length).toBe(1);
  expect(host.querySelector("[role=status]")?.textContent).toBe(
    ENGLISH.leftOut.media,
  );
  const other = show("", { marks: "help" });
  other.field.focus();
  act("paste", other.field);
  await expect.poll(other.value).toBe("<p>Mars</p>");
});

test("words marked across what becomes two paragraphs stay marked in the first alone", async () => {
  const { field, value } = show(
    '<p>Mars is <span id="w1">very red</span>.</p>',
    { marks: "word" },
  );
  await choose(field, 8, 8);
  await moveCursor(field, "{ArrowRight}{ArrowRight}{ArrowRight}{ArrowRight}");
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(value)
    .toBe('<p>Mars is <span id="w1">very</span></p><p> red.</p>');
});

test("what another program names a span by is no place of the text", async () => {
  const { field, value } = show("", { marks: "word" });
  field.focus();
  paste(field, '<p>Mars is <span id="w1">red</span>.</p>');
  await expect.poll(value).toBe("<p>Mars is red.</p>");
});

test("what is typed and composed beside a place stands beside it", async () => {
  const word = '<span id="w1">planet</span>';
  const { field, value } = show(`<p>A ${word}</p>`, { marks: "word" });
  await moveCursor(field, "{ArrowDown}");
  await userEvent.keyboard("s");
  await expect.poll(value).toBe(`<p>A ${word}s</p>`);
  const gap = '<span id="g1"></span>';
  const gapped = show(`<p>A ${gap}</p>`, { marks: "gap" });
  await moveCursor(gapped.field, "{ArrowDown}");
  await compose(["か", "かせい", "火星"], "火星");
  await expect.poll(gapped.value).toBe(`<p>A ${gap}火星</p>`);
});
