import { expect, test } from "vitest";

import {
  anchorsOf,
  brokenReferences,
  definedTerms,
  repeatedSentences,
  ruledOutTerms,
  termFindings,
  translationFindings,
  unknownControls,
  unnamedOperations,
  unwrittenRecords,
} from "../check-documents.ts";
import { read } from "../lib/workspace.ts";

test("a link or a path that leads nowhere is found, outside a fenced block", () => {
  const text = [
    "[a](b.md#the-c) [a](c.md) [a](b.md#d) `docs/b.md` `docs/c.md` `b/c`",
    "```",
    "`docs/c.md`",
    "```",
  ].join("\n");
  expect(
    brokenReferences(
      { path: "docs/a.md", text },
      new Set([
        "docs",
        "docs/a.md",
        "docs/b.md",
        ...anchorsOf({ path: "docs/b.md", text: "# The `c`" }),
      ]),
    ).map(({ message }) => message),
  ).toEqual([
    "](c.md) leads nowhere",
    "](b.md#d) leads nowhere",
    "`docs/c.md` leads nowhere",
  ]);
});

test("a control in bold that no screen has is found, with what a screen fills in left open", () => {
  expect(
    unknownControls(
      {
        path: "docs/staff-guide.md",
        text: "Press **Admit all …**.\nThen **Correct the mark …**, and **Save**.",
      },
      'all: (count) => `Admit all ${count}`, save: "Save", fix: "Correct the\n score"',
    ),
  ).toEqual([
    {
      place: "docs/staff-guide.md:2",
      message: "no screen shows **Correct the mark …**",
    },
  ]);
});

test("a log record that no service writes is found, in a table of records", () => {
  const text = [
    "| Member | Holds |",
    "|---|---|",
    "| `time` | When |",
    "",
    "| Record | Means |",
    "|---|---|",
    "| `a row was not processed` | It is tried again |",
    "| `the database cannot be read` | Nobody is served |",
    "",
  ].join("\n");
  expect(
    unwrittenRecords(
      { path: "docs/operating.md", text },
      'log::warning("a row was not processed", []);',
    ),
  ).toEqual([
    {
      place: "docs/operating.md:8",
      message: "no service writes `the database cannot be read`",
    },
  ]);
});

test.each([
  ["lacks a row", "# Panduan\n\nPilih.\n\n## Masuk\n\n| A | B |\n", 5],
  ["lacks a section", "# Panduan\n\nPilih.\n", 4],
  ["lacks its first paragraph", "# Panduan\n\n## Masuk\n", 1],
  [
    "has a section more",
    "# Panduan\n\nPilih.\n\n## Masuk\n\n| A | B |\n| 1 | 2 |\n\n## Keluar\n",
    10,
  ],
])("a translation that %s is found", (_, text, line) => {
  const original = {
    path: "docs/staff-guide.md",
    text: "# Guide\n\nChoose.\n\n## Sign in\n\n| A | B |\n| 1 | 2 |\n",
  };
  const path = "docs/staff-guide.id.md";
  expect(translationFindings(original, { path, text })).toMatchObject([
    { place: `${path}:${String(line)}` },
  ]);
  expect(
    translationFindings(original, {
      path,
      text: "# Panduan\n\nPilih yang mana saja.\n\n## Masuk\n\n| A | B |\n| 1 | 2 |\n",
    }),
  ).toEqual([]);
});

test("a term the glossary rules out in every context is found, outside code", () => {
  const terms = ruledOutTerms(
    [
      "| Attempt | One try | exam run, try |",
      "| Token | A secret | pass key (as a name) |",
    ].join("\n"),
  );
  expect(terms).toEqual(["exam run"]);
  expect(
    termFindings({ path: "a.md", text: "An Exam run.\n`exam run`" }, terms),
  ).toMatchObject([{ place: "a.md:1" }]);
});

test("the glossary rules out the words a reference simulation and a score board are never written as", () => {
  const terms = ruledOutTerms(read("docs/glossary.md"));
  expect(
    termFindings(
      { path: "a.md", text: "The live board.\nThe reference exam." },
      terms,
    ),
  ).toMatchObject([{ place: "a.md:1" }, { place: "a.md:2" }]);
});

test("a start code written as a session token is found, and a candidate session token is not", () => {
  const glossary = read("docs/glossary.md");
  expect(
    termFindings(
      {
        path: "a.md",
        text: "Announce the session token.\nThe candidate session token.",
      },
      ruledOutTerms(glossary),
      definedTerms(glossary),
    ),
  ).toMatchObject([{ place: "a.md:1" }]);
});

test("a sentence of 15 words that stands in two documents is found in the second", () => {
  const sentence = `${"word ".repeat(14)}end.`;
  expect(
    repeatedSentences([
      { path: "a.md", text: `${sentence} More.` },
      { path: "b.md", text: `Short one.\n| ${sentence} |` },
    ]),
  ).toEqual([
    { place: "b.md:2", message: "the sentence also stands at a.md:1" },
  ]);
});

test("an operation that no page of the guide names is found", () => {
  const description = JSON.stringify({
    paths: {
      "/v1/tests": { get: {}, post: {} },
      "/v1/tests/{test}": { get: {} },
    },
  });
  expect(
    unnamedOperations(
      "a.json",
      description,
      "`GET /v1/tests`, `GET /v1/tests/{test}`",
    ),
  ).toEqual([
    { place: "a.json", message: "no page of the guide names POST /v1/tests" },
  ]);
});
