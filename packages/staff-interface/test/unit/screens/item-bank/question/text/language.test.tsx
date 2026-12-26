import "@provatia/tokens/tokens.css";
import "../../../../../../src/components/components.css";
import { beforeAll, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as WORDS } from "../../../../../../src/locales/english.ts";
import { textEditorStrings } from "../../../../../../src/locales/part-strings.ts";
import { ENGLISH } from "../../../../../../src/locales/text-editor/english.ts";
import {
  LINE_SCHEMA,
  readMarkup,
  TEXT_SCHEMA,
  writeMarkup,
} from "../../../../../../src/screens/item-bank/question/text/markup.ts";
import { buttonOf, drawn, press, settle } from "../../../../../support.tsx";
import {
  choose,
  clipboard,
  compose,
  MARK,
  paste,
  SELECT_ALL,
  show,
  UNDO,
} from "./support.tsx";

beforeAll(async () => {
  await textEditorStrings.load("en");
});

/** `words` in the markup of a text, in Arabic. */
const arabic = (words: string) =>
  `<span xml:lang="ar" dir="rtl">${words}</span>`;

/** Where `words` stand in the text `field`. */
function rangeOf(field: HTMLElement, words: string): Range {
  const nodes = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  for (let node = nodes.nextNode(); node !== null; node = nodes.nextNode()) {
    const at = node.textContent?.indexOf(words) ?? -1;
    if (at !== -1) {
      const range = document.createRange();
      range.setStart(node, at);
      range.setEnd(node, at + words.length);
      return range;
    }
  }
  throw new Error(`the text does not hold ${words}`);
}

/** Chooses `words` in the text `field`, or puts the cursor before them. */
async function chooseWords(
  field: HTMLElement,
  words: string,
  isCursor = false,
): Promise<void> {
  field.focus();
  const range = rangeOf(field, words);
  if (isCursor) {
    range.collapse(true);
  }
  const selection = getSelection();
  selection?.removeAllRanges();
  selection?.addRange(range);
  await drawn();
}

/** The field of the language, once the menu `menu` of `host` is open. */
async function languageField(
  host: HTMLElement,
  menu = ENGLISH.insert,
): Promise<HTMLSelectElement> {
  buttonOf(host, menu).click();
  return vi.waitFor(() => {
    const select = host.querySelector("select");
    if (select === null) {
      throw new Error("the menu has no field of a language");
    }
    return select;
  });
}

/** Gives `language` to what is chosen in `host`, by the menu `menu`. */
async function give(
  host: HTMLElement,
  language: string,
  menu?: string,
): Promise<void> {
  await userEvent.selectOptions(await languageField(host, menu), language);
  await userEvent.keyboard("{Escape}");
}

/** The names of languages shown in `field`, each with the words before it. */
const named = (field: HTMLElement) =>
  [...field.querySelectorAll("[data-language]")].map((each) => [
    each.textContent,
    getComputedStyle(each, "::after").content,
  ]);

test.for([
  `<p>Arti ${arabic("كتاب")} ialah <strong>buku</strong>.</p>`,
  '<p dir="rtl" xml:lang="ar">كتاب</p><p xml:lang="en">book</p>',
  '<p>Arti <span xml:lang="fa">کتاب</span></p>',
  '<ol><li xml:lang="ar" dir="rtl">كتاب</li><li>buku</li></ol>',
  '<ul><li><p xml:lang="ar" dir="rtl">كتاب</p><ul><li>buku</li></ul></li></ul>',
  '<table><tbody><tr><th colspan="2" xml:lang="ar" dir="rtl">كتاب</th></tr></tbody></table>',
  // What the editor makes no such words of is kept.
  '<p dir="rtl">buku</p><p xml:lang="">buku</p><p>Arti <span dir="rtl">x</span></p>',
  '<p><span xml:lang="en">a <span xml:lang="id">b</span> c</span></p>',
  `<p><span id="w1">kata ${arabic("كتاب")}</span></p>`,
  `<ul><li xml:lang="ar"><p>كتاب</p></li></ul>`,
])("a text in several languages is written as it was read: %s", (markup) => {
  expect(writeMarkup(readMarkup(TEXT_SCHEMA, markup, ["word"]))).toBe(markup);
});

