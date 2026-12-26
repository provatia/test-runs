import { expect, test } from "vitest";

import {
  anchorsOf,
  brokenReferences,
  cutMessages,
  definedTerms,
  repeatedSentences,
  ruledOutTerms,
  termFindings,
  translationFindings,
  undeclaredScripts,
  unknownControls,
  unknownHeadings,
  unlistedVariables,
  unmatchedCapabilities,
  unnamedOperations,
  unreadVariables,
  unwrittenRecords,
  withoutAlternative,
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

test("a title quoted behind a document that is none of its headings is found, each of a list", () => {
  const known = new Set(
    anchorsOf({ path: "docs/b.md", text: "## Growth\n\n## The `c`, twice" }),
  );
  const text = [
    '`docs/b.md` "Growth", (`docs/b.md`, "The c, twice"), `specs/b` "Size"',
    '`docs/b.md` "Growth", "Size", and "Speed"',
  ].join("\n");
  expect(unknownHeadings({ path: "a.md", text }, known)).toEqual([
    { place: "a.md:2", message: 'docs/b.md has no heading "Size"' },
    { place: "a.md:2", message: 'docs/b.md has no heading "Speed"' },
  ]);
});

test("a decision without an alternative is found, whatever the next one names", () => {
  const text = [
    "### Kernel",
    "#### Time",
    "One clock.",
    "#### Events",
    "One log.",
    "*Alternative: a broker.* A second service.",
    "#### Queues",
    "Rows.",
    "### Player",
    "*Alternative: none of these.*",
  ].join("\n");
  expect(withoutAlternative({ path: "design.md", text })).toEqual([
    {
      place: "design.md:2",
      message: '"Time" names no alternative',
    },
    {
      place: "design.md:7",
      message: '"Queues" names no alternative',
    },
  ]);
});

test("a capability without a spec and a spec that no proposal lists are found", () => {
  const proposals = [
    {
      path: "a/proposal.md",
      text: "| `kernel/time` | When |\n- `lti/links`: One",
    },
    { path: "b/proposal.md", text: "- `kernel/events`: What" },
  ];
  expect(
    unmatchedCapabilities(proposals, [
      "openspec/specs/kernel/time/spec.md",
      "openspec/changes/b/specs/kernel/events/spec.md",
      "openspec/specs/player/shell/spec.md",
    ]),
  ).toEqual([
    {
      place: "a/proposal.md:2",
      message: "no spec defines the capability lti/links",
    },
    {
      place: "openspec/specs/player/shell/spec.md",
      message: "no proposal lists the spec as a capability",
    },
  ]);
});

test("a name in bold that no screen shows whole is found, with what a screen fills in left open", () => {
  const text = [
    "Press **Admit all …**.",
    "Then **Correct the mark …**, and **Save … questions**.",
    "**Nobody starts** is part of a name, and **The rows** ends without its mark.",
  ].join("\n");
  const strings = `
    all: (count) => \`Admit all \${count}\`, fix: "Correct the
      score", late: "Nobody starts after", rows: "The rows:",
    save: (count) => \`Save \${counted(count, "question")}\``;
  expect(
    unknownControls({ path: "docs/staff-guide.md", text }, strings),
  ).toEqual([
    {
      place: "docs/staff-guide.md:2",
      message: "no screen shows **Correct the mark …**",
    },
    {
      place: "docs/staff-guide.md:3",
      message: "no screen shows **Nobody starts**",
    },
  ]);
});

test("a variable of the environment that a document names and no code reads is found", () => {
  const text =
    "Set `PROVATIA_S3_*`, `PROVATIA_S3_REGION`, `PROVATIA_DATABASE_URL_EU`,\nand `PROVATIA_SECRETS_KEY`.";
  expect(
    unreadVariables(
      { path: "docs/operating.md", text },
      new Set(["PROVATIA_S3_REGION", "PROVATIA_SECRET_KEY"]),
    ),
  ).toEqual([
    {
      place: "docs/operating.md:2",
      message: "nothing reads `PROVATIA_SECRETS_KEY`",
    },
  ]);
});

test("a variable of a service that the guide of installing does not list is found", () => {
  const configuration = {
    path: "crates/provatia-lti-tool/src/configuration.rs",
    text: [
      'pub const DATABASE_URL: &str = "PROVATIA_LTI_DATABASE_URL";',
      'pub const DATABASES: &str = "PROVATIA_LTI_DATABASE_";',
      'pub const SECRET: &str = "PROVATIA_LTI_SECRET";',
    ].join("\n"),
  };
  const guide =
    "`<PREFIX>DATABASE_URL`, `PROVATIA_LTI_DATABASE_<NAME>`, `PROVATIA_LTI_SECRET_KEY`";
  expect(unlistedVariables(configuration, guide)).toEqual([
    {
      place: "crates/provatia-lti-tool/src/configuration.rs:3",
      message: "docs/installing.md does not list `PROVATIA_LTI_SECRET`",
    },
  ]);
});

test("a log record that a document quotes and no service writes is found", () => {
  const text = [
    "| Record | Means |",
    "|---|---|",
    "| `a row was not processed` | It is tried again |",
    "| `the database cannot be read` | Nobody is served |",
    "",
    "Read `stored attempt cannot be used`, then `docker compose logs kernel`.",
    "Read `stored attempt is not used`.",
  ].join("\n");
  expect(
    unwrittenRecords(
      { path: "docs/operating.md", text },
      'log::warning("a row was not processed", []); format!("stored {kind} cannot be used")',
    ),
  ).toEqual([
    {
      place: "docs/operating.md:4",
      message: "no service writes `the database cannot be read`",
    },
    {
      place: "docs/operating.md:7",
      message: "no service writes `stored attempt is not used`",
    },
  ]);
});

test("a script that no package has is found in a command of pnpm, not in prose", () => {
  const text = [
    "In pnpm workspaces, `pnpm install`, `pnpm build`, and `pnpm test`.",
    "```sh",
    "pnpm --filter @p/a test",
    "pnpm build pnpm --filter @p/a build",
    "```",
  ].join("\n");
  expect(
    undeclaredScripts(
      { path: "a.md", text },
      new Set(["build", "--filter @p/a test"]),
    ),
  ).toEqual([
    {
      place: "a.md:1",
      message: "no package has the script that `pnpm test` runs",
    },
    {
      place: "a.md:4",
      message: "no package has the script that `pnpm --filter @p/a build` runs",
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

test("a term is found that holds a defined one, as an item bank written as a question bank", () => {
  const glossary = read("docs/glossary.md");
  expect(
    termFindings(
      { path: "a.md", text: "The question bank." },
      ruledOutTerms(glossary),
      definedTerms(glossary),
    ),
  ).toMatchObject([{ place: "a.md:1" }]);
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

test("a semicolon is found in a message of a sequence diagram, and nowhere else", () => {
  const text = [
    "One; two.",
    "```mermaid",
    "sequenceDiagram",
    "  a->>b: one; two",
    "```",
    "```mermaid",
    "flowchart LR",
    '  a["one; two"]',
    "```",
  ].join("\n");
  expect(cutMessages({ path: "a.md", text })).toMatchObject([
    { place: "a.md:4" },
  ]);
});

test("a sentence of 15 words that stands in two documents is found in the second", () => {
  const sentence = `${"word ".repeat(14)}end.`;
  expect(
    repeatedSentences([
      { path: "a.md", text: `${sentence} More.` },
      { path: "b.md", text: `Short one.\n| ${sentence} |` },
      { path: "c.md", text: `| Short | ${sentence.slice(0, -1)} |` },
      { path: "d.md", text: "1.4.1, ".repeat(15) },
      { path: "e.md", text: "1.4.1, ".repeat(15) },
    ]),
  ).toEqual([
    { place: "b.md:2", message: "the sentence also stands at a.md:1" },
    { place: "c.md:1", message: "the sentence also stands at a.md:1" },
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
