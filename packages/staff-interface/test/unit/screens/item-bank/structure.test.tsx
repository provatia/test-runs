import { expect, test } from "vitest";

import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { ContentScreen } from "../../../../src/screens/item-bank/content.tsx";
import type { TestStructure } from "../../../../src/screens/item-bank/sections.ts";
import { Structure } from "../../../../src/screens/item-bank/structure.tsx";
import { answerRequests, showScreen } from "../../../support.tsx";

type Part = TestStructure["parts"][number];
type Section = Part["sections"][number];

const { navigations, said } = ITEM_BANK.assembly;
const FREELY = navigations.nonlinear.label;
const IN_ORDER = navigations.linear.label;
const FREELY_ONWARD = `${FREELY}, ${said.closesBefore}`;

/** A section titled `title` of `questions` questions. */
function section(
  title: string,
  questions: number,
  of: Partial<Section> = {},
): Section {
  return {
    identifier: title,
    title,
    depth: 0,
    questions,
    questions_given: questions,
    time_limits: {},
    ...of,
  };
}

/** A test part of `sections`, titled by these unless `of` gives a title. */
function part(sections: readonly Section[], of: Partial<Part> = {}): Part {
  const outer = sections.filter(({ depth }) => depth === 0);
  const questions = outer.reduce((sum, each) => sum + each.questions, 0);
  return {
    identifier: "P",
    title: outer.map(({ title }) => title).join(", "),
    navigation_mode: "nonlinear",
    submission_mode: "individual",
    time_limits: {},
    questions,
    questions_given: questions,
    ...of,
    sections: [...sections],
  };
}

/** A time limit of `minutes`. */
function limit(minutes: number) {
  return { time_limits: { maximum_seconds: 60 * minutes } };
}

/** What the page says of a test of `parts`: its facts, and each row. */
function shown(
  parts: readonly Part[],
  time_limits: TestStructure["time_limits"] = {},
) {
  const { host } = showScreen(
    <Structure structure={{ time_limits, parts: [...parts] }} />,
  );
  const texts = (within: ParentNode, selector: string) =>
    Array.from(
      within.querySelectorAll(selector),
      ({ textContent }) => textContent,
    );
  const values = texts(host, "dd");
  return {
    facts: texts(host, "dt").map((name, index) => [name, values[index]]),
    rows: [...host.querySelectorAll("tr")].map((row) => texts(row, "th, td")),
  };
}

/** platform/staff-interface/tests#Test of one section */
test("a test of one section says its questions, its time, and how candidates move, and lists nothing", () => {
  const { facts, rows } = shown([part([section("Mathematics", 21)])], {
    maximum_seconds: 3600,
  });
  expect(facts).toEqual([
    ["Questions", "21"],
    ["Time limit of the test", "60 minutes"],
    ["How a candidate moves", FREELY],
  ]);
  expect(rows).toEqual([]);
});

test.for([
  ["no time limit", {}, {}, "None"],
  ["a time limit of its only part", limit(30), {}, "30 minutes"],
  ["one of its only section", {}, limit(20), "20 minutes"],
  ["the shortest of three", limit(30), limit(20), "20 minutes"],
  [
    "a least time",
    {},
    { time_limits: { minimum_seconds: 60 } },
    "at least 1 minute",
  ],
] as const)(
  "the page of a test with %s says so",
  ([, ofPart, ofSection, said]) => {
    const { facts } = shown(
      [part([section("Reading", 20, ofSection)], ofPart)],
      "time_limits" in ofPart && "time_limits" in ofSection
        ? { maximum_seconds: 3600 }
        : {},
    );
    expect(facts[1]).toEqual(["Time limit of the test", said]);
  },
);

/** platform/staff-interface/tests#Three sections of one test part */
test("the sections of the only test part are listed under its time limit, without another", () => {
  const { facts, rows } = shown([
    part([section("TWK", 30), section("TIU", 35), section("TKP", 45)], {
      title: "Seleksi Kompetensi Dasar",
      ...limit(100),
    }),
  ]);
  expect(facts).toEqual([
    ["Questions", "110"],
    ["Time limit of the test", "100 minutes"],
    ["How a candidate moves", FREELY],
  ]);
  expect(rows).toEqual([
    ["Section", "Questions"],
    ["TWK", "30"],
    ["TIU", "35"],
    ["TKP", "45"],
  ]);
});

/** platform/staff-interface/tests#Test part of three timed sections */
test("a test part of several sections stands above them, and one of a single section once", () => {
  const { facts, rows } = shown([
    part([section("Practice", 3)], limit(5)),
    part(
      [
        section("Inductive", 10, limit(10)),
        section("Deductive", 10, limit(10)),
        section("Quantitative", 10, limit(10)),
      ],
      { title: "General reasoning", ...limit(30) },
    ),
    part([section("Reading", 20)], limit(42.5)),
  ]);
  expect(facts).toEqual([["How a candidate moves", FREELY_ONWARD]]);
  expect(rows).toEqual([
    ["Section", "Questions", "Time limit"],
    ["Practice", "3", "5 minutes"],
    ["General reasoning", "30", "30 minutes"],
    ["General reasoning: Inductive", "10", "10 minutes"],
    ["General reasoning: Deductive", "10", "10 minutes"],
    ["General reasoning: Quantitative", "10", "10 minutes"],
    ["Reading", "20", "42 minutes 30 seconds"],
  ]);
});