test.for([
  arabic("كتاب"),
  `Arti ${arabic("كتاب")}`,
  `${arabic("كتاب")}<span xml:lang="en" dir="ltr">book</span>`,
  arabic('زرت <span xml:lang="en" dir="ltr">London</span> كتاب'),
])("a line in several languages is written as it was read: %s", (markup) => {
  expect(writeMarkup(readMarkup(LINE_SCHEMA, markup))).toBe(markup);
});

/** platform/staff-interface/questions#English word in an Indonesian question */
test("a chosen word is given a language, whose name is shown behind it and neither saved nor copied", async () => {
  const { host, field, value } = show("<p>Arti kata book adalah buku.</p>", {
    language: "id",
  });
  await chooseWords(field, "book ");
  const select = await languageField(host);
  expect(select.labels[0]?.textContent).toBe(ENGLISH.languageOfWords);
  expect(select.selectedOptions[0]?.text).toBe(ENGLISH.languageOfQuestion);
  await userEvent.selectOptions(select, "en");
  const english = '<span xml:lang="en" dir="ltr">book</span>';
  expect(value()).toBe(`<p>Arti kata ${english} adalah buku.</p>`);
  expect(select.selectedOptions[0]?.text).toBe("English");
  await userEvent.keyboard("{Escape}");

  expect(named(field)).toEqual([["book", '"English" / ""']]);
  expect(field.querySelector("[lang=en]")?.textContent).toBe("book");
  expect(field.textContent).toBe("Arti kata book adalah buku.");
  await chooseWords(field, "book");
  const held = clipboard();
  expect(held("copy", field)).toContain("book");
  expect(held("copy", field)).not.toContain("English");
});

/** platform/staff-interface/questions#English word corrected */
test("letters written within a word of another language, or right beside it, are in that language too", async () => {
  const { field, value } = show(
    `<p>Arti <span xml:lang="en" dir="ltr">rai</span> dan ${arabic("كتا")}</p>`,
    { language: "id" },
  );
  const text = (english: string, last: string) =>
    `<p>Arti <span xml:lang="en" dir="ltr">${english}</span> dan ${last}</p>`;
  await chooseWords(field, "rai", true);
  await userEvent.keyboard("T");
  await expect.poll(value).toBe(text("Trai", arabic("كتا")));
  await chooseWords(field, " dan", true);
  await compose(["n"], "ns");
  await expect.poll(value).toBe(text("Trains", arabic("كتا")));
  await userEvent.keyboard(" itu");
  await expect
    .poll(value)
    .toBe(text("Trains", arabic("كتا")).replace(" dan", " itu dan"));
  await userEvent.keyboard("{End}ب-nya");
  await expect
    .poll(value)
    .toBe(text("Trains", `${arabic("كتاب")}-nya`).replace(" dan", " itu dan"));
});

test("a space chosen alone stays as it is, in no language of its own", async () => {
  const { host, field, value } = show("<p>Arti buku</p>", { language: "id" });
  await chooseWords(field, " ");
  await give(host, "en");
  field.focus();
  await userEvent.keyboard("{End}.");
  await expect.poll(value).toBe("<p>Arti buku.</p>");
});

