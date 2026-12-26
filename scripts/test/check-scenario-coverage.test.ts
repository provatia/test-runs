import { expect, test } from "vitest";

import {
  findingsIn,
  repeatedReferences,
  repeatedScenarios,
  scenariosOf,
  unknownDecisions,
  unknownQuotations,
  unknownReferences,
  unnamed,
} from "../check-scenario-coverage.ts";

test("the scenarios of a requirement that an active change modifies or removes are not asked for, nor what it adds", () => {
  const main = [
    "### Requirement: Admission",
    "#### Scenario: Admitted to an attempt",
    "### Requirement: Each alone",
    "#### Scenario: Kernel fails",
    "### Requirement: Refusal",
    "#### Scenario: Refused",
  ].join("\n");
  const delta = [
    "## ADDED Requirements",
    "### Requirement: Start",
    // The title of a requirement of the main spec, which stays.
    "#### Scenario: Refusal",
    "## MODIFIED Requirements",
    "### Requirement: Admission",
    "#### Scenario: Admitted with no attempt",
    "## REMOVED Requirements",
    "### Requirement: Each alone",
  ].join("\n");
  expect([
    ...scenariosOf([
      { path: "openspec/specs/a/b/spec.md", text: main },
      { path: "openspec/changes/c/specs/a/b/spec.md", text: delta },
    ]),
  ]).toEqual(["a/b#Refused"]);
});

test("a scenario is named whole, at the end of a line or before a quote", () => {
  const scenarios = new Set(["a/b#Late save"]);
  expect(unnamed(scenarios, "/// a/b#Late save")).toEqual([]);
  expect(unnamed(scenarios, '"a/b#Late save"')).toEqual([]);
  expect(unnamed(scenarios, "/// a/b#Late save refused")).toHaveLength(1);
  const deep = new Set(["a/b/c#Deep save"]);
  expect(unnamed(deep, "/// a/b/c#Deep save")).toEqual([]);
});

test("a reference that names no scenario or requirement of its spec is found", () => {
  const specs = [{ path: "openspec/specs/a/b/spec.md", text: "" }];
  const titles = new Set(["a/b#Late save", "a/b#Saving", "a/b/c#Deep save"]);
  const references = (text: string) =>
    unknownReferences(specs, titles, [{ path: "c.rs", text }]);
  expect(references("/// a/b#Late save\n/// a/b#Saving")).toEqual([]);
  expect(references("`a/b#Late save\\`")).toEqual([]);
  expect(references("/// x/a/b#Late saves")).toEqual([]);
  expect(references("// of\n// a/b#Saving.\n// a/b/c#Deep save")).toEqual([]);
  expect(references("/// a/gone#Late save")).toHaveLength(1);
  expect(references("/// a/b/c#Late save")).toHaveLength(1);
  expect(references("\n/// a/b#Late saves")).toEqual([
    {
      place: "c.rs:2",
      message: "a/b#Late saves names no scenario or requirement",
    },
  ]);
});

test("a comment that names a scenario twice is found, and two comments are not", () => {
  const found = (text: string) =>
    repeatedReferences([{ path: "c.rs", text }]).map(({ place }) => place);
  const once = "/// a/b#Late save\n/// a/b#Late saves\nfn one() {}\n";
  expect(found(`${once}/// a/b#Late save\nfn two() {}`)).toEqual([]);
  expect(found(`fn a() {}\n${once.replace("saves", "save")}`)).toEqual([
    "c.rs:2",
  ]);
  expect(found("/**\n * a/b#Late save\n * It.\n * a/b#Late save\n */")).toEqual(
    ["c.rs:2"],
  );
});

test("a quoted title that its spec lacks is found, wherever a line ends", () => {
  const titles = new Set(["a/b#Late save", "a/b#Saving", "a/b/c#Deep save"]);
  // Not written out, since the check reads this file too.
  const spec = ["specs", "a", "b"].join("/");
  const quotations = (text: string) =>
    unknownQuotations(
      [{ path: "openspec/specs/a/b/spec.md", text: "" }],
      titles,
      [{ path: "c.rs", text }],
    );
  expect(quotations(`// ${spec} "Late\n// save", and "Saving"`)).toEqual([]);
  expect(quotations(`${spec} says "Late saves"`)).toEqual([]);
  expect(quotations(`${spec}/c "Deep save"`)).toEqual([]);
  expect(quotations(`${spec}/c "Late save"`)).toHaveLength(1);
  expect(quotations(`\n * ${spec}\n * "Saving" and "Late\n * saves"`)).toEqual([
    {
      place: "c.rs:2",
      message: "a/b#Late saves names no scenario or requirement",
    },
  ]);
});

