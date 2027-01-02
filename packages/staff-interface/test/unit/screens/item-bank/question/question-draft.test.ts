/** A question as it is written, and as the API takes and gives it. */
import type { Question, StoredQuestion } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";

import {
  gapOf,
  rightOf,
  withChoice,
  withGap,
  withGapFor,
} from "../../../../../src/screens/item-bank/question/answers/gaps.ts";
import type { Asked } from "../../../../../src/screens/item-bank/question/answers/asked.ts";
import { lookSettings } from "../../../../../src/screens/item-bank/question/answers/look.ts";
import { withKind } from "../../../../../src/screens/item-bank/question/answers/kind-change.ts";
import {
  emptyParts,
  freePart,
  within,
} from "../../../../../src/screens/item-bank/question/answers/parts.ts";
import {
  withEntries,
  withMatch,
  withMatchText,
  withoutMatch,
  withPair,
} from "../../../../../src/screens/item-bank/question/answers/pairs.ts";
import {
  measured,
  rightPlaces,
  withoutPlace,
  withPlace,
} from "../../../../../src/screens/item-bank/question/answers/picture.ts";
import {
  type Draft,
  draftOf,
  emptyDraft,
  faultsOf,
  likeOf,
  newQuestionAt,
  questionOf,
  requestOf,
} from "../../../../../src/screens/item-bank/question/draft.ts";

const EMPTY = emptyDraft("en", ["True", "False"]);

/** `question` as the API gives it. */
function stored(question: Question): StoredQuestion {
  return {
    id: "itm_1",
    version: 1,
    root: "root_1",
    path: "items/one.xml",
    question,
  };
}

const COMMON = { language: "en", text: "<p>Text</p>", points: 1 } as const;
const OPTIONS = [
  { id: "A", text: "Venus" },
  { id: "B", text: "Mars" },
  { id: "C", text: "<strong>Earth</strong>" },
];

/** A text with two gaps, and one with two words to mark. */
const GAPPED = '<p>The <span id="g1"/> has <span id="g2"/> moons.</p>';
const MARKED =
  '<p>She <span id="w1">go</span> <em><span id="w2">home</span></em>.</p>';

/** A question of each kind that is written here. */
const QUESTIONS: Readonly<Record<string, Question>> = {
  "one answer that costs": {
    ...COMMON,
    kind: "one_answer",
    options: OPTIONS,
    right: "B",
    wrong_costs: 0.25,
    explanation: "<p>Iron.</p>",
  },
  "options with points": {
    kind: "one_answer",
    language: "en",
    text: "<p>Text</p>",
    options: OPTIONS.map((option, index) => ({ ...option, points: index })),
    right: "C",
  },
  "several answers": {
    ...COMMON,
    kind: "several_answers",
    options: OPTIONS,
    right: ["A", "C"],
    points_for: "each",
    look: { order: "as_written" },
  } as Question,
  "several answers of which wrong ones cost nothing": {
    ...COMMON,
    kind: "several_answers",
    options: OPTIONS,
    right: ["A", "C"],
    points_for: "each_right",
    choose: { greatest: 2 },
  },
  statements: {
    ...COMMON,
    kind: "statements",
    columns: OPTIONS.slice(0, 2),
    statements: [{ id: "S1", text: "Red", right: ["B"] }],
  },
  "typed number": {
    ...COMMON,
    kind: "typed",
    answer: "number",
    accepted: ["2.5"],
  },
  "typed text": {
    ...COMMON,
    kind: "typed",
    answer: "text",
    accepted: ["Mars", "Planet Mars"],
  },
  essay: {
    ...COMMON,
    kind: "essay",
    least_words: 100,
    greatest_words: 200,
    guide: "<p>Two reasons.</p>",
  },
  spoken: {
    ...COMMON,
    kind: "spoken",
    prepare_seconds: 0,
    speak_seconds: 60,
  },
  pairs: {
    ...COMMON,
    kind: "statements",
    as_pairs: true,
    columns: OPTIONS.map((option, index) =>
      index === 0 ? option : { ...option, takes: index },
    ),
    statements: [
      { id: "S1", text: "Red", right: ["C"] },
      { id: "S2", text: "Hot", right: ["A", "C"] },
    ],
    points_for: "each",
    choose: { least: 2, greatest: 3, text: "Match two or three." },
  },
  "gaps with lists": {
    ...COMMON,
    kind: "gaps",
    text: GAPPED,
    filled: "from_list",
    gaps: [
      { id: "g1", choices: OPTIONS, right: "B" },
      { id: "g2", choices: OPTIONS.slice(1), right: "C" },
    ],
  },
  "parts with points of their own": {
    language: "en",
    kind: "parts",
    title: "Two questions",
    sounds: [{ file: "a.mp3", plays: 2, tests_listening: true }],
    parts: [
      {
        id: "a",
        kind: "one_answer",
        text: '<audio src="a.mp3"/><p>Which?</p>',
        points: 2,
        options: OPTIONS,
        right: "B",
        wrong_costs: 0.5,
        look: { labels: "none" },
      },
      {
        id: "b",
        kind: "gaps",
        text: GAPPED,
        points: 1,
        points_for: "each",
        filled: "typed",
        gaps: [
          { id: "g1", answer: "text", accepted: ["planet"] },
          { id: "g2", answer: "number", accepted: ["2"], width: 3 },
        ],
      },
    ],
  },
  "parts that are right together": {
    ...COMMON,
    kind: "parts",
    parts: [
      { id: "p1", kind: "words", text: MARKED, right: ["w1"] },
      {
        id: "p2",
        kind: "one_answer",
        text: "<p>What should stand there?</p>",
        options: OPTIONS,
        right: "A",
      },
    ],
  },
  "gaps with a bank": {
    ...COMMON,
    kind: "gaps",
    text: GAPPED,
    filled: "from_bank",
    bank: OPTIONS.map((option, index) =>
      index === 0 ? option : { ...option, uses: index },
    ),
    gaps: [
      { id: "g1", right: "B" },
      { id: "g2", right: "A" },
    ],
    points_for: "each",
  },
  "gaps to type in": {
    ...COMMON,
    kind: "gaps",
    text: GAPPED,
    filled: "typed",
    gaps: [
      { id: "g1", answer: "text", accepted: ["Mars & co"], width: 12 },
      { id: "g2", answer: "number", accepted: ["2.5"] },
    ],
  },
  "gaps with dashes": {
    ...COMMON,
    kind: "gaps",
    text: GAPPED,
    filled: "typed",
    gaps: [
      { id: "g1", answer: "text", accepted: ["net", "nets"], width: 4 },
      { id: "g2", answer: "number", accepted: ["12"], width: 2 },
    ],
    dashes: true,
  },
  "marked words": {
    ...COMMON,
    kind: "words",
    text: MARKED,
    right: ["w2"],
    points_for: "each",
    choose: { greatest: 1 },
  },
  "marked words of which wrong ones cost nothing": {
    ...COMMON,
    kind: "words",
    text: MARKED,
    right: ["w2"],
    points_for: "each_right",
    choose: { greatest: 1 },
  },
};

/** The change of the question `name` of {@link QUESTIONS}. */
function changeOf(name: string): Draft {
  const question = QUESTIONS[name];
  const draft = question && draftOf(stored(question), "", EMPTY);
  if (draft === undefined) {
    throw new Error(`${name} is not written here`);
  }
  return draft;
}

test.for(Object.entries(QUESTIONS))(
  "a saved question is sent again as it was where nothing is changed: %s",
  ([, question]) => {
    const draft = draftOf(stored(question), "", EMPTY);
    expect(draft && questionOf(draft)).toEqual(question);
  },
);

/** platform/staff-interface/accessibility#Right number opened again */
test("the numbers of a stored question stand in its fields as the language of the page writes them, and are sent as they were", () => {
  const { documentElement: page } = document;
  const { lang } = page;
  onTestFinished(() => {
    page.lang = lang;
  });
  const typed = {
    ...COMMON,
    kind: "typed",
    answer: "number",
    accepted: ["1.234"],
    points: 1.5,
    wrong_costs: 0.25,
  } as const;
  for (const [language, fields] of [
    ["id", { accepted: ["1,234"], points: "1,5", wrongCosts: "0,25" }],
    ["en", { accepted: ["1.234"], points: "1.5", wrongCosts: "0.25" }],
  ] as const) {
    page.lang = language;
    const draft = draftOf(stored(typed), "", EMPTY);
    expect(draft).toMatchObject(fields);
    expect(draft && questionOf(draft)).toEqual(typed);
  }
  page.lang = "id";
  for (const question of Object.values(QUESTIONS)) {
    const draft = draftOf(stored(question), "", EMPTY);
    expect(draft && questionOf(draft)).toEqual(question);
  }
});

test.for(Object.entries(QUESTIONS))(
  "another like a question asks the same, in the root of its files: %s",
  ([, question]) => {
    const like = likeOf(
      { ...stored(question), path: "one.xml" },
      "Planets",
      EMPTY,
    );
    expect(like?.topic).toBe("Planets");
    // Its title is made of its own words, as the test below has it.
    expect({ ...(like && requestOf(like)), title: "" }).toEqual({
      ...question,
      root: "root_1",
      title: "",
    });
  },
);