/** platform/staff-interface/questions#Paragraph in Arabic */
test("the paragraph of the cursor is given a language where no words are chosen, and runs in its direction", async () => {
  const { host, field, value } = show("<p>Artikan:</p><p>زرت UIN.</p>", {
    language: "id",
  });
  await chooseWords(field, "UIN", true);
  const select = await languageField(host);
  expect(select.labels[0]?.textContent).toBe(ENGLISH.languageOfParagraph);
  await userEvent.selectOptions(select, "ar");
  expect(value()).toBe(
    '<p>Artikan:</p><p xml:lang="ar" dir="rtl">زرت UIN.</p>',
  );
  expect(named(field)).toEqual([["زرت UIN.", '"Arabic" / ""']]);
  const { left, right } = field.getBoundingClientRect();
  const [first, visited, name, stop] = ["Artikan", "زرت", "UIN", "."].map(
    (words) => rangeOf(field, words).getBoundingClientRect(),
  );
  expect(first?.left).toBeLessThan(left + 20);
  expect(visited?.right).toBeGreaterThan(right - 20);
  expect(name?.right).toBeLessThan(visited?.left ?? 0);
  expect(stop?.right).toBeLessThanOrEqual(name?.left ?? 0);
});

/** platform/staff-interface/questions#Language taken away again */
test("the language of a word is taken away, and one undo gives it back with each of its letters", async () => {
  const { host, field, value } = show("<p></p>", { language: "id" });
  field.focus();
  await userEvent.keyboard("Arti كتاب ini");
  const marked = `<p>Arti ${arabic("كتاب")} ini</p>`;
  await expect.poll(value).toBe(marked);
  await chooseWords(field, "كتاب");
  const select = await languageField(host);
  expect(select.selectedOptions[0]?.text).toBe("Arabic");
  await userEvent.selectOptions(select, ENGLISH.languageOfQuestion);
  expect(value()).toBe("<p>Arti كتاب ini</p>");
  await userEvent.keyboard("{Escape}");
  field.focus();
  await userEvent.keyboard(UNDO);
  await expect.poll(value).toBe(marked);
});

/** platform/staff-interface/questions#English option */
test("an option is given a language behind More, and shows it when it is opened again", async () => {
  const { host, field, value } = show("book", { language: "id", isLine: true });
  await chooseWords(field, "book", true);
  await give(host, "en", WORDS.more);
  expect(value()).toBe('<span xml:lang="en" dir="ltr">book</span>');
  const again = show(value(), { language: "id", isLine: true });
  expect(named(again.field)).toEqual([["book", '"English" / ""']]);
  const select = await languageField(again.host, WORDS.more);
  expect(select.selectedOptions[0]?.text).toBe("English");
});

/** platform/staff-interface/questions#Paragraphs of two languages joined */
test("words keep their language as paragraphs are joined and cut apart, and as they are copied into another", async () => {
  const english = '<span xml:lang="en" dir="ltr">It rains.</span>';
  const { field, value } = show(
    '<p>Artikan:</p><p xml:lang="en" dir="ltr">It rains.</p>',
    { language: "id" },
  );
  await chooseWords(field, "It", true);
  await userEvent.keyboard("{Backspace}");
  await expect.poll(value).toBe(`<p>Artikan:${english}</p>`);
  await chooseWords(field, "rains", true);
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(value)
    .toBe(
      '<p>Artikan:<span xml:lang="en" dir="ltr">It </span></p><p><span xml:lang="en" dir="ltr">rains.</span></p>',
    );

  const { field: from } = show('<p xml:lang="en" dir="ltr">It rains.</p>');
  await chooseWords(from, "rains");
  const act = clipboard();
  act("copy", from);
  const line = show("Arti: ?", { language: "id", isLine: true });
  await choose(line.field, 6, 6);
  act("paste", line.field);
  await expect
    .poll(line.value)
    .toBe('Arti: <span xml:lang="en" dir="ltr">rains</span>?');
});

test("paragraphs copied whole are in their languages where they are pasted, and state them once", async () => {
  const text =
    '<p>Artikan:</p><p xml:lang="en" dir="ltr">It rains.</p><p>Jawab.</p>';
  const { field: from } = show(text, { language: "id" });
  from.focus();
  await userEvent.keyboard(SELECT_ALL);
  const act = clipboard();
  act("copy", from);
  const { field, value } = show("", { language: "id" });
  field.focus();
  act("paste", field);
  await expect.poll(value).toBe(text);
});

