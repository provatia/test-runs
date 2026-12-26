import type { DeclaredOutcome } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { namedOutcomes } from "../../../../src/screens/examinations/outcomes.ts";

const WORDS = ENGLISH.scores;

/** The score `identifier`, which candidates read by `label` where it has one. */
function score(identifier: string, label?: string): DeclaredOutcome {
  return {
    identifier,
    cardinality: "single",
    base_type: "float",
    ...(label === undefined ? {} : { label }),
  };
}

/** A test part or section `identifier` titled `title`. */
function titled(identifier: string, title: string) {
  return { identifier, title };
}

/** Which of `outcomes`, of a test of `parts`, is called what, but repeats. */
function called(
  outcomes: readonly DeclaredOutcome[],
  parts: Parameters<typeof namedOutcomes>[0]["parts"] = [],
) {
  return namedOutcomes({ outcomes, parts }, WORDS)
    .filter(({ isRepeated }) => !isRepeated)
    .map(({ identifier, name }) => [identifier, name]);
}

/** platform/staff-interface/examinations#Outcomes of a rank by their labels */
test("an outcome is called by its label, with its identifier where two have the same", () => {
  expect(
    called([
      score("TOTAL", "Total score"),
      score("MATH_1", "Mathematics"),
      score("MATH_2", "Mathematics"),
      score("SCORE"),
      { identifier: "PASS", cardinality: "single", base_type: "boolean" },
      score("LEVEL"),
    ]),
  ).toEqual([
    ["TOTAL", "Total score"],
    ["MATH_1", "Mathematics (MATH_1)"],
    ["MATH_2", "Mathematics (MATH_2)"],
    ["SCORE", WORDS.total],
    ["PASS", WORDS.passed],
    ["LEVEL", "LEVEL"],
  ]);
});

/**
 * platform/staff-interface/examinations#Scores that candidates do not read
 * platform/staff-interface/examinations#Sections of one title
 */
test("a score without a label is called by the part or the section it is of, with the sections it sums where another has the same name", () => {
  expect(
    called(
      [
        score("SCORE"),
        score("P1"),
        score("S1"),
        score("S2", "Vocabulary score"),
        score("P2"),
        score("S3"),
        score("S4"),
        score("T1", "Grammar"),
      ],
      [
        {
          ...titled("P1", "Reading"),
          sections: [titled("S1", "Grammar"), titled("S2", "Vocabulary")],
        },
        {
          ...titled("P2", "Listening"),
          sections: [titled("S3", "Grammar"), titled("S4", "Reading")],
        },
      ],
    ),
  ).toEqual([
    ["SCORE", WORDS.total],
    ["P1", "Reading (sections 1 to 2)"],
    ["S1", "Grammar (section 1)"],
    ["S2", "Vocabulary score"],
    ["P2", "Listening"],
    ["S3", "Grammar (section 3)"],
    ["S4", "Reading (section 4)"],
    ["T1", "Grammar"],
  ]);
});

/** platform/staff-interface/examinations#Scores that are one */
test.for([
  [
    "the only part and its only section are the whole test",
    ["SCORE", "P1", "S1"],
    [["P1", ["S1"]]],
    ["SCORE"],
  ],
  [
    "the only part of several sections is the whole test",
    ["SCORE", "P1", "S1", "S2"],
    [["P1", ["S1", "S2"]]],
    ["SCORE", "S1", "S2"],
  ],
  [
    "the only section of one of two parts is that part",
    ["SCORE", "P1", "S1", "P2", "S2", "S3"],
    [
      ["P1", ["S1"]],
      ["P2", ["S2", "S3"]],
    ],
    ["SCORE", "P1", "P2", "S2", "S3"],
  ],
  [
    "a part is its only section, whose score candidates read",
    ["SCORE", "P1", "S1*", "P2", "S2"],
    [
      ["P1", ["S1"]],
      ["P2", ["S2"]],
    ],
    ["SCORE", "S1", "P2"],
  ],
  [
    "a test that declares no score of the whole keeps that of its only part",
    ["P1", "S1"],
    [["P1", ["S1"]]],
    ["P1"],
  ],
] as const)("%s", ([, declared, parts, kept]) => {
  const outcomes = declared.map((identifier) =>
    identifier.endsWith("*")
      ? score(identifier.slice(0, -1), "Read by candidates")
      : score(identifier),
  );
  const structure = parts.map(([part, sections]) => ({
    ...titled(part, part),
    sections: sections.map((section) => titled(section, section)),
  }));
  expect(called(outcomes, structure).map(([identifier]) => identifier)).toEqual(
    kept,
  );
});