/** platform/staff-interface/questions#Picture of a question from a package */
test("another like a question names each file from the head of the root, where it is stored", () => {
  const at = (named: (file: string) => string): Question => ({
    ...COMMON,
    kind: "one_answer",
    text: `<p>Which is red, and not <code>src="../a.png"</code>? <img src="${named("mars.png")}" alt="Two planets" /> <img src="https://example.org/b.png" alt="Another" /></p><p><audio src="${named("red.mp3")}"></audio><video src="${named("rust.mp4")}"></video></p>`,
    options: [
      { id: "A", text: `<img src="${named("a.png")}" alt="Mars" />` },
      { id: "B", text: "Venus" },
    ],
    right: "A",
    sounds: [
      {
        file: named("red.mp3"),
        transcript: `<p>Red <img src="${named("a.png")}" alt="Mars" /></p>`,
      },
    ],
    videos: [
      {
        file: named("rust.mp4"),
        captions: { file: named("rust.vtt"), language: "en" },
      },
    ],
    explanation: `<p>Rust <img src="${named("a.png")}" alt="Mars" /></p>`,
  });
  const like = likeOf(
    {
      ...stored(at((file) => `../media/${file}`)),
      path: "items/red.xml",
      passage: "stm_1",
    },
    "",
    EMPTY,
  );
  expect(like && requestOf(like)).toEqual({
    ...at((file) => `media/${file}`),
    passage: "stm_1",
  });
  expect(like).toMatchObject({ root: "root_1", path: "" });
});

test("a new question is kept apart by what its address asks of it", () => {
  const at = (query: string) => newQuestionAt(new URLSearchParams(query));
  expect(at("")).toEqual({
    path: "/item-bank/questions/new",
    previewPath: "/item-bank/questions/new/preview",
    draftKey: "question",
  });
  expect(at("passage=stm_1")).toEqual({
    path: "/item-bank/questions/new?passage=stm_1",
    previewPath: "/item-bank/questions/new/preview?passage=stm_1",
    draftKey: "question passage=stm_1",
  });
});

test("a right answer that reads as the tag of a picture names no file", () => {
  const question = {
    ...COMMON,
    kind: "typed",
    answer: "text",
    accepted: ['<img src="a.png">'],
  } as const;
  const like = likeOf(
    { ...stored(question), path: "items/tag.xml" },
    "",
    EMPTY,
  );
  expect(like && requestOf(like)).toMatchObject({
    accepted: question.accepted,
  });
});

test("another like a question is titled by its own words, or by the title of the first where it has none", () => {
  const titled = (text: string) =>
    likeOf(
      stored({
        kind: "one_answer",
        language: "en",
        title: "Red planet",
        text,
        options: [
          { id: "A", text: "1" },
          { id: "B", text: "2" },
        ],
        right: "A",
        points: 1,
        ...(text.includes("<audio") && {
          sounds: [{ file: "red.mp3", tests_listening: true }],
        }),
      }),
      "",
      EMPTY,
    );
  const worded = titled("<p>Which is red?</p>");
  expect(worded && questionOf(worded)?.title).toBeUndefined();
  const wordless = titled('<p><audio src="red.mp3"></audio></p>');
  expect(wordless && questionOf(wordless)?.title).toBe("Red planet");
});

/** How many right answers those of `QUESTIONS` have that have several. */
const ANSWERS: Readonly<Record<string, number>> = {
  "several answers": 2,
  "several answers of which wrong ones cost nothing": 2,
  pairs: 3,
  "gaps with lists": 2,
  "parts with points of their own": 3,
  "parts that are right together": 2,
  "gaps with a bank": 2,
  "gaps to type in": 2,
  "gaps with dashes": 2,
};

test.for(Object.entries(QUESTIONS))(
  "each right answer is a question of its own where its author says so: %s",
  ([name, question]) => {
    const draft = draftOf(stored(question), "", EMPTY);
    const each = draft && questionOf({ ...draft, isQuestionEach: true });
    expect(each?.questions).toBe(ANSWERS[name]);
    // Its author says otherwise once it was saved so.
    const saved = each && draftOf(stored(each), "", EMPTY);
    expect(saved?.isQuestionEach).toBe(name in ANSWERS);
    const one = saved && questionOf({ ...saved, isQuestionEach: false });
    expect(one?.questions).toBeUndefined();
  },
);

/** platform/questions#Imported item without a language */
test("an imported question without a language is saved in that of a new one", () => {
  const lacking = {
    title: "Dust",
    text: "<p>Why is Mars red?</p>",
    points: 1,
    kind: "essay",
  } as const;
  const draft = draftOf(stored(lacking), "", emptyDraft("id", []));
  expect(draft && questionOf(draft)).toEqual({ ...lacking, language: "id" });
});

/** platform/questions#Gap taken out of notes */
/** platform/questions#Text whose gaps are one question */
test("the questions of a text are counted from its gaps as it is saved, and are one where nobody chose so", () => {
  const notes = {
    ...COMMON,
    kind: "gaps",
    text: `${GAPPED}<p>It is <span id="g3"/>.</p>`,
    filled: "typed",
    gaps: ["g1", "g2", "g3"].map((id) => ({
      id,
      answer: "text",
      accepted: ["Mars"],
    })),
  } as const satisfies Question;
  const without = (questions: object) => {
    const draft = draftOf(stored({ ...notes, ...questions }), "", EMPTY);
    return draft && questionOf({ ...draft, text: GAPPED })?.questions;
  };
  expect(without({ questions: 3 })).toBe(2);
  expect(without({})).toBeUndefined();
  expect(without({ questions: 5 })).toBe(5);
});

/** `Stated` with each member it may leave out, at any depth. */
type Whole<Stated> = Stated extends object
  ? { [Member in keyof Stated]-?: Whole<NonNullable<Stated[Member]>> }
  : Stated;

/** Every member of a question of the kind `Kind`. */
type WholeOf<Kind extends Question["kind"]> = Whole<
  Extract<Question, { kind: Kind }>
>;

/** All that a question may state whatever its kind. */
const WHOLE = {
  ...COMMON,
  title: "Kept title",
  questions: 10,
  instructions: "<p>Work alone.</p>",
  explanation: "<p>Iron.</p>",
  text: '<p><span data-catalog-idref="h1">Text</span></p><audio src="a.mp3"></audio><video src="a.mp4"></video>',
  sounds: [
    {
      file: "a.mp3",
      tests_listening: false,
      transcript: "Listen.",
      plays: 2,
      starts_by_itself: true,
      repeats_by_itself: true,
    },
  ],
  videos: [
    {
      file: "a.mp4",
      says_nothing: false,
      captions: { file: "a.vtt", language: "en" },
    },
  ],
  help: [
    {
      id: "h1",
      explanation: "<p>A planet.</p>",
      translations: [{ language: "id", text: "Planet" }],
      signed: { file: "s.mp4", language: "ase" },
    },
  ],
  look: {
    columns: 2,
    kept: ["qti-input-width-10"],
    labels: "none",
    lines: 3,
    width: 10,
    words_side: "top",
  },
} as const satisfies Partial<WholeOf<"essay">>;

const CHOOSE = { least: 1, greatest: 2, text: "Choose one or two." };

/** platform/questions#Number that is not that of the answers */
test("a question that states everything keeps it all where its explanation alone is changed", () => {
  const several: WholeOf<"several_answers"> = {
    ...WHOLE,
    kind: "several_answers",
    options: OPTIONS,
    right: ["A", "C"],
    points_for: "each",
    choose: CHOOSE,
  };
  const statements: Omit<WholeOf<"statements">, "as_pairs"> = {
    ...WHOLE,
    kind: "statements",
    columns: OPTIONS.map((option) => ({ ...option, takes: 1 })),
    statements: [
      { id: "S1", text: "Red", right: ["B"] },
      { id: "S2", text: "Hot", right: ["A"] },
    ],
    points_for: "each",
    choose: CHOOSE,
  };
  const typed: WholeOf<"typed"> = {
    ...WHOLE,
    kind: "typed",
    answer: "text",
    accepted: ["Mars"],
    wrong_costs: 0.5,
  };
  const essay: WholeOf<"essay"> = {
    ...WHOLE,
    kind: "essay",
    least_words: 10,
    greatest_words: 20,
    guide: "<p>Two reasons.</p>",
  };
  const spoken: WholeOf<"spoken"> = {
    ...WHOLE,
    kind: "spoken",
    prepare_seconds: 10,
    speak_seconds: 20,
    begin_early: true,
    playback: true,
    guide: "<p>Two reasons.</p>",
  };
  const pairs: WholeOf<"statements"> = { ...statements, as_pairs: true };
  for (const question of [several, statements, typed, essay, spoken, pairs]) {
    const draft = draftOf(stored(question), "", EMPTY);
    const explanation = "<p>Rust.</p>";
    expect(draft && questionOf({ ...draft, explanation })).toEqual({
      ...question,
      explanation,
    });
  }
});

/** The kinds and places of what `draft` lacks beside its text. */
function lacks(draft: Partial<Draft>): readonly (readonly string[])[] {
  return faultsOf({ ...EMPTY, text: "<p>Text</p>", ...draft }).map(
    ({ kind, at }) => [kind, at],
  );
}

test("the least words of an essay may be its greatest, which is no less than 1", () => {
  const limitedTo = (leastWords: string, greatestWords: string) =>
    lacks({ kind: "essay", leastWords, greatestWords });
  expect(limitedTo("100", "100")).toEqual([]);
  expect(limitedTo("", "1")).toEqual([]);
  for (const [least, greatest] of [
    ["", "0"],
    ["101", "100"],
  ] as const) {
    expect(limitedTo(least, greatest)).toEqual([["words", "question-words"]]);
  }
});