test("words dragged out of a paragraph of another language keep that", async () => {
  const { field, value } = show(
    '<p>Artikan: ?</p><p xml:lang="en" dir="ltr">It rains.</p>',
    { language: "id" },
  );
  await chooseWords(field, "rains");
  const dataTransfer = new DataTransfer();
  const dragged = (type: string, words: string) => {
    const range = rangeOf(field, words);
    const { left, top, height } = range.getBoundingClientRect();
    range.startContainer.parentElement?.dispatchEvent(
      new DragEvent(type, {
        dataTransfer,
        bubbles: true,
        cancelable: true,
        clientX: left,
        clientY: top + height / 2,
      }),
    );
  };
  dragged("dragstart", "rains");
  dragged("drop", "?");
  await expect
    .poll(value)
    .toBe(
      '<p>Artikan: <span xml:lang="en" dir="ltr">rains</span>?</p><p xml:lang="en" dir="ltr">It .</p>',
    );
});

/** platform/staff-interface/questions#Gap in an Arabic sentence */
test("a gap stays within the sentence of its language, and its words have that language in the answer", async () => {
  const { host, field, made, handle, value } = show(
    `<p>Isilah: ${arabic("قرأ أحمد الكتاب")}.</p>`,
    { language: "id", marks: "gap" },
  );
  await chooseWords(field, "أحمد");
  press(buttonOf(host, MARK));
  await expect.poll(() => made.length).toBe(1);
  const id = made[0]?.id ?? "";
  expect(made[0]?.words).toBe(arabic("أحمد"));
  const gap = `<span id="${id}"></span>`;
  expect(value().replace(/<span id="(\w+)"\/>/, '<span id="$1"></span>')).toBe(
    `<p>Isilah: ${arabic(`قرأ ${gap} الكتاب`)}.</p>`,
  );
  handle.current?.unmake("gap", id);
  await expect.poll(value).toBe(`<p>Isilah: ${arabic("قرأ أحمد الكتاب")}.</p>`);
  const whole = show('<p xml:lang="ar" dir="rtl">قرأ أحمد</p>', {
    language: "id",
    marks: "gap",
  });
  await chooseWords(whole.field, "أحمد");
  press(buttonOf(whole.host, MARK));
  await expect.poll(() => whole.made[0]?.words).toBe(arabic("أحمد"));
});

/** platform/staff-interface/questions#Marked words in two languages */
test("words of two languages that are one place are written as one, in no language of their own", async () => {
  const { host, field, made, value } = show(
    `<p>Arti kata ${arabic("كتاب")} apa?</p>`,
    { language: "id", marks: "word" },
  );
  field.focus();
  const [words, word] = [...field.querySelectorAll("p, [lang=ar]")].map(
    (each) => each.firstChild,
  );
  getSelection()?.setBaseAndExtent(words ?? field, 5, word ?? field, 4);
  await drawn();
  press(buttonOf(host, MARK));
  await expect.poll(() => made.length).toBe(1);
  expect(value()).toBe(
    `<p>Arti <span id="${made[0]?.id ?? ""}">kata كتاب</span> apa?</p>`,
  );
});

/** platform/staff-interface/questions#Arabic word typed in an Indonesian sentence */
test.for([
  ["by its keys", (words: string) => userEvent.keyboard(words)],
  [
    "by an input method",
    async (words: string) => {
      for (const word of words.match(/\S+\s*/g) ?? []) {
        const letters = Array.from(word.trimEnd());
        await compose(
          letters.map((_, index) => letters.slice(0, index + 1).join("")),
          word,
        );
      }
    },
  ],
] as const)(
  "an Arabic word with its vowel signs, written %s in an Indonesian sentence, is Arabic by itself",
  async ([, write]) => {
    const { field, value } = show("", { language: "id" });
    field.focus();
    await write("Arti كِتَابٌ adalah buku.");
    await expect.poll(value).toBe(`<p>Arti ${arabic("كِتَابٌ")} adalah buku.</p>`);
    expect(field.textContent).toBe("Arti كِتَابٌ adalah buku.");
    await userEvent.keyboard(SELECT_ALL);
    await write("كتاب، قلم ؟ dan مسجد");
    await expect
      .poll(value)
      .toBe(`<p>${arabic("كتاب، قلم ؟")} dan ${arabic("مسجد")}</p>`);
  },
);

