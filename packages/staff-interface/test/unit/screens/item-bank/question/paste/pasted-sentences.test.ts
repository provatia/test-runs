/** Sentences whose letters mark words of them, and lists that look alike. */
import { expect, test } from "vitest";

import {
  askedOf,
  questionOf,
} from "../../../../../../src/screens/item-bank/question/paste/plain-question.ts";
import { blocksOf } from "../../../../../../src/screens/item-bank/question/paste/reading/reading.ts";
import { pasted, read } from "./told.ts";

/** platform/staff-interface/questions#Underlined words with letters */
test.for([
  [
    "behind them",
    "The [u]boy[/u] (A) [u]go to[/u] (B) school [u]every[/u] (C) day.",
  ],
  [
    "before them",
    "The (A) [u]boy[/u] (B) [u]go to[/u] school (C) [u]every[/u] day.",
  ],
  [
    "within their underline",
    "The [u]boy (A)[/u] [u]go to (B)[/u] school [u]every (C)[/u] day.",
  ],
  [
    "lowered behind them",
    "The [u]boy[/u][sub]A[/sub] [u]go to[/u][sub]B[/sub] school [u]every[/u][sub]C[/sub] day.",
  ],
] as const)("words that letters mark %s are the options", ([, sentence]) => {
  expect(read(`1. ${sentence}`, "Answer: B")).toEqual([
    `${sentence} | A boy, B go to, C every | B`,
  ]);
});

/** platform/staff-interface/questions#Underlined words with letters */
test("words that letters mark are the options where no others stand between them, but for a list", () => {
  const sentence =
    "[u]Para siswa-siswa[/u] (A) [u]Sedang[/u] (B) [u]Belajar[/u] (C) di kelas.";
  expect(
    read(
      `1. ${sentence}`,
      "2. [u]Mana yang tepat?[/u] (A) [u]Bali[/u] (B) [u]Bogor[/u] (C) Medan",
    ),
  ).toEqual([
    `${sentence} | A Para siswa-siswa, B Sedang, C Belajar | ?`,
    "Mana yang tepat? | A Bali, B Bogor, C Medan | ?",
  ]);
});

/** platform/staff-interface/questions#Letters beneath the underlined words */
test("letters beneath marked words, or capitals alone behind them, stand in brackets behind these", () => {
  const marked = "The [u]boy[/u] [u]go to[/u] school [u]every[/u] day.";
  const lettered =
    "The [u]boy[/u] (A) [u]go to[/u] (B) school [u]every[/u] (C) day. | A boy, B go to, C every | B";
  expect(read(`1. ${marked}`, "     A     B        C", "Answer: B")).toEqual([
    lettered,
  ]);
  expect(read(`1. ${marked}`, "\tA\tB\t\tC", "Answer: B")).toEqual([lettered]);
  expect(
    read(
      "1. The [u]boy[/u] A [u]go to[/u] B school [u]every[/u] C day.",
      "Answer: B",
    ),
  ).toEqual([lettered]);
});

/** platform/staff-interface/questions#Underlined words with letters */
test("words in italics, in bold, or in a colour are options as underlined ones are", () => {
  expect(
    read(
      "1. Kata bercetak miring yang salah adalah …",
      "Dia [i]menghimbau[/i] (a) agar [i]seluruh[/i] (b) rakyat [i]bersatu[/i] (c).",
      "Kunci: a",
      "2. The [b]boy[/b] (A) [b]go[/b] (B) to [b]school[/b] (C) [i]daily[/i].",
      "3. The [colour]boy[/colour] (A) [colour]go[/colour] (B) to [colour]school[/colour] (C) daily.",
    ),
  ).toEqual([
    "Kata bercetak miring yang salah adalah …\nDia [i]menghimbau[/i] (a) agar [i]seluruh[/i] (b) rakyat [i]bersatu[/i] (c). | A menghimbau, B seluruh, C bersatu | A",
    "The [b]boy[/b] (A) [b]go[/b] (B) to [b]school[/b] (C) [i]daily[/i]. | A boy, B go, C school | ?",
    "The boy (A) go (B) to school (C) daily. | A boy, B go, C school | ? | color",
  ]);
});