test("each kind says what it lacks, and where", () => {
  expect(lacks({ kind: "several_answers" })).toEqual([
    ["rights", "question-options"],
    ["options", "question-option-A"],
  ]);
  expect(lacks({ kind: "statements" })).toEqual([
    ["statements", "question-statement-C"],
  ]);
  expect(
    lacks({ kind: "statements", statements: [{ id: "S", text: "Red" }] }),
  ).toEqual([["statement", "question-judged-S"]]);
  // The column that judged it holds nothing any more.
  expect(
    lacks({
      kind: "statements",
      columns: ["True", "False", ""].map((text) => ({ id: `c${text}`, text })),
      statements: [{ id: "S", text: "Red", right: "c" }],
    }),
  ).toEqual([["statement", "question-judged-S"]]);
  expect(lacks({ kind: "typed" })).toEqual([
    ["accepted", "question-accepted-0"],
  ]);
  expect(lacks({ kind: "typed", accepted: ["2", "two"] })).toEqual([
    ["number", "question-accepted-1"],
  ]);
  expect(
    lacks({ kind: "essay", leastWords: "200", greatestWords: "100" }),
  ).toEqual([["words", "question-words"]]);
  expect(lacks({ kind: "spoken", speakSeconds: "0" })).toEqual([
    ["speak", "question-speak"],
  ]);
  expect(lacks({ kind: "essay", points: "1.255" })).toEqual([
    ["points", "question-points"],
  ]);
});

test("what is missing is listed in the order of the screen", () => {
  const picture = '<p><img src="a.png"/></p>';
  const places = lacks({
    kind: "typed",
    points: "x",
    topic: "a".repeat(201),
    explanation: picture,
    wrongCosts: "x",
    look: { ...EMPTY.look, width: "x" },
    instructions: picture,
  }).map(([, at]) => at);
  expect(places).toEqual([
    "question-accepted-0",
    "question-points",
    "question-topic",
    "question-explanation",
    "question-wrongCosts",
    "question-look",
    "question-instructions",
  ]);
});

test("a sound asks for what is heard, unless the question tests listening", () => {
  const text = '<p>Listen.</p><audio src="a.mp3"></audio>';
  const essay = { kind: "essay", text } as const;
  const asked = [["transcript", "question-sound-0"]];
  expect(lacks(essay)).toEqual(asked);
  const heard = (tests_listening: boolean) =>
    lacks({ ...essay, sounds: [{ file: "a.mp3", tests_listening }] });
  expect(heard(true)).toEqual([]);
  expect(heard(false)).toEqual(asked);
});

/** platform/staff-interface/questions#Recording in two parts */
test("a file that a question plays twice is to be deleted where it stands again", () => {
  const audio = '<audio src="a.mp3"></audio>';
  const video = '<video src="a.mp4"></video>';
  const sounds = [{ file: "a.mp3", tests_listening: true }] as const;
  const aids = { help: {}, videos: [{ file: "a.mp4", says_nothing: true }] };
  const essay = { kind: "essay", sounds, aids } as const;
  const both = `<p>Listen.</p>${audio}${video}`;
  expect(lacks({ ...essay, text: both })).toEqual([]);
  for (const file of [audio, video]) {
    expect(lacks({ ...essay, text: `${file}<p>Again</p>${file}` })).toEqual([
      ["playedTwice", "question-text"],
    ]);
    const parts = emptyParts(EMPTY).map((part) => ({
      ...part,
      kind: "typed" as const,
      accepted: ["2"],
      text: `<p>How many?</p>${file}`,
      sounds,
    }));
    const again = ["playedTwice", "question-part-p2-text"];
    expect(lacks({ kind: "parts", aids, parts })).toEqual([again]);
    expect(lacks({ kind: "parts", aids, sounds, text: file, parts })).toEqual([
      ["playedTwice", "question-part-p1-text"],
      again,
    ]);
  }
});

test("what is played stands before the first gap of a bank and the first marked word", () => {
  const audio = '<audio src="a.mp3"></audio>';
  const sounds = [{ file: "a.mp3", tests_listening: true }] as const;
  const late = [["playedLate", "question-text"]];
  const marked = { kind: "words", rightWords: ["w1"], sounds } as const;
  expect(lacks({ ...marked, text: audio + MARKED })).toEqual([]);
  expect(lacks({ ...marked, text: MARKED + audio })).toEqual(late);
  const text = '<p>Mars has <span id="g1"/> moons.</p>';
  const bank = {
    words: OPTIONS.map((option) => ({ ...option, takes: 1 })),
    shown: ["A", "B", "C"],
  };
  const gapped = (filled: Draft["gaps"]["filled"]) => ({
    kind: "gaps" as const,
    sounds,
    gaps: {
      ...withGap(EMPTY.gaps, "g1", { word: "A", accepted: ["2"] }),
      filled,
      bank,
    },
  });
  expect(lacks({ ...gapped("from_bank"), text: audio + text })).toEqual([]);
  expect(lacks({ ...gapped("from_bank"), text: text + audio })).toEqual(late);
  expect(lacks({ ...gapped("typed"), text: text + audio })).toEqual([]);
});

/** platform/questions#Every word of a transcript to mark */
test("a text has 50 gaps at most, or 300 words to mark", () => {
  const marking = (count: number, words: string) =>
    Array.from(
      { length: count },
      (_, index) => `<span id="w${String(index)}">${words}</span> `,
    ).join("");
  const marked = (count: number) =>
    lacks({
      kind: "words",
      rightWords: ["w1"],
      text: `<p>${marking(count, "go")}</p>`,
    });
  expect(marked(300)).toEqual([]);
  expect(marked(301)).toEqual([["manyWords", "question-text"]]);
  const gapped = (count: number) =>
    lacks({ kind: "gaps", text: `<p>Mars ${marking(count, "")}</p>` });
  const tooMany = ["manyGaps", "question-text"];
  expect(gapped(50)).not.toContainEqual(tooMany);
  expect(gapped(51)).toContainEqual(tooMany);
});

test("a right answer and what tells how many to choose have 200 characters at most", () => {
  const long = "\u{1f600}".repeat(200);
  const typed = (accepted: string) =>
    lacks({ kind: "typed", answer: "text", accepted: ["Mars", accepted] });
  expect(typed(` ${long} `)).toEqual([]);
  expect(typed(`${long}.`)).toEqual([["long", "question-accepted-1"]]);
  const marked = (text: string) =>
    lacks({
      kind: "words",
      text: MARKED,
      rightWords: ["w1"],
      choose: { least: "1", greatest: "", text },
    });
  expect(marked(long)).toEqual([]);
  expect(marked(`${long}.`)).toEqual([["long", "question-choose-text"]]);
});

/** A picture of 200 by 100 pixels with a place of each shape. */
const PICTURE = {
  file: "map.png",
  description: "A map",
  width: 200,
  height: 100,
};
const SHAPES = [
  { shape: "rectangle", left: 20, top: 10, width: 40, height: 30 },
  { shape: "circle", x: 100, y: 30, radius: 15 },
  {
    shape: "outline",
    corners: [
      [150, 20],
      [190, 30],
      [160, 70],
    ],
  },
] as const;

test("a picture whose places are chosen, and one that is labelled, are stated as they were stored", () => {
  const places = SHAPES.map((shape, index) => ({
    id: `p${String(index)}`,
    name: `Town ${String(index)}`,
    ...shape,
  }));
  const shared = {
    title: "Towns",
    language: "en",
    text: "<p>Text</p>",
    points: 2,
    picture: PICTURE,
    points_for: "each",
  } as const;
  const choosing = {
    ...shared,
    kind: "places",
    places,
    right: ["p0", "p2"],
    choose: { least: 1, greatest: 3 },
  } as const;
  const labelling = {
    ...shared,
    kind: "labels",
    places: places.map((place) => ({ ...place, right: "w1" })),
    bank: [
      { id: "w1", text: "Port", uses: 3 },
      { id: "w2", text: "Mine", uses: 1 },
    ],
  } as const;
  const free = {
    ...choosing,
    points_for: "each_right",
    choose: { greatest: 2 },
  } as const;
  for (const question of [choosing, free, labelling]) {
    const draft = draftOf(stored(question), "", EMPTY);
    if (draft === undefined) {
      throw new Error("the question is not written here");
    }
    expect(faultsOf(draft)).toEqual([]);
    expect(questionOf(draft)).toEqual(question);
  }
});

test("a picture asks for its description, a place for its name, and either kind for what is right", () => {
  const { picture: none } = EMPTY;
  expect(lacks({ kind: "places" })).toEqual([["picture", "question-picture"]]);
  const unread = { ...none, ...PICTURE, isMeasured: false };
  expect(lacks({ kind: "places", picture: unread })).toContainEqual([
    "picture",
    "question-picture",
  ]);
  const bare = { ...none, ...PICTURE, description: " ", isMeasured: true };
  expect(lacks({ kind: "places", picture: bare })).toEqual([
    ["pictureShows", "question-picture-shows"],
    ["places", "question-places"],
  ]);
  const { id, picture } = withPlace({ ...bare, description: "Map" }, SHAPES[0]);
  expect(lacks({ kind: "places", picture })).toEqual([
    ["rightPlace", "question-places-right"],
    ["placeName", `question-place-${id}-name`],
  ]);
  expect(lacks({ kind: "labels", picture })).toEqual([
    ["bank", "question-bank"],
    ["placeName", `question-place-${id}-name`],
    ["placeWord", `question-place-${id}-word`],
  ]);
});