/** platform/staff-interface/questions#Arabic sentence with a name in Latin letters */
test.for([false, true])(
  "an Arabic sentence that is typed is in Arabic as a whole, with its number, its marks, and a name in other letters (in one line: %s)",
  async (isLine) => {
    const sentence = "هل زُرْتَ UIN، في عام 2026؟";
    const { field, value } = show("", { language: "id", isLine });
    field.focus();
    await userEvent.keyboard(sentence);
    await expect
      .poll(value)
      .toBe(
        isLine
          ? arabic(sentence)
          : `<p xml:lang="ar" dir="rtl">${sentence}</p>`,
      );
    const paragraph = field.querySelector("p");
    expect(paragraph && getComputedStyle(paragraph).direction).toBe("rtl");
    // One undo takes away what was typed, and not its language alone.
    await userEvent.keyboard(UNDO);
    await expect.poll(() => field.textContent).not.toBe(sentence);
    expect(field.querySelector("[lang=ar]:empty")).toBeNull();
  },
);

test("a paragraph that its letters gave Arabic follows them on, and one that an author gave it does not", async () => {
  const { field, value } = show('<p xml:lang="ar" dir="rtl">كتاب</p>', {
    language: "id",
  });
  await choose(field, 4, 4);
  await userEvent.keyboard(" artinya buku");
  await expect.poll(value).toBe(`<p>${arabic("كتاب")} artinya buku</p>`);
  await userEvent.keyboard(SELECT_ALL);
  await userEvent.keyboard("buku");
  await expect.poll(value).toBe("<p>buku</p>");

  const given = show('<p xml:lang="ar" dir="rtl">km كتاب</p>', {
    language: "id",
  });
  await choose(given.field, 7, 7);
  await userEvent.keyboard(" dan");
  await expect
    .poll(given.value)
    .toBe('<p xml:lang="ar" dir="rtl">km كتاب dan</p>');
});

test("an Arabic and an Indonesian paragraph that are joined keep their languages, whichever is first", async () => {
  const sentence = "ذهب أحمد.";
  const second = show(
    `<p>Artikan:</p><p xml:lang="ar" dir="rtl">${sentence}</p>`,
    { language: "id" },
  );
  await chooseWords(second.field, "ذهب", true);
  await userEvent.keyboard("{Backspace}");
  await expect.poll(second.value).toBe(`<p>Artikan:${arabic(sentence)}</p>`);
  const first = show(
    `<p xml:lang="ar" dir="rtl">${sentence}</p><p>artinya apa?</p>`,
    { language: "id" },
  );
  await chooseWords(first.field, "artinya", true);
  await userEvent.keyboard("{Backspace}");
  await expect
    .poll(first.value)
    .toBe(`<p>${arabic("ذهب أحمد")}.artinya apa?</p>`);
});

/** platform/staff-interface/questions#Verse pasted from another program */
test.for([
  '<p class="MsoNormal" dir="RTL" style="text-align:right;direction:rtl"><span lang="AR-SA" style="font-size:18pt">VERSE</span></p>',
  '<div lang="en" class="verse"><span class="word">VERSE</span></div>',
])(
  "verses pasted from another program are paragraphs in Arabic: %s",
  async (html) => {
    const verses = ["بِسْمِ ٱللَّهِ ٱلرَّحْمَـٰنِ ٱلرَّحِيمِ ۝١", "ٱلْحَمْدُ لِلَّهِ رَبِّ ٱلْعَـٰلَمِينَ ۝٢"];
    const { field, value } = show("", { language: "id" });
    field.focus();
    paste(field, verses.map((verse) => html.replace("VERSE", verse)).join(""));
    await expect
      .poll(value)
      .toBe(
        verses
          .map((verse) => `<p xml:lang="ar" dir="rtl">${verse}</p>`)
          .join(""),
      );
  },
);