/** platform/staff-interface/questions#Underlined punctuation */
test("punctuation that letters mark is the options, also beside words that are underlined with theirs", () => {
  expect(
    read(
      "1. Ibu membeli apel[u],[/u] (A) jeruk[u];[/u] (B) dan mangga[u].[/u] (C)",
      "Kunci: B",
      "2. Ibu membeli apel[u],[/u] jeruk[u];[/u] dan mangga[u].[/u]",
      "A B C",
      "Kunci: B",
      "3. The [u]boy, (A)[/u] [u]go, (B)[/u] to [u]school, (C)[/u] daily.",
    ),
  ).toEqual([
    "Ibu membeli apel[u],[/u] (A) jeruk[u];[/u] (B) dan mangga[u].[/u] (C) | A ,, B ;, C . | B",
    "Ibu membeli apel[u],[/u] (A) jeruk[u];[/u] (B) dan mangga[u].[/u] (C) | A ,, B ;, C . | B",
    "The [u]boy, (A)[/u] [u]go, (B)[/u] to [u]school, (C)[/u] daily. | A boy, B go, C school | ?",
  ]);
});

/** platform/staff-interface/questions#Underlined words with letters */
test("a sentence from Word whose underlined words have letters asks for one of them", () => {
  const { text } = pasted(
    "<p class=MsoNormal>1. Guppies are sometimes <u>call</u> (A) rainbow fish <u>because of</u> (B) the males\u2019 <u>bright</u> (C) <u>colors</u> (D).</p><p class=MsoNormal>Answer: A</p>",
  );
  expect(read(text)).toEqual([
    "Guppies are sometimes [u]call[/u] (A) rainbow fish [u]because of[/u] (B) the males\u2019 [u]bright[/u] (C) [u]colors[/u] (D). | A call, B because of, C bright, D colors | A",
  ]);
});

/** platform/staff-interface/questions#Letters that nothing shows the words of */
test("a sentence that goes on around letters has these alone as its options, and is named", () => {
  expect(
    read(
      "1. Guppies are sometimes call (A) rainbow fish (B) because of (C) the males' bright (D) colors.",
      "Answer: A",
      "2. The (A) boy go to (B) school every (C) day (D).",
      "Answer: B",
      "3. She (a) go (b) goes (c) gone to school.",
      "4. The boy A. go to B. school C. every day.",
      "5. The boy goes to school each day of the week, and",
      "(A) never (B) come (C) home (D) late.",
      "6. Yang salah: Dia (A) pergi (B) kepasar (C).",
    ),
  ).toEqual([
    "Guppies are sometimes call (A) rainbow fish (B) because of (C) the males' bright (D) colors. | A A, B B, C C, D D | A | marked",
    "The (A) boy go to (B) school every (C) day (D). | A A, B B, C C, D D | B | marked",
    "She (a) go (b) goes (c) gone to school. | A a, B b, C c | ? | marked",
    "The boy A. go to B. school C. every day. | A A, B B, C C | ? | marked",
    "The boy goes to school each day of the week, and\n(A) never (B) come (C) home (D) late. | A A, B B, C C, D D | ? | marked",
    "Yang salah: Dia (A) pergi (B) kepasar (C). | A A, B B, C C | ? | marked",
  ]);
});

/** platform/staff-interface/questions#Letters that nothing shows the words of */
test("options that are letters have no others before them", () => {
  const [block] = blocksOf("1. She (A) go (B) goes (C) gone home.\nAnswer: B");
  if (block?.kind !== "question") {
    throw new Error("It was not read.");
  }
  expect(askedOf(block.question, {})).toContain('class="qti-labels-none"');
  expect(questionOf(block.question, {}, "en")).toMatchObject({
    text: "<p>She (A) go (B) goes (C) gone home.</p>",
    options: [{ text: "A" }, { text: "B" }, { text: "C" }],
    look: { labels: "none" },
    right: "B",
  });
});

/** platform/staff-interface/questions#List behind the words of a question */
test("a list on the line of a question is its options, also where these have marked words", () => {
  expect(
    read(
      "1. The capital is (A) Paris (B) London (C) Rome (D) Berlin",
      "2. The capital is (A) Paris (B) London (C) Rome.",
      "3. Ikan bernapas dengan A. insang B. paru-paru C. kulit",
      "4. Fish breathe with: (A) gills (B) lungs (C) skin.",
      "5. Fish breathe with …. (A) gills (B) lungs (C) skin.",
      "6. Which is right? (A) [u]a[/u] cat (B) [u]an[/u] cat (C) [u]the[/u] cat",
      "7. The boy\t(A) goes\t(B) went\t(C) gone",
      "8. The number is (A) 12 (B) 15 (C) 18",
    ),
  ).toEqual([
    "The capital is | A Paris, B London, C Rome, D Berlin | ?",
    "The capital is | A Paris, B London, C Rome. | ?",
    "Ikan bernapas dengan | A insang, B paru-paru, C kulit | ?",
    "Fish breathe with: | A gills, B lungs, C skin. | ?",
    "Fish breathe with …. | A gills, B lungs, C skin. | ?",
    "Which is right? | A [u]a[/u] cat, B [u]an[/u] cat, C [u]the[/u] cat | ?",
    "The boy | A goes, B went, C gone | ?",
    "The number is | A 12, B 15, C 18 | ?",
  ]);
});