test("a place that was removed gives its mark to no other", () => {
  const { id, picture } = withPlace(EMPTY.picture, SHAPES[0]);
  const again = withPlace(
    withoutPlace({ ...picture, rights: [id] }, id),
    SHAPES[1],
  );
  expect(rightPlaces(again.picture)).toEqual([]);
  expect(
    withoutPlace(again.picture, again.id).places.concat(
      withoutPlace(withPlace(picture, SHAPES[1]).picture, id).places,
    ),
  ).toMatchObject([SHAPES[1]].map((shape) => ({ shape })));
});

test("the first of the places marked right is the right one once candidates choose one", () => {
  const { id: first, picture } = withPlace(EMPTY.picture, SHAPES[0]);
  const { id: second, picture: both } = withPlace(picture, SHAPES[1]);
  const rightWith = (greatest: string) =>
    rightPlaces({
      ...both,
      rights: [second, first],
      choose: { ...both.choose, greatest },
    });
  expect(rightWith("")).toEqual([first, second]);
  expect(rightWith("1")).toEqual([first]);
  const left = withoutPlace({ ...both, rights: [second, first] }, first);
  expect(rightPlaces(left)).toEqual([second]);
});

test("another picture has the places where they stood on the one before it", () => {
  const { picture } = withPlace({ ...EMPTY.picture, ...PICTURE }, SHAPES[0]);
  expect(measured(picture, { width: 400, height: 50 }).places).toMatchObject([
    { shape: { shape: "rectangle", left: 40, top: 5, width: 80, height: 15 } },
  ]);
});

test("help and captions are kept with the words and the videos of every text, and go with them", () => {
  const helped = (id: string) =>
    `<p>Its <span data-catalog-idref="${id}">orbit</span>.</p>`;
  const video = (file: string) => `<video src="${file}"></video>`;
  const question = {
    kind: "parts",
    language: "en",
    text: `${helped("h1")}${video("a.mp4")}`,
    explanation: `${helped("h2")}${video("b.mp4")}`,
    parts: ["p1", "p2"].map((id) => ({
      id,
      kind: "typed" as const,
      text: helped(`${id}-h1`),
      points: 1,
      answer: "text" as const,
      accepted: ["Mars"],
    })),
    help: [
      {
        id: "h1",
        explanation: "A path.",
        signed: { file: "s.mp4", language: "ase" },
      },
      { id: "h2", translations: [{ language: "id", text: "garis edar" }] },
      { id: "p1-h1", explanation: "A path." },
      { id: "p2-h1", explanation: "A path." },
    ],
    videos: [
      { file: "a.mp4", captions: { file: "a.vtt", language: "en" } },
      { file: "b.mp4", says_nothing: true },
    ],
  } satisfies Question;
  const draft = draftOf(stored(question), "", EMPTY);
  if (draft === undefined) {
    throw new Error("the question is not written here");
  }
  expect(questionOf(draft)).toEqual(question);
  const shorter = questionOf({
    ...draft,
    text: "<p>Text</p>",
    explanation: "",
  });
  expect(shorter?.help?.map(({ id }) => id)).toEqual(["p1-h1", "p2-h1"]);
  expect(shorter).not.toHaveProperty("videos");
  expect(questionOf({ ...draft, text: "<p>Text</p>" })?.videos).toEqual([
    { file: "b.mp4", says_nothing: true },
  ]);
  const lacking = faultsOf({ ...draft, aids: { help: {}, videos: [] } });
  expect(lacking.map(({ kind, at, part }) => [kind, at, part])).toEqual([
    ["captions", "question-video-0", undefined],
    ["help", "question-help-h1-explanation", undefined],
    ["help", "question-part-p1-help-p1-h1-explanation", 1],
    ["help", "question-part-p2-help-p2-h1-explanation", 2],
  ]);
});

test("help says which of its texts lacks what a picture shows, and that a video has no sign language yet", () => {
  const picture = '<img src="a.png"/>';
  const help = {
    h1: {
      explanation: picture,
      translations: [
        { language: "id", text: picture },
        { language: "ja", text: "" },
      ],
      signed: { file: "s.mp4", language: "" },
    },
  };
  const draft = {
    kind: "essay",
    text: '<p><span data-catalog-idref="h1">orbit</span></p>',
  } as const;
  expect(lacks({ ...draft, aids: { help, videos: [] } })).toEqual([
    ["description", "question-help-h1-explanation"],
    ["description", "question-help-h1-id"],
    ["signs", "question-help-h1-signed"],
  ]);
  const { signed } = help.h1;
  const whole = {
    explanation: "",
    translations: [
      { language: "id", text: "garis edar" },
      { language: "ja", text: "" },
    ],
    signed: { ...signed, language: "inl" },
  };
  expect(
    questionOf({
      ...EMPTY,
      ...draft,
      aids: { help: { h1: whole }, videos: [] },
    })?.help,
  ).toEqual([
    {
      id: "h1",
      translations: [{ language: "id", text: "garis edar" }],
      signed: { file: "s.mp4", language: "inl" },
    },
  ]);
});

/** `texts` as lines, each called by a letter. */
function lines(...texts: readonly string[]) {
  return texts.map((text, index) => ({
    id: String.fromCharCode(65 + index),
    text,
  }));
}

/** How often a place is drawn, enough to tell chance from a rule. */
const MANY = 900;

/** Expects `draw` to give each of `count` places about equally often. */
function expectEven(count: number, draw: () => number): void {
  const often = new Map<number, number>();
  for (let drawn = 0; drawn < MANY; drawn += 1) {
    const place = draw();
    often.set(place, (often.get(place) ?? 0) + 1);
  }
  const share = MANY / count;
  // Chance strays further than five standard deviations once in a million.
  const stray = 5 * Math.sqrt(share * (1 - 1 / count));
  for (let place = 0; place < count; place += 1) {
    expect(Math.abs((often.get(place) ?? 0) - share)).toBeLessThan(stray);
  }
}

/** The question that `draft` states, which is whole. */
function statedBy(draft: Partial<Draft>): Question {
  const question = questionOf({ ...EMPTY, text: "<p>Text</p>", ...draft });
  if (question === undefined) {
    throw new Error("the question is not whole");
  }
  return question;
}

test("a wrong answer costs something where one is chosen or typed, and nothing where each option has its points", () => {
  const costing = { wrongCosts: "0,5" };
  const chosen = { options: lines("Venus", "Mars"), rights: ["B"], right: "B" };
  for (const [draft, costs] of [
    [{ kind: "one_answer", ...chosen }, 0.5],
    [{ kind: "typed", accepted: ["2"] }, 0.5],
    [{ kind: "several_answers", ...chosen }, undefined],
    [{ kind: "essay" }, undefined],
  ] as const) {
    const stated = statedBy({ ...draft, ...costing });
    expect(
      "wrong_costs" in stated ? stated.wrong_costs : undefined,
      draft.kind,
    ).toBe(costs);
    // Of another kind it is not shown, and keeps nothing from being saved.
    expect(
      lacks({ text: "<p>Text</p>", ...draft, wrongCosts: "x" }),
      draft.kind,
    ).toEqual(
      costs === undefined ? [] : [["wrongCosts", "question-wrongCosts"]],
    );
  }
});

/** platform/staff-interface/questions#Listening ticked by mistake */
test("what a sound that tests listening says, and the captions of a video in which nothing is said, are neither asked about nor stated", () => {
  const tested = { file: "a.mp3", tests_listening: true };
  const silent = { file: "a.mp4", says_nothing: true };
  const captions = { file: "a.vtt", language: "en" };
  const { sounds, videos } = statedBy({
    kind: "essay",
    text: '<p>Listen.</p><audio src="a.mp3"></audio><video src="a.mp4"></video>',
    sounds: [{ ...tested, transcript: '<p>Mars<img src="a.png"/></p>' }],
    aids: { help: {}, videos: [{ ...silent, captions }] },
  });
  expect(sounds).toEqual([tested]);
  expect(videos).toEqual([silent]);
});

const ONE_GAP = '<p>It is <span id="g1"/>.</p>';

/** The gap of `gaps`, which are filled from lists, as it is stated. */
function listOf(gaps: Draft["gaps"]) {
  const question = statedBy({ kind: "gaps", text: ONE_GAP, gaps });
  const [list] =
    question.kind === "gaps" && question.filled === "from_list"
      ? question.gaps
      : [];
  if (list === undefined) {
    throw new Error("the gap has no list");
  }
  return list;
}

/** platform/staff-interface/questions#Right choice of many gaps */
test.for([2, 3, 4])(
  "the right choice of a gap stands at each of its %i places about equally often",
  (count) => {
    expectEven(count, () => {
      let gaps = withGapFor(EMPTY.gaps, "g1", "right");
      if (count > 3) {
        gaps = withGap(gaps, "g1", withChoice(gapOf(gaps, "g1"), []));
      }
      const choices = gapOf(gaps, "g1").choices.map((choice, index) =>
        index > 0 && index < count
          ? { ...choice, text: `wrong ${String(index)}` }
          : choice,
      );
      const list = listOf(withGap(gaps, "g1", { choices }));
      expect(list.choices).toHaveLength(count);
      return list.choices.findIndex(({ id }) => id === list.right);
    });
  },
);