test("a title quoted after the path of a spec in backticks is looked for in that spec", () => {
  const quotations = (text: string) =>
    unknownQuotations(
      [{ path: "openspec/specs/a/b/spec.md", text: "" }],
      new Set(["a/b#Late save"]),
      [{ path: "c.md", text }],
    ).map(({ message }) => message);
  expect(quotations('`a/b` "Late save"')).toEqual([]);
  expect(quotations('`a/b` "Late save" and "Early save"')).toEqual([
    "a/b#Early save names no scenario or requirement",
  ]);
  expect(quotations('`a/gone` "Late save"')).toHaveLength(1);
  expect(quotations('`docs/a` "Late saves", a/b "Late saves"')).toEqual([]);
});

test("a design decision cited by a title no design has is found, also in a list", () => {
  // Apart, so that the check does not read this test as a citation.
  const cited = ["design", "decision"].join(" ");
  const decisions = (text: string) =>
    unknownDecisions(new Set(["Results leave as documents", "Layout"]), [
      { path: "c.rs", text },
    ]).map(({ message }) => message);
  expect(
    decisions(`/// (${cited} "Results leave\n/// as documents").`),
  ).toEqual([]);
  expect(
    decisions(`-- [${cited}](a.md)\n-- "Results leave as documents"`),
  ).toEqual([]);
  expect(decisions(`${cited} "[Results leave as documents](a.md)"`)).toEqual(
    [],
  );
  expect(decisions(`{ "reason": "(${cited} \\"Results\\")" }`)).toEqual([
    '"Results" is the title of no decision',
  ]);
  expect(decisions(`(${cited}s "Layout" and "Names")`)).toEqual([
    '"Names" is the title of no decision',
  ]);
  expect(
    decisions(`${cited.replace("design d", "D")} "Names" says why.`),
  ).toEqual(['"Names" is the title of no decision']);
});

test("a scenario titled as an earlier one of its spec is found", () => {
  const text = [
    "### Requirement: Saving",
    "#### Scenario: Saving",
    "#### Scenario: Late save",
    "### Requirement: Rank",
    "#### Scenario: Late save",
  ].join("\n");
  expect(
    repeatedScenarios([{ path: "openspec/specs/a/b/spec.md", text }]),
  ).toEqual([
    {
      place: "openspec/specs/a/b/spec.md:5",
      message: "another scenario of the spec is titled Late save",
    },
  ]);
});

test("one fault of each kind in a repository is found, and nothing else", () => {
  const spec = [
    "### Requirement: Save",
    "#### Scenario: Saved",
    "#### Scenario: Saved twice",
    "### Requirement: End",
    "#### Scenario: Ended",
    "#### Scenario: Ended",
  ].join("\n");
  // Apart, so that the check does not read these texts as references.
  const scenario = (title: string) => `// ${["a/b", title].join("#")}`;
  const decision = ["design", "decision"].join(" ");
  const files = [
    { path: "openspec/specs/a/b/spec.md", text: spec },
    { path: "openspec/changes/archive/c/design.md", text: "#### Layout" },
    { path: "a.rs", text: `${scenario("Saved")}\n${scenario("Ended")}` },
    { path: "b.rs", text: scenario("Gone") },
    { path: "c.rs", text: `${scenario("Saved")}\n${scenario("Saved")}` },
    { path: "d.md", text: ["`specs/a/b`", '"Lost"'].join(" ") },
    { path: "e.md", text: `${decision} "Layout", ${decision} "Colour"` },
  ];
  expect(findingsIn(files).map(({ place }) => place)).toEqual([
    "a/b#Saved twice",
    "b.rs:1",
    "c.rs:1",
    "d.md:1",
    "e.md:1",
    "openspec/specs/a/b/spec.md:6",
  ]);
});