/** platform/staff-interface/questions#Persian words in an Indonesian question */
test("a word that is Persian and not Arabic stays so, and so is the next one", async () => {
  const persian = (words: string) =>
    `<span xml:lang="fa" dir="rtl">${words}</span>`;
  const { host, field, value } = show("", { language: "id" });
  field.focus();
  await userEvent.keyboard("Arti کتاب");
  await expect.poll(value).toBe(`<p>Arti ${arabic("کتاب")}</p>`);
  await chooseWords(field, "کتاب");
  await give(host, "fa");
  expect(value()).toBe(`<p>Arti ${persian("کتاب")}</p>`);
  field.focus();
  await userEvent.keyboard("{End} خوب ini");
  await expect.poll(value).toBe(`<p>Arti ${persian("کتاب خوب")} ini</p>`);
});

test("a word whose end an author gave another language, or none, keeps it as more is written in it", async () => {
  const end = '<span xml:lang="fa" dir="rtl">اب</span>';
  const { field, value } = show(`<p>Arti ${arabic("كت")}${end}</p>`, {
    language: "id",
  });
  await chooseWords(field, "ك", true);
  await userEvent.keyboard("م");
  await expect.poll(value).toBe(`<p>Arti ${arabic("مكت")}${end}</p>`);

  const library = '<span xml:lang="en" dir="ltr">library</span>';
  const suffixed = show(`<p>${library}ny</p>`, { language: "id" });
  suffixed.field.focus();
  await userEvent.keyboard("{End}a");
  await expect.poll(suffixed.value).toBe(`<p>${library}nya</p>`);
});

/** platform/staff-interface/questions#Arabic word that stood there before */
test("an Arabic word that a text had without a language stays so as another word is corrected, and as it is itself", async () => {
  const { field, value } = show("<p>Art كتاب</p>", { language: "id" });
  await choose(field, 3, 3);
  await userEvent.keyboard("i");
  await expect.poll(value).toBe("<p>Arti كتاب</p>");
  await userEvent.keyboard("{End}ة");
  await expect.poll(value).toBe("<p>Arti كتابة</p>");
  // Nor is it new as its deletion is undone, which is a step of its own.
  settle(600);
  await userEvent.keyboard(SELECT_ALL);
  await userEvent.keyboard("{Backspace}");
  await expect.poll(value).toBe("");
  await userEvent.keyboard(UNDO);
  await expect.poll(value).toBe("<p>Arti كتابة</p>");
});

/** platform/staff-interface/questions#Indonesian word in an Arabic question */
test("nothing is guessed in an Arabic text, in which the author gives a word another language", async () => {
  const { host, field, value } = show("", { language: "ar" });
  field.focus();
  await userEvent.keyboard("كلمة buku");
  await expect.poll(value).toBe("<p>كلمة buku</p>");
  await chooseWords(field, "buku");
  await give(host, "id");
  expect(value()).toBe('<p>كلمة <span xml:lang="id" dir="ltr">buku</span></p>');
});

/** platform/staff-interface/questions#Arabic item of a list */
test("the item of a list whose one paragraph is Arabic is Arabic itself, and has its number at its right end", async () => {
  await page.viewport(1024, 640);
  const { field, value } = show("<ol><li>buku</li><li></li></ol>", {
    language: "id",
  });
  const [, item] = field.querySelectorAll("li p");
  getSelection()?.collapse(item ?? field, 0);
  await drawn();
  await userEvent.keyboard("كتاب");
  await expect
    .poll(value)
    .toBe('<ol><li>buku</li><li xml:lang="ar" dir="rtl">كتاب</li></ol>');
  const [first, second] = field.querySelectorAll("li");
  expect(first && getComputedStyle(first).direction).toBe("ltr");
  expect(second && getComputedStyle(second).direction).toBe("rtl");
});