test("the match of an entry, and the word of a gap, stand at each place about equally often", () => {
  expectEven(3, () => {
    const { pairs } = emptyDraft("en", ["True", "False"]);
    const question = statedBy({
      kind: "pairs",
      pairs: {
        ...pairs,
        entries: pairs.entries.map((entry) => ({ ...entry, text: entry.id })),
        matches: pairs.matches.map((match) => ({ ...match, text: match.id })),
      },
    });
    return question.kind === "statements"
      ? question.columns.findIndex(
          ({ id }) => id === question.statements[0]?.right[0],
        )
      : NaN;
  });
  expectEven(2, () => {
    const gaps = withGapFor(withGapFor(EMPTY.gaps, "g1", "one"), "g2", "two");
    const question = statedBy({
      kind: "gaps",
      text: GAPPED,
      gaps: { ...gaps, filled: "from_bank" },
    });
    return question.kind === "gaps" && question.filled === "from_bank"
      ? question.bank.findIndex(({ text }) => text === "one")
      : NaN;
  });
});

/** platform/staff-interface/questions#Names of the choices of many gaps */
test("the name of the right choice of a gap, of a match, and of the word made one first comes at each place about equally often", () => {
  const placeOf = (name: string | undefined, names: readonly string[]) =>
    names.toSorted().indexOf(name ?? "");
  expectEven(3, () => {
    const { right, choices } = gapOf(
      withGapFor(EMPTY.gaps, "g1", "right"),
      "g1",
    );
    return placeOf(
      right,
      choices.map(({ id }) => id),
    );
  });
  expectEven(4, () => {
    const { entries, matches } = withPair(
      withPair({ entries: [], matches: [], shown: [] }),
    );
    return placeOf(
      matches[0]?.id,
      [...entries, ...matches].map(({ id }) => id),
    );
  });
  expectEven(2, () => {
    const { words } = withGapFor(
      withGapFor(EMPTY.gaps, "g1", "one"),
      "g2",
      "two",
    ).bank;
    return placeOf(
      words[0]?.id,
      words.map(({ id }) => id),
    );
  });
});

/** platform/staff-interface/questions#Word right in two gaps */
test("a word right in two gaps may be used no more often than the others, but where they were stated apart", () => {
  const usesOf = (words: readonly (number | undefined)[]) => {
    const question = statedBy({
      kind: "gaps",
      text: GAPPED,
      gaps: {
        ...EMPTY.gaps,
        filled: "from_bank",
        asked: {
          g1: { ...gapOf(EMPTY.gaps, "g1"), word: "w0" },
          g2: { ...gapOf(EMPTY.gaps, "g2"), word: "w0" },
        },
        bank: {
          words: words.map((takes, index) => ({
            id: `w${String(index)}`,
            text: String(index),
            takes,
          })),
          shown: words.map((_, index) => `w${String(index)}`),
        },
      },
    });
    return question.kind === "gaps" && question.filled === "from_bank"
      ? question.bank.map(({ uses }) => uses)
      : [];
  };
  expect(usesOf([1, 1, 1])).toEqual([2, 2, 2]);
  expect(usesOf([2, 2, 2])).toEqual([2, 2, 2]);
  expect(usesOf([1, 3, 1])).toEqual([2, 3, 1]);
  expect(usesOf([undefined, undefined])).toEqual([undefined, undefined]);
});

/** platform/staff-interface/questions#Right place drawn first */
test("the places of a picture are stated row by row from its top, in whatever order they were drawn", () => {
  const at = (left: number, top: number) =>
    ({ shape: "rectangle", left, top, width: 30, height: 20 }) as const;
  const placesOf = (kind: "places" | "labels") => {
    // The last of the lower row first, and the upper row drawn aslant.
    const places = [at(150, 70), at(20, 68), at(150, 8), at(20, 12)].map(
      (shape, index) => ({
        id: `p${String(index)}`,
        name: `Town ${String(index)}`,
        shape,
        word: "w1",
      }),
    );
    const question = statedBy({
      kind,
      picture: {
        ...EMPTY.picture,
        ...PICTURE,
        isMeasured: true,
        places,
        rights: ["p0"],
        bank: {
          words: ["w1", "w2"].map((id) => ({ id, text: id })),
          shown: ["w1", "w2"],
        },
      },
    });
    return question.kind === "places" || question.kind === "labels"
      ? question.places.map(({ id }) => id)
      : [];
  };
  expect(placesOf("places")).toEqual(["p3", "p2", "p1", "p0"]);
  expect(placesOf("labels")).toEqual(["p3", "p2", "p1", "p0"]);
});

/** platform/staff-interface/questions#Saved list of a gap */
test("the list of a saved gap keeps its order as something else of the question changes", () => {
  const list = {
    id: "g1",
    choices: [
      { id: "X", text: "were" },
      { id: "A", text: "are" },
      { id: "M", text: "is" },
    ],
    right: "M",
  };
  const saved = draftOf(
    stored({
      ...COMMON,
      kind: "gaps",
      text: ONE_GAP,
      filled: "from_list",
      gaps: [list],
    }),
    "",
    EMPTY,
  );
  if (saved === undefined) {
    throw new Error("the question is not written here");
  }
  const { choices } = gapOf(saved.gaps, "g1");
  const [first = { id: "", text: "" }, ...others] = choices;
  const gaps = withGapFor(
    withGap(saved.gaps, "g1", {
      choices: [{ ...first, text: "was" }, ...others],
      right: "A",
    }),
    "g2",
    "two",
  );
  const question = questionOf({
    ...saved,
    text: GAPPED,
    explanation: "<p>One planet.</p>",
    gaps: withGap(gaps, "g2", {
      choices: gapOf(gaps, "g2").choices.map((choice) => ({
        ...choice,
        text: choice.id,
      })),
    }),
  });
  expect(question).toMatchObject({
    gaps: [
      {
        choices: [{ id: "X", text: "was" }, { id: "A" }, { id: "M" }],
        right: "A",
      },
      { id: "g2" },
    ],
  });
});

test("a match or a choice that is added leaves the others in the order they had", () => {
  const { pairs } = EMPTY;
  const before = pairs.shown.toReversed();
  const { shown } = withMatch(withPair({ ...pairs, shown: before }));
  expect(shown).toHaveLength(before.length + 2);
  expect(shown.filter((id) => before.includes(id))).toEqual(before);
  const gap = { ...gapOf(EMPTY.gaps, "g1"), shown: ["C", "A", "B"] };
  const more = withChoice(gap, []).shown ?? [];
  expect(more).toHaveLength(4);
  expect(more.filter((id) => gap.shown.includes(id))).toEqual(gap.shown);
});

test("one text beside two entries is one match, taken as often as it stands there, and so is every other", () => {
  const matches = lines("Red rock", "Gas", " Red  rock ").map((match) => ({
    ...match,
    takes: 1,
  }));
  const pairs = {
    entries: [
      { id: "S1", text: "Mars", rights: ["A"] },
      { id: "S2", text: "Saturn", rights: ["B"] },
      { id: "S3", text: "Venus", rights: ["C"] },
    ],
    matches,
    shown: ["C", "B", "A"],
  };
  expect(
    questionOf({ ...EMPTY, text: "<p>Text</p>", kind: "pairs", pairs }),
  ).toMatchObject({
    as_pairs: true,
    columns: [
      { id: "B", text: "Gas", takes: 2 },
      { id: "A", text: "Red rock", takes: 2 },
    ],
    statements: [
      { id: "S1", right: ["A"] },
      { id: "S2", right: ["B"] },
      { id: "S3", right: ["A"] },
    ],
  });
});

test("a pair half written says which half is missing, and one not begun is left out", () => {
  const { pairs } = EMPTY;
  const [first, second] = pairs.entries;
  const [one, two] = pairs.matches;
  if (!first || !second || !one || !two) {
    throw new Error("a new question starts with pairs");
  }
  expect(lacks({ kind: "pairs" })).toEqual([
    ["pairs", `question-entry-${first.id}`],
  ]);
  expect(
    lacks({
      kind: "pairs",
      pairs: {
        ...pairs,
        entries: [{ ...first, text: "Mars" }, second],
        matches: [one, { ...two, text: "Rings" }],
      },
    }),
  ).toEqual([
    ["match", `question-match-${one.id}`],
    ["entry", `question-entry-${second.id}`],
  ]);
});

/** Pairs of `rights`, one entry for each, among three matches. */
function pairsOf(...rights: readonly (readonly string[])[]): Draft["pairs"] {
  const matches = lines("Rings", "Rust", "Ice");
  return {
    entries: rights.map((each, index) => ({
      id: `E${String(index)}`,
      text: `Planet ${String(index)}`,
      rights: each,
    })),
    matches,
    shown: matches.map(({ id }) => id),
  };
}

test("an entry with two matches of which one is empty is matched with the other", () => {
  const halves = pairsOf(["A", "B"], ["C"]);
  const pairs = {
    ...halves,
    matches: halves.matches.map((match) =>
      match.id === "A" ? { ...match, text: "" } : match,
    ),
  };
  expect(lacks({ kind: "pairs", pairs })).toEqual([]);
  const [first, ...others] = pairs.entries;
  const entries = [...(first ? [{ ...first, text: "" }] : []), ...others];
  expect(lacks({ kind: "pairs", pairs: { ...pairs, entries } })).toEqual([
    ["entry", "question-entry-E0"],
  ]);
});

test("a match goes with the only entry it belongs to, and one of no entry goes by itself", () => {
  const pairs = pairsOf(["A"], ["B"]);
  const left = ({ matches }: Draft["pairs"]) => matches.map(({ id }) => id);
  expect(left(withEntries(pairs, pairs.entries.slice(1)))).toEqual(["B", "C"]);
  expect(left(withoutMatch(pairs, "C"))).toEqual(["A", "B"]);
  const [entry] = withoutMatch(pairsOf(["A", "B"]), "B").entries;
  expect(entry?.rights).toEqual(["A"]);
  const [first, second] = withMatch(pairs, [], pairs.entries[1]).entries;
  expect(first?.rights).toEqual(["A"]);
  expect(second?.rights).toHaveLength(2);
});