/** platform/staff-interface/questions#List beneath its question */
test("a list on the line beneath a question that ends as one does is its options", () => {
  const list = "a) merah b) putih c) biru d) hijau";
  const listed = "A merah, B putih, C biru, D hijau";
  for (const asked of [
    ...["Warna langit adalah ....", "Warna langit adalah"],
    ...["Apa warna langit?", "Pilih warna langit:"],
  ]) {
    expect(read(`1. ${asked}`, list, "Jawaban: c")).toEqual([
      `${asked} | ${listed} | C`,
    ]);
  }
  const sentence = "She (a) go (b) goes (c) gone to school.";
  expect(read("1. Which is right?", sentence)).toEqual([
    `Which is right?\n${sentence} | A a, B b, C c | ? | marked`,
  ]);
});

/** platform/staff-interface/questions#List behind adalah */
test('a list behind "adalah" is the options that complete the question, whatever looks its words have', () => {
  for (const [start, end] of [
    ["", ""],
    ["[u]", "[/u]"],
  ] as const) {
    const listed = (letters: readonly string[]) =>
      ["merah", "putih", "biru"]
        .map((word, at) => `${letters[at] ?? ""} ${start}${word}${end}`)
        .join(" ");
    expect(
      read(
        `1. Warna bendera adalah ${listed(["(a)", "(b)", "(c)"])}`,
        "Kunci: a",
        `2. Warna bendera ialah ${listed(["(A)", "(B)", "(C)"])}`,
      ),
    ).toEqual([
      "Warna bendera adalah | A merah, B putih, C biru | A",
      "Warna bendera ialah | A merah, B putih, C biru | ?",
    ]);
  }
  const sentence = "Dia adalah (A) seorang (B) guru yang (C) baik (D).";
  expect(read(`1. ${sentence}`, "Kunci: A")).toEqual([
    `${sentence} | A A, B B, C C, D D | A | marked`,
  ]);
});

test("boxes that look unlike the words are no parts before the letters of options", () => {
  expect(
    read(
      "1. Which is red?",
      "[b]\u2610[/b] A. Venus  [b]\u2611[/b] [b]B.[/b] Mars  [b]\u2610[/b] C. Io",
      "Answer: B",
    ),
  ).toEqual(
    read(
      "1. Which is red?",
      "\u2610 A. Venus  \u2611 B. Mars  \u2610 C. Io",
      "Answer: B",
    ),
  );
});

/** platform/staff-interface/questions#Letters in a sentence */
test("options beneath a sentence with marked words are those of the question", () => {
  expect(
    read(
      "1. The [u]boy[/u] (A) [u]go[/u] (B) to [u]school[/u] (C) daily.",
      "A. boys",
      "B. goes",
      "C. schools",
      "Answer: B",
      "2. Presiden menghimbau (1) agar seluruh (2) rakyat bersatu (3).",
      "A. (1)",
      "B. (2)",
      "C. (3)",
      "Kunci: A",
      "3. The [u]boy[/u] A [u]go[/u] B to [u]school[/u] C daily.",
      "Which part is wrong?",
      "",
      "A. boy",
      "B. go",
      "C. school",
      "Answer: B",
      "4. The [u]boy[/u] (A) [u]go[/u] (B) to [u]school[/u] (C) daily.",
      "",
      "5. Next?",
      "A. x",
      "B. y",
    ),
  ).toEqual([
    "The [u]boy[/u] (A) [u]go[/u] (B) to [u]school[/u] (C) daily. | A boys, B goes, C schools | B",
    "Presiden menghimbau (1) agar seluruh (2) rakyat bersatu (3). | A (1), B (2), C (3) | A",
    "The [u]boy[/u] A [u]go[/u] B to [u]school[/u] C daily.\nWhich part is wrong? | A boy, B go, C school | B",
    "The [u]boy[/u] (A) [u]go[/u] (B) to [u]school[/u] (C) daily. | A boy, B go, C school | ?",
    "Next? | A x, B y | ?",
  ]);
  expect(
    read(
      "The [u]boy[/u] (A) [u]go[/u] (B) to [u]school[/u] (C) daily.",
      "",
      "Which is red?",
      "A. Venus",
      "B. Mars",
    ),
  ).toEqual([
    "The [u]boy[/u] (A) [u]go[/u] (B) to [u]school[/u] (C) daily. | A boy, B go, C school | ?",
    "Which is red? | A Venus, B Mars | ?",
  ]);
});