/** platform/staff-interface/tests#Section that closes those before it */
test("where candidates move otherwise from one section to the next, each says how", () => {
  const { facts, rows } = shown([
    part([
      section("Choices", 20),
      section("Short answers", 10),
      section("Dates", 4, { depth: 1 }),
    ]),
    part([section("Essay", 2)]),
    part([section("Listening", 5)], { navigation_mode: "linear" }),
  ]);
  expect(facts).toEqual([["Time limit of the test", "None"]]);
  expect(rows).toEqual([
    ["Section", "Questions", "How a candidate moves"],
    ["Choices", "20", FREELY],
    ["Short answers", "10", FREELY],
    ["Short answers: Dates", "4", ""],
    ["Essay", "2", FREELY_ONWARD],
    ["Listening", "5", IN_ORDER],
  ]);
});

test("a section without a time limit says so where others have one, unless it stands under another", () => {
  const { facts, rows } = shown([
    part([section("Introduction", 1)], { navigation_mode: "linear" }),
    part([section("Read aloud", 6), section("Repeat a sentence", 10)], {
      title: "Speaking",
      ...limit(84),
    }),
  ]);
  expect(facts).toEqual([]);
  expect(rows.map((row) => row[2])).toEqual([
    "Time limit",
    "None",
    "84 minutes",
    "",
    "",
  ]);
});

/** platform/staff-interface/tests#Pairs of which one question is given */
test("sections that repeat the title of the one that holds them are not listed, and what is not given to everybody is told apart", () => {
  const pair = section("Numeracy", 2, { depth: 1, questions_given: 1 });
  const { rows } = shown([
    part([
      section("Numeracy", 60, { questions_given: 30 }),
      ...Array.from({ length: 30 }, () => pair),
      {
        identifier: "PASSAGES",
        title: "Passages",
        depth: 0,
        questions: 12,
        time_limits: {},
      },
      section("Mars", 5, { depth: 1 }),
      section("Venus", 7, { depth: 1 }),
      section("Survey", 5),
    ]),
  ]);
  expect(rows).toEqual([
    ["Section", "Questions"],
    ["Numeracy", "30 of 60, chosen at random"],
    ["Passages", "up to 12"],
    ["Passages: Mars", "5"],
    ["Passages: Venus", "7"],
    ["Survey", "5"],
  ]);
});

test("a test part with a time limit for several sections stands above them, whatever it is called", () => {
  const { rows } = shown([
    part([section("Reading", 20), section("Grammar", 10)], {
      title: "Reading",
      ...limit(40),
    }),
    part([section("Listening", 24), section("Speaking", 4)], limit(30)),
    part([section("Writing", 2)], limit(50)),
  ]);
  expect(rows.slice(1)).toEqual([
    ["Reading", "30", "40 minutes"],
    ["Reading: Reading", "20", ""],
    ["Reading: Grammar", "10", ""],
    ["Listening, Speaking", "28", "30 minutes"],
    ["Listening, Speaking: Listening", "24", ""],
    ["Listening, Speaking: Speaking", "4", ""],
    ["Writing", "2", "50 minutes"],
  ]);
});

test("a test part titled by the beginning of the many titles of its sections is not listed above them", () => {
  const reading = section(`Reading ${"long ".repeat(40)}`, 20);
  const grammar = section("Grammar", 10);
  const titled = (title: string) =>
    shown([part([reading, grammar], { title }), part([section("Essay", 2)])])
      .rows.length;
  expect(titled(`${reading.title.slice(0, 199)}\u2026`)).toBe(4);
  expect(titled("Reading\u2026 and more")).toBe(5);
  // One that ends so by itself, and only begins as they do, is its own.
  expect(titled("Reading")).toBe(5);
});

/** platform/staff-interface/tests#Test of one section */
test.for([
  [
    "one section of its own title",
    [[undefined, ["Planets"]]],
    ["h2 Questions"],
  ],
  ["one section of another title", [[undefined, ["Choices"]]], ["h2 Choices"]],
  [
    "sections nobody goes back from, and a test part of two",
    [
      [undefined, ["Choices", "Short answers"]],
      ["Essay", ["Essay"]],
      ["Reasoning", ["Inductive", "Deductive"]],
    ],
    [
      "h2 Choices",
      "h2 Short answers",
      "h2 Essay",
      "h2 Reasoning",
      "h3 Inductive",
      "h3 Deductive",
    ],
  ],
] as const)(
  "the questions of a test of %s stand under each title once",
  async ([, parts, headings]) => {
    answerRequests((path) =>
      path.endsWith("/assembly")
        ? {
            id: "tst_1",
            version: 1,
            qti_identifier: "planets",
            assembly: {
              title: "Planets",
              parts: parts.map(([title, sections]) => ({
                title,
                sections: sections.map((each) => ({
                  title: each,
                  items: [{ item: "itm_1" }],
                })),
              })),
            },
          }
        : path.endsWith("/description")
          ? {
              title: "Planets",
              question_kinds: [],
              outcomes: [],
              vendor_extensions: [],
            }
          : path.startsWith("/v1/content/")
            ? {
                id: "tst_1",
                kind: "test",
                title: "Planets",
                qti_identifier: "planets",
                version: 1,
                created_at: "2026-12-01T08:00:00Z",
              }
            : { data: [{ id: "itm_1", title: "Mars" }] },
    );
    const { host } = showScreen(
      <ContentScreen id="tst_1" scopes={["content:read"]} />,
    );
    await expect
      .poll(() =>
        [...host.querySelectorAll("section:has(ol) :is(h2, h3)")].map(
          ({ localName, textContent }) => `${localName} ${textContent}`,
        ),
      )
      .toEqual(headings);
  },
);