/** platform/staff-interface/questions#Match of one pair of two that share it */
test("a match typed for one pair stays as it was for another that has it, under the name that answers give it", () => {
  const shared = pairsOf(["A"], ["B"], ["A"]);
  const [first, , third] = shared.entries;
  const matchesOf = (pairs: Draft["pairs"]) => {
    const { columns, statements } = questionOf({
      ...EMPTY,
      text: "<p>Text</p>",
      kind: "pairs",
      pairs,
    }) as WholeOf<"statements">;
    return statements.map(({ right }) =>
      columns.filter(({ id }) => right.includes(id)),
    );
  };

  const typed = withMatchText(shared, "A", "Moons", [], third);
  const [ofFirst, ofSecond, ofThird] = matchesOf(typed);
  expect(ofFirst).toEqual([
    expect.objectContaining({ id: "A", text: "Rings" }),
  ]);
  expect(ofSecond).toEqual([
    expect.objectContaining({ id: "B", text: "Rust" }),
  ]);
  expect(ofThird).toEqual([expect.objectContaining({ text: "Moons" })]);
  expect(typed.shown).toHaveLength(4);

  // Typed for the first, the others keep the name; typed back, all have it.
  const own = withMatchText(shared, "A", "Ring", [], first);
  const [id = ""] = own.entries[0]?.rights ?? [];
  expect(matchesOf(own)[2]).toEqual([
    expect.objectContaining({ id: "A", text: "Rings" }),
  ]);
  const back = withMatchText(own, id, "Rings", [], own.entries[0]);
  expect(matchesOf(back)).toEqual(matchesOf(shared));
});

test("pairs are an entry or more and two matches, and an entry takes one match unless one has several", () => {
  const asked = (pairs: Draft["pairs"], greatest = "") =>
    lacks({ kind: "pairs", pairs, choose: { ...EMPTY.choose, greatest } });
  const one = pairsOf(["A"]);
  expect(asked(one)).toEqual([]);
  expect(asked({ ...one, matches: one.matches.slice(0, 1) })).toEqual([
    ["pairs", "question-entry-E0"],
  ]);
  // One match beside two entries is one still, though nothing is empty.
  const shared = pairsOf(["A"], ["A"]);
  expect(asked({ ...shared, matches: one.matches.slice(0, 1) })).toEqual([
    ["pairs", "question-entry-E1"],
  ]);
  expect(asked(pairsOf(["A"], ["B"]), "2")).toEqual([]);
  expect(asked(pairsOf(["A"], ["B"]), "3")).toEqual([
    ["choose", "question-choose"],
  ]);
  expect(asked(pairsOf(["A", "B"], ["B"]), "6")).toEqual([]);
});

test("the numbers to choose allow the right answer, and are no more than there are", () => {
  const options = lines("Venus", "Mars", "Earth");
  const asked = {
    kind: "several_answers",
    options,
    rights: ["A", "B"],
  } as const;
  for (const [least, greatest, isRight] of [
    ["", "", true],
    ["2", "2", true],
    ["", "3", true],
    ["3", "", false],
    ["", "1", false],
    ["", "4", false],
    ["two", "", false],
  ] as const) {
    expect(
      lacks({ ...asked, choose: { least, greatest, text: "" } }),
      `${least} to ${greatest}`,
    ).toEqual(isRight ? [] : [["choose", "question-choose"]]);
  }
});

test("candidates choose no more than are right where a wrong one costs nothing, however many that becomes", () => {
  const draft: Draft = {
    ...EMPTY,
    kind: "several_answers",
    text: "<p>Text</p>",
    options: lines("Venus", "Mars", "Earth", "Io"),
    rights: ["A", "B"],
    choose: { least: "", greatest: "4", text: "" },
    pointsFor: "each_right",
  };
  expect(questionOf(draft)).toMatchObject({
    points_for: "each_right",
    choose: { greatest: 2 },
  });
  const more = { ...draft, rights: ["A", "B", "C"] };
  expect(faultsOf(more)).toEqual([]);
  expect(questionOf(more)).toMatchObject({ choose: { greatest: 3 } });
  expect(questionOf({ ...more, pointsFor: "each" })).toMatchObject({
    points_for: "each",
    choose: { greatest: 4 },
  });
  // No wrong answer of another kind takes anything away.
  const judged = {
    ...more,
    kind: "statements",
    statements: [{ id: "S1", text: "Red", right: "A" }],
    choose: EMPTY.choose,
  } as const;
  expect(questionOf(judged)).toHaveProperty("points_for", "each");
});

/** `text` of the kind `kind`, and what is asked beside it. */
const asks = (
  kind: Draft["kind"],
  text: string,
  more: Partial<Draft> = {},
) => ({
  ...EMPTY,
  kind,
  text,
  ...more,
});

test("a word made a gap is right in it whatever way it is filled, and stands once in the bank", () => {
  const gaps = withGapFor(withGapFor(EMPTY.gaps, "g1", "Mars"), "g2", "Mars");
  for (const filled of ["from_list", "from_bank", "typed"] as const) {
    expect(rightOf({ ...gaps, filled }, "g2")).toBe("Mars");
  }
  const { words } = gaps.bank;
  expect(words.map(({ text }) => text)).toEqual(["Mars"]);
  const id = words[0]?.id;
  const bank = {
    words: [...words, { id: "Z", text: "Venus" }],
    shown: ["Z", ...gaps.bank.shown],
  };
  expect(
    questionOf(
      asks("gaps", GAPPED, { gaps: { ...gaps, bank, filled: "from_bank" } }),
    ),
  ).toMatchObject({
    bank: [
      { id: "Z", text: "Venus" },
      { id, text: "Mars", uses: 2 },
    ],
    gaps: [
      { id: "g1", right: id },
      { id: "g2", right: id },
    ],
    points_for: "each",
  });
  const { bank: spaced } = withGapFor(gaps, "g2", "\u00a0Mars");
  expect(spaced.words).toHaveLength(1);
});

test.for([
  ["gaps with lists", ["Mars", "Earth"]],
  ["gaps with a bank", ["Mars", "Venus"]],
] as const)(
  "what is right in stored gaps is right in them once they are typed: %s",
  ([name, rights]) => {
    const typed = { ...changeOf(name).gaps, filled: "typed" } as const;
    expect(["g1", "g2"].map((id) => rightOf(typed, id))).toEqual(rights);
  },
);

/** platform/questions#Option replaced */
test("a change knows the names of the words that the stored text marks", () => {
  expect(changeOf("marked words").spent).toEqual(
    expect.arrayContaining(["w1", "w2"]),
  );
});

test("gaps and marked words say what they lack, and where", () => {
  for (const filled of ["from_list", "from_bank", "typed"] as const) {
    expect(lacks({ kind: "gaps", gaps: { ...EMPTY.gaps, filled } })).toEqual([
      ["gaps", "question-text"],
    ]);
  }
  expect(lacks({ kind: "words" })).toEqual([["marks", "question-text"]]);
  expect(lacks({ kind: "words", text: MARKED })).toEqual([
    ["rightWords", "question-marked"],
  ]);
  const gaps = withGapFor(EMPTY.gaps, "g1", "Mars");
  const gapped = { kind: "gaps", text: GAPPED, gaps } as const;
  expect(lacks(gapped)).toEqual([
    [
      "choices",
      `question-gap-g1-choice-${gaps.asked["g1"]?.choices[1]?.id ?? ""}`,
    ],
    ["choice", "question-gap-g2-choices"],
  ]);
  expect(lacks({ ...gapped, gaps: { ...gaps, filled: "from_bank" } })).toEqual([
    ["bank", "question-bank"],
    ["word", "question-gap-g2-word"],
  ]);
  expect(lacks({ ...gapped, gaps: { ...gaps, filled: "typed" } })).toEqual([
    ["accepted", "question-gap-g2-accepted-0"],
  ]);
});

test("a line that reads the same as one before it is a fault in each list, and a word of a bank a fault of its own", () => {
  const same = [
    { id: "X", text: "caf\u00e9  noir" },
    { id: "Y", text: '<span xml:lang="fr">caf\u00e9 noir</span>' },
    { id: "Z", text: " cafe\u0301 noir" },
  ];
  const gap = {
    ...gapOf(EMPTY.gaps, "g1"),
    choices: same,
    right: "X",
    word: "X",
  };
  const gaps = { ...EMPTY.gaps, asked: { g1: gap, g2: gap } };
  const entries = same.map((line) => ({ ...line, rights: ["A"] }));
  const statements = same.map((line) => ({ ...line, right: "A" }));
  const bank = { words: same, shown: ["X", "Y", "Z"] };
  const gapped = { kind: "gaps", text: GAPPED } as const;
  expect([
    lacks({ kind: "one_answer", options: same, right: "X" }),
    lacks({
      kind: "statements",
      columns: same,
      statements: [{ id: "S", text: "Red", right: "X" }],
    }),
    lacks({ kind: "statements", statements }),
    lacks({
      kind: "pairs",
      pairs: { entries, matches: lines("Drink", "Food"), shown: [] },
    }),
    lacks({ ...gapped, gaps: { ...gaps, filled: "from_list" } }),
    lacks({ ...gapped, gaps: { ...gaps, filled: "from_bank", bank } }),
  ]).toEqual([
    [["twin", "question-option-Z"]],
    [["twin", "question-column-Z"]],
    [["twin", "question-statement-Z"]],
    [["twin", "question-entry-Z"]],
    [
      ["twin", "question-gap-g1-choice-Z"],
      ["twin", "question-gap-g2-choice-Z"],
    ],
    [["twinWord", "question-word-Z"]],
  ]);
});

/** platform/staff-interface/questions#Letters left out of a word */
test("a gap with dashes has one for each character of its first answer, as a reader tells them apart, and at most 20", () => {
  const gapsOf = (word: string) => ({
    ...withGapFor(EMPTY.gaps, "g1", word),
    filled: "typed" as const,
    hasDashes: true,
  });
  const text = '<p>The pla<span id="g1"/> is red.</p>';
  const sent = (word: string) =>
    questionOf(asks("gaps", text, { gaps: gapsOf(word) }));
  expect(sent(" net ")).toMatchObject({
    dashes: true,
    gaps: [{ id: "g1", accepted: ["net"], width: 3 }],
  });
  // They are off until an author asks for them.
  const plain = { ...gapsOf("net"), hasDashes: EMPTY.gaps.hasDashes };
  expect(questionOf(asks("gaps", text, { gaps: plain }))).not.toHaveProperty(
    "dashes",
  );
  expect(sent("sea-l evel's")).toMatchObject({ gaps: [{ width: 12 }] });
  // An accent written as a character of its own.
  expect(sent("ne\u0301e")).toMatchObject({ gaps: [{ width: 3 }] });
  // A first answer left empty is left out.
  const gaps = withGap(gapsOf("net"), "g1", { accepted: ["", "nets"] });
  expect(questionOf(asks("gaps", text, { gaps }))).toMatchObject({
    gaps: [{ accepted: ["nets"], width: 4 }],
  });
  const lacksOf = (word: string) =>
    lacks({ kind: "gaps", text, gaps: gapsOf(word) });
  expect(lacksOf("a".repeat(20))).toEqual([]);
  expect(lacksOf("a".repeat(21))).toEqual([
    ["dashes", "question-gap-g1-accepted-0"],
  ]);
  expect(lacksOf("")).toEqual([["accepted", "question-gap-g1-accepted-0"]]);
});

/** platform/staff-interface/accessibility#Right number with its thousands parted */
test("a right number is saved by its value with its thousands parted", () => {
  const accepted = ["1.384,5", "2,384.5", "3 384,5", "-1.234.567,89"];
  expect(
    questionOf(asks("typed", "<p>How far?</p>", { accepted })),
  ).toMatchObject({ accepted: ["1384.5", "2384.5", "3384.5", "-1234567.89"] });
  expect(
    lacks({ kind: "typed", accepted: ["1.384.5", "1,38.5", "1.384,5,0"] }),
  ).toEqual(
    [0, 1, 2].map((index) => ["number", `question-accepted-${String(index)}`]),
  );
});

/** platform/staff-interface/questions#Number of many digits */
test("a right number is saved with every digit but zeros that say nothing", () => {
  const written = {
    "\u22123,14159265358979323846": "-3.14159265358979323846",
    "602214076000000": "602214076000000",
    "0,0000001": "0.0000001",
    "007.50": "7.5",
    "-0,0": "0",
  };
  const accepted = Object.keys(written);
  expect(
    questionOf(asks("typed", "<p>How far?</p>", { accepted })),
  ).toMatchObject({ accepted: Object.values(written) });
  const long = `0.${"1".repeat(28)}`;
  expect(lacks({ kind: "typed", accepted: [long] })).toEqual([]);
  expect(
    lacks({ kind: "typed", accepted: ["6e23", "1.", `${long}1`] }),
  ).toEqual(
    [0, 1, 2].map((index) => ["number", `question-accepted-${String(index)}`]),
  );
});

/** platform/staff-interface/questions#Whole number of 16 digits */
test("a whole number of more than 15 digits is to be accepted as a text", () => {
  const most = "1".repeat(15);
  expect(
    lacks({ kind: "typed", accepted: [most, `-${most}`, `00${most},0`] }),
  ).toEqual([]);
  expect(
    lacks({ kind: "typed", accepted: [`${most}1`, "1".repeat(31)] }),
  ).toEqual(
    [0, 1].map((index) => ["digits", `question-accepted-${String(index)}`]),
  );
  expect(
    lacks({ kind: "typed", answer: "text", accepted: [`${most}1`] }),
  ).toEqual([]);
});

/** platform/staff-interface/questions#Right answer with an apostrophe */
test("right answers that differ in an apostrophe alone are shown as one", () => {
  const accepted = ["Al-Qur\u2019an", "Mushaf", "Al-Qur'an"];
  const typed = { ...COMMON, kind: "typed", answer: "text", accepted } as const;
  const text = '<p>It is <span id="g1"/>.</p>';
  const gaps = {
    ...COMMON,
    text,
    kind: "gaps",
    filled: "typed",
    gaps: [{ id: "g1", answer: "text", accepted }],
  } as const;
  const shown = accepted.slice(0, 2);
  expect(draftOf(stored(typed), "", EMPTY)?.accepted).toEqual(shown);
  const draft = draftOf(stored(gaps), "", EMPTY);
  expect(draft?.gaps.asked).toMatchObject({ g1: { accepted: shown } });
});

/** platform/staff-interface/questions#Right answers with two dashes */
test("texts that differ in the form of a dash or of an apostrophe alone are saved as one", () => {
  const saved = (accepted: readonly string[]) =>
    questionOf(asks("typed", "<p>When?</p>", { answer: "text", accepted }));
  for (const [first = "", ...others] of [
    ["1945\u20131949", "1945\u20141949", "1945-1949", "1945\u22121949"],
    ["Jum'at", "Jum\u2019at", "Jum\u02bcat", "JUM\uff07AT"],
    ["Al-Qur\u2019an", "al\u2011qur'an", "Al-Qur\u02bban"],
  ]) {
    expect(saved([first, ...others])).toMatchObject({ accepted: [first] });
  }
  const apart = ["anak-anak", "anak - anak"];
  expect(saved(apart)).toMatchObject({ accepted: apart });
});

/** platform/staff-interface/questions#Right answer written twice */
test("right answers that count as one are saved as one", () => {
  const saved = (answer: "number" | "text", accepted: readonly string[]) =>
    questionOf(asks("typed", "<p>How far?</p>", { answer, accepted }));
  expect(saved("number", ["2.5", "2,50", "3"])).toMatchObject({
    accepted: ["2.5", "3"],
  });
  expect(saved("text", ["Mars", " mars ", "Venus"])).toMatchObject({
    accepted: ["Mars", "Venus"],
  });
});

/** platform/staff-interface/questions#Right answer in two spellings */
test("texts that are scored alike are saved as one, and those that are not stay", () => {
  const texts = ["Straße", "STRASSE", "Hu\u1ebf", "HUE\u0302\u0301", "Hue"];
  // Turkish parts the two letters, whose capitals Unicode has as one.
  const turkish = ["\u0131s\u0131", "isi"];
  expect(
    questionOf(
      asks("typed", "<p>Which?</p>", {
        answer: "text",
        accepted: [...texts, ...turkish],
      }),
    ),
  ).toMatchObject({ accepted: ["Straße", "Hu\u1ebf", "Hue", ...turkish] });
});

/** platform/staff-interface/questions#Number with dashes */
test("a number with dashes has one for each character of it as it is saved", () => {
  const gaps = withGap(
    { ...EMPTY.gaps, filled: "typed", hasDashes: true },
    "g1",
    { answer: "number", accepted: ["2.50"] },
  );
  expect(
    questionOf(asks("gaps", '<p>It is <span id="g1"/> m.</p>', { gaps })),
  ).toMatchObject({ gaps: [{ accepted: ["2.5"], width: 3 }] });
});

/** platform/staff-interface/questions#Dashes that a client counted */
test("the dashes of a saved gap stay until its first answer changes", () => {
  const long = "a".repeat(25);
  const question: Question = {
    ...COMMON,
    kind: "gaps",
    text: GAPPED,
    filled: "typed",
    gaps: [
      { id: "g1", answer: "text", accepted: ["net", "nets"], width: 4 },
      { id: "g2", answer: "text", accepted: [long], width: 12 },
    ],
    dashes: true,
  };
  const saved = draftOf(stored(question), "", EMPTY);
  if (saved === undefined) {
    throw new Error("the question is not written here");
  }
  expect(faultsOf(saved)).toEqual([]);
  const widthsWith = (accepted: readonly string[]) =>
    questionOf({
      ...saved,
      gaps: withGap(saved.gaps, "g1", { accepted }),
    });
  expect(widthsWith(["net", "netting"])).toMatchObject({
    gaps: [{ width: 4 }, { width: 12 }],
  });
  expect(widthsWith(["ne"])).toMatchObject({
    gaps: [{ width: 2 }, { width: 12 }],
  });
});

test("a kind that marks no places has the words of the gaps, which are there again where the text is as it was", () => {
  const gaps = withGapFor(
    withGapFor(EMPTY.gaps, "g1", "<strong>planet</strong>"),
    "g2",
    "two",
  );
  const asked = asks("gaps", GAPPED, { gaps });
  const plain = "<p>The <strong>planet</strong> has two moons.</p>";
  const one = { ...asked, ...withKind(asked, "one_answer") };
  expect(one.text).toBe(plain);
  const marking = { ...one, ...withKind(one, "words") };
  expect(marking.text).toBe(plain);
  expect(withKind(marking, "gaps").text).toBe(GAPPED);
  expect(withKind({ ...one, text: "<p>Another</p>" }, "gaps").text).toBe(
    "<p>Another</p>",
  );
});

/** platform/staff-interface/questions#Second right option found */
test("the option marked right stays so as several may be, and the only one of several as one is", () => {
  const becomes = (kind: Asked["kind"], marked: Partial<Asked>) => ({
    ...marked,
    ...withKind({ ...EMPTY, ...marked }, kind),
  });
  const one = { right: "b", rights: [] };
  expect(becomes("several_answers", one).rights).toEqual(["b"]);
  expect(becomes("essay", one)).toMatchObject(one);
  const several = { right: "a", rights: ["b"] };
  expect(becomes("one_answer", several).right).toBe("b");
  expect(
    becomes("one_answer", { right: "a", rights: ["b", "c"] }).right,
  ).toBeUndefined();
  // What either kind had is there again where the other says nothing else.
  const both = { right: "b", rights: ["a", "b"] };
  expect(becomes("one_answer", both).right).toBe("b");
  expect(becomes("several_answers", both).rights).toEqual(["a", "b"]);
});

/** platform/questions#Option removed in one version, and another added in the next */
test("a part has the next number in a new question, and none that a version may have had in a saved one", () => {
  expect(freePart(["p1", "p3"], undefined)).toBe("p2");
  expect(freePart(["p1", "p2"], ["p1", "p2"])).not.toMatch(/^p\d{1,2}$/);
});

/** platform/questions#Option removed in one version, and another added in the next */
test("a part of a saved question knows the names that its versions had", () => {
  const saved = changeOf("parts with points of their own");
  const [part] = saved.parts ?? [];
  expect(saved.spent).toContain("a");
  expect(part && within(saved, part).spent).toEqual(saved.spent);
});

test("parts whose points are for all together state none of their own, and have them again once they give them", () => {
  const [one, two] = emptyParts(EMPTY);
  if (one === undefined || two === undefined) {
    throw new Error("a question has no parts");
  }
  const draft: Draft = {
    ...EMPTY,
    kind: "parts",
    parts: [
      {
        ...one,
        kind: "typed",
        text: "<p>How many?</p>",
        accepted: ["2"],
        points: "3",
        wrongCosts: "1",
      },
      {
        ...two,
        text: "<p>Which?</p>",
        options: OPTIONS.map((option) => ({ ...option, points: "0.5" })),
        right: "A",
        hasOptionPoints: true,
      },
    ],
  };
  const each = questionOf(draft);
  expect(each).not.toHaveProperty("points");
  expect(each).toHaveProperty("parts.0.points", 3);
  expect(each).toHaveProperty("parts.0.wrong_costs", 1);
  expect(each).toHaveProperty("parts.1.options.0.points", 0.5);
  const together = questionOf({ ...draft, pointsFor: "all" });
  expect(together).toHaveProperty("points", 1);
  for (const member of ["parts.0.points", "parts.0.wrong_costs"]) {
    expect(together).not.toHaveProperty(member);
  }
  expect(together).not.toHaveProperty("parts.1.options.0.points");
  // Nobody finds a question that has no title, and it has no text of its own.
  expect(each?.title).toBe("How many?");
});

/** platform/staff-interface/questions#Parts that are to give points of their own */
test("a part read back whose points are for all together has no points for each option", () => {
  const saved = changeOf("parts that are right together");
  expect(saved.pointsFor).toBe("all");
  const each: Draft = { ...saved, pointsFor: "each" };
  expect(faultsOf(each)).toEqual([]);
  expect(questionOf(each)).toMatchObject({
    parts: [{ points: 1 }, { points: 1 }],
  });
});

/** platform/questions#Right option that gives fewer points */
test("the option marked right is to give the most points, where each gives its own", () => {
  const marked = (right: string) =>
    faultsOf({
      ...EMPTY,
      text: "<p>A colleague is late. What do you do?</p>",
      options: OPTIONS.map((option, index) => ({
        ...option,
        points: String(index + 1),
      })),
      right,
      hasOptionPoints: true,
    }).map(({ kind, at }) => [kind, at]);
  expect(marked("A")).toEqual([["best", "question-option-A"]]);
  expect(marked(OPTIONS.at(-1)?.id ?? "")).toEqual([]);
});

test("a part says what it lacks, by its number and in its own fields", () => {
  const draft: Draft = { ...EMPTY, kind: "parts" };
  const faults = faultsOf(draft).filter(({ part }) => part === 2);
  expect(faults.map(({ kind, at }) => [kind, at])).toEqual([
    ["text", "question-part-p2-text"],
    ["right", "question-part-p2-options"],
    ["options", "question-part-p2-option-A"],
  ]);
});

/** platform/staff-interface/questions#Pattern of signs */
test("a question of signs alone is titled by them, where none of its parts says a word", () => {
  const titleOf = (text: string, others: readonly string[] = []) =>
    questionOf({
      ...EMPTY,
      kind: others.length === 0 ? "typed" : "parts",
      accepted: ["2"],
      text,
      parts: others.map((other, index) => ({
        ...EMPTY,
        id: `p${String(index)}`,
        kind: "typed",
        accepted: ["2"],
        text: other,
      })),
    })?.title;
  const signs = "\u25cb \u25b3 \u25a1 \u25cb \u25b3 \u2026";
  expect(titleOf(`<p>${signs}</p>`)).toBe(signs);
  expect(titleOf(`<p>${signs}</p>`, ["<p>+</p>", "<p>-</p>"])).toBe(signs);
  expect(titleOf(`<p>${signs}</p>`, ["<p>+</p>", "<p>Next?</p>"])).toBe(
    "Next?",
  );
  // A title ends with a word that ends at its hundredth character.
  const row = "\u25cb\u25cb\u25cb\u25cb ".repeat(21).trim();
  expect(titleOf(`<p>${row}</p>`)).toBe(row.slice(0, 99));
  const whole = `\u25a1${row.slice(0, 99)}`;
  expect(titleOf(`<p>\u25a1${row}</p>`)).toBe(whole);
  expect(titleOf(`<p>${whole}</p>`)).toBe(whole);
});

test("a question of a picture alone is titled by what it shows, which follows it", () => {
  const picture = (alt: string) => `<p><img src="a.png" alt="${alt}"/></p>`;
  const draft: Draft = {
    ...EMPTY,
    kind: "typed",
    accepted: ["2"],
    text: picture("Mars and its moons"),
  };
  const question = questionOf(draft);
  expect(question?.title).toBe("Mars and its moons");
  expect(faultsOf({ ...draft, text: picture("") })).toEqual([
    { kind: "text", at: "question-text" },
  ]);
  if (question === undefined) {
    throw new Error("the question is not whole");
  }
  const again = draftOf(stored(question), "", EMPTY);
  expect(again).not.toHaveProperty("title");
});

/** platform/questions#Setting without a member */
test("the side of a bank is kept with it, and left out once its gaps are typed in", () => {
  const question = {
    ...QUESTIONS["gaps with a bank"],
    look: { words_side: "left", kept: ["qti-x"] },
  } as Question;
  const draft = draftOf(stored(question), "", EMPTY);
  if (draft === undefined) {
    throw new Error("the question is not written here");
  }
  expect(questionOf({ ...draft, topic: "Planets" })?.look).toEqual({
    words_side: "left",
    kept: ["qti-x"],
  });
  const typed = questionOf({
    ...draft,
    gaps: { ...draft.gaps, filled: "typed" },
  });
  expect(typed).toMatchObject({ gaps: [{}, {}], filled: "typed" });
  expect(typed).not.toHaveProperty("look");
  // Only words that stand beside a text are asked where they stand.
  expect(lookSettings(draft)).toEqual(["words_side"]);
  expect(lookSettings(EMPTY)).toEqual(["labels", "columns"]);
  for (const filled of ["typed", "from_list"] as const) {
    const gaps = { ...draft.gaps, filled };
    expect(lookSettings({ ...draft, gaps })).toEqual([]);
  }
});

test("the look that was read stays with its kind, and a setting stated here takes the place of what it was", () => {
  const read = draftOf(
    stored({
      ...COMMON,
      kind: "one_answer",
      options: OPTIONS,
      right: "A",
      look: { columns: 2, kept: ["qti-input-control-hidden"] },
    }),
    "",
    EMPTY,
  );
  if (read === undefined) {
    throw new Error("the question is not written here");
  }
  const { look } = read;
  const lookOf = (change: Partial<Draft>) =>
    questionOf({ ...read, ...change })?.look;
  expect(lookOf({ look: { ...look, columns: 3, labels: "numbers" } })).toEqual({
    columns: 3,
    labels: "numbers",
    kept: ["qti-input-control-hidden"],
  });
  expect(
    lookOf({ kind: "typed", accepted: ["2"], look: { ...look, width: "12" } }),
  ).toEqual({ width: 12 });
  // No list and no field in a text takes a look.
  expect(
    lookOf({
      kind: "gaps",
      text: GAPPED,
      gaps: {
        filled: "typed",
        hasDashes: false,
        bank: { words: [], shown: [] },
        asked: Object.fromEntries(
          ["g1", "g2"].map((id) => [
            id,
            {
              choices: [],
              shown: [],
              answer: "text",
              accepted: ["planet"],
            } as const,
          ]),
        ),
      },
      look: { ...look, words_side: "left" },
    }),
  ).toBeUndefined();
});
