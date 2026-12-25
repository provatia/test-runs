import { dirname } from "node:path";

import { expect, test } from "vitest";

import {
  apiNameFindings,
  conditionalChangeFindings,
  locationFindings,
  parameterNameFindings,
  timeNameFindings,
} from "../check-api-conventions.ts";
import {
  changedParts,
  readSuites,
  shared,
  SUITE_NEEDS,
} from "../changed-parts.ts";
import { partFindings, styleFindings } from "../check-component-styles.ts";
import { examplesOf } from "../check-doc-examples.ts";
import {
  anchorsOf,
  brokenReferences,
  definedTerms,
  repeatedSentences,
  ruledOutTerms,
  termFindings,
  threatFindings,
  translationFindings,
  unknownControls,
  unnamedOperations,
} from "../check-documents.ts";
import { galleryFindings, unpicturedStories } from "../check-gallery.ts";
import { boundaryFindings, licenseFindings } from "../check-licences.ts";
import { pinFindings } from "../check-pins.ts";
import {
  repeatedScenarios,
  scenariosOf,
  unknownDecisions,
  unknownQuotations,
  unknownReferences,
  unnamed,
} from "../check-scenario-coverage.ts";
import { secretFindings } from "../check-secret-types.ts";
import { unusedNames } from "../check-unused.ts";
import { billOfMaterials } from "../lib/bill-of-materials.ts";
import { initialChunks, withSettledNames } from "../lib/bundle-manifest.ts";
import { differenceOf, scriptOf } from "../lib/guide.ts";
import { read, trackedFiles, trackedPaths } from "../lib/workspace.ts";

/** What `changedParts` says of `paths`, as the names of what runs. */
function changed(...paths: string[]) {
  const { suites, ...parts } = changedParts(paths);
  return {
    ...Object.fromEntries(
      Object.entries(parts).filter(([, part]) =>
        Array.isArray(part) ? part.length > 0 : part,
      ),
    ),
    ...(suites.length > 0 && { suites: suites.map(({ name }) => name) }),
  };
}

const EVERY_SUITE = readSuites().map(({ name }) => name);
const EVERYTHING = {
  code: true,
  crates: expect.arrayContaining([
    "crates/provatia-api",
    "tools/provatia-programmes",
  ]) as unknown,
  kernel: ["filesystem", "s3"],
  packages: expect.arrayContaining(["packages/tokens"]) as unknown,
  galleries: [
    "packages/candidate-interface",
    "packages/player-components",
    "packages/staff-interface",
  ],
  suites: EVERY_SUITE,
  installation: true,
  start: true,
};
const OF_STAFF = [
  "packages/staff-interface",
  "tools/end-to-end/launch",
  "tools/end-to-end/attempts",
  "tools/end-to-end/examination",
  "tools/end-to-end/simulations",
];

test.each([
  [[], EVERYTHING],
  [["Cargo.lock"], EVERYTHING],
  [["docs/glossary.md", "openspec/specs/kernel/access/spec.md"], {}],
  [["scripts/check-pins.ts"], { code: true }],
  [["docs/player.md"], { suites: ["packages/player"] }],
  [["crates/provatia-api/README.md"], { crates: ["crates/provatia-api"] }],
  [
    ["crates/provatia-lti/src/lib.rs"],
    {
      code: true,
      crates: [
        "crates/provatia-lti",
        "tools/provatia-test-learning-platform",
        "crates/provatia-lti-tool",
        "tools/provatia-lti-tool-testing",
      ],
      suites: ["crates/provatia-lti-tool", "tools/end-to-end/launch"],
      installation: true,
    },
  ],
  [
    ["crates/provatia-qti/src/lib.rs"],
    {
      code: true,
      crates: [
        "crates/provatia-qti",
        "crates/provatia-qti-package",
        "crates/provatia-qti-runtime",
        "tools/provatia-runtime-adapter",
        "crates/provatia-platform",
        "tools/provatia-conformance",
        "tools/provatia-programmes",
      ],
      kernel: ["filesystem"],
      packages: ["packages/player-components"],
      suites: EVERY_SUITE,
      installation: true,
      start: true,
    },
  ],
  [
    ["crates/provatia-kernel/tests/kernel/events.rs"],
    { code: true, kernel: ["filesystem", "s3"] },
  ],
  [
    ["crates/provatia-lti-tool/tests/against_kernel/main.rs"],
    { code: true, suites: ["crates/provatia-lti-tool"] },
  ],
  [
    ["packages/staff-interface/src/main.tsx"],
    {
      code: true,
      packages: ["packages/staff-interface"],
      galleries: ["packages/staff-interface"],
      suites: OF_STAFF,
      installation: true,
      start: true,
    },
  ],
  [
    ["packages/staff-interface/test/unit/support.test.tsx"],
    { code: true, packages: ["packages/staff-interface"] },
  ],
  [
    ["packages/staff-interface/test/screens/rooms.spec.ts"],
    { code: true, suites: ["packages/staff-interface"] },
  ],
  [
    ["packages/staff-interface/test/gallery/stories.ts"],
    { code: true, galleries: ["packages/staff-interface"] },
  ],
  [
    ["packages/attempt-controller/test/environment.ts"],
    {
      code: true,
      packages: ["packages/attempt-controller"],
      suites: ["packages/attempt-controller"],
    },
  ],
  [
    ["programmes/demands.json"],
    {
      code: true,
      crates: ["crates/provatia-qti-runtime", "tools/provatia-programmes"],
      suites: ["tools/end-to-end/simulations"],
    },
  ],
  [["Dockerfile"], { code: true, installation: true }],
])("a change to %j needs %j", (paths, needed) => {
  expect(changed(...paths)).toEqual(needed);
});

/** What the suites are of, as the repository holds them. */
test("scripts/lib/suites.sh lists every suite against a kernel", () => {
  const packages = trackedFiles(/^packages\/[^/]+\/package\.json$/)
    .filter(({ text }) => text.includes('"test-kernel":'))
    .map(({ path }) => dirname(path));
  const others = trackedPaths().flatMap((path) => {
    const [, suite] =
      /^(crates\/[^/]+)\/tests\/against_kernel\/main\.rs$|^(tools\/end-to-end\/(?!local-start|screen-reader)[^/]+)\/playwright\.config\.ts$/
        .exec(path)
        ?.filter(Boolean) ?? [];
    return suite ?? (/^scripts\/test-.*-guide\.ts$/.test(path) ? path : []);
  });
  expect(EVERY_SUITE.toSorted()).toEqual([...packages, ...others].toSorted());
  expect(EVERY_SUITE).toEqual(expect.arrayContaining(Object.keys(SUITE_NEEDS)));
});

test("each suite is on one machine, and the longest has the least beside it", () => {
  const suites = [
    { name: "a", minutes: 3 },
    { name: "b", minutes: 20 },
    { name: "c", minutes: 9 },
    { name: "d", minutes: 7 },
  ];
  expect(shared(suites)).toEqual(["b", "c d a"]);
  expect(shared([])).toEqual([]);
});

/** player/design-system#Controls of one look */
test.each([
  ["<button", false],
  ['<button class="own"', false],
  ['<button class="provatia-button"', true],
  ['<button\n @click=${() => {}}\n class="provatia-button own"', true],
  ['<select class="provatia-field-control"', false],
  [
    '<span class="provatia-select"><select class="provatia-field-control"',
    true,
  ],
  ['<input type="range"', true],
])("whether a control that is written %s wears a part: %s", (tag, wears) => {
  const file = { path: "packages/player/src/a.ts", text: `${tag}>` };
  expect(partFindings(file)).toHaveLength(wears ? 0 : 1);
});

const TOKENS = new Set(["--provatia-semantic-color-text"]);

/** A stylesheet and a module, each with `declaration` on its second line. */
function styled(declaration: string) {
  return [
    { path: "a.css", text: `.a {\n${declaration}; }` },
    { path: "a.ts", text: `const A = css\`:host {\n${declaration}; }\`;` },
  ];
}

/** player/design-system#Component styles */
test.each([
  "color: var(--provatia-semantic-color-text)",
  "stroke: currentColor",
  "margin: 0 auto",
  "inline-size: calc(100% - 0)",
  "grid-template-columns: repeat(3, 1fr)",
  "line-height: 0",
  "outline: none",
])("a component may hold the style %s", (declaration) => {
  for (const file of styled(declaration)) {
    expect(styleFindings(file, TOKENS)).toEqual([]);
  }
});

/** player/design-system#Component styles */
test.each([
  "color: #fff",
  "color: white",
  "background: linear-gradient(currentColor, white)",
  "color: rgb(0 0 0)",
  "margin: 4px",
  "margin: calc(1rem + 0)",
  "transition: color 200ms",
  "font-size: 90%",
  "line-height: 1.5",
  "color: var(--provatia-semantic-color-none)",
  "color: var(--provatia-semantic-color-text, 0)",
  "--provatia-semantic-color-text: inherit",
  "outline: auto",
])("a component does not hold the style %s", (declaration) => {
  for (const file of styled(declaration)) {
    expect(styleFindings(file, TOKENS)).toMatchObject([
      { place: `${file.path}:2` },
    ]);
  }
});

test.each([
  '<p style="color: red">',
  "element.style.color = x",
  "unsafeCSS(x)",
])("a style outside a stylesheet is found, as in %s", (text) => {
  expect(styleFindings({ path: "a.ts", text }, TOKENS)).toHaveLength(1);
});

test("the blocks of a README and of a comment are examples, without the margin", () => {
  expect(
    examplesOf({ path: "README.md", text: "Text\n```ts\nstart();\n```\n" }),
  ).toEqual([
    { language: "ts", code: "start();\n", path: "README.md", line: 3 },
  ]);
  expect(
    examplesOf({
      path: "a.ts",
      text: "/**\n * ```tsx\n * <A>\n *\n *   b\n * ```\n */\n",
    }),
  ).toEqual([{ language: "tsx", code: "<A>\n\n  b\n", path: "a.ts", line: 3 }]);
});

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

test.each([
  ["lacks a row", "# Panduan\n\nPilih.\n\n## Masuk\n\n| A | B |\n", 5],
  ["lacks a section", "# Panduan\n\nPilih.\n", 4],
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

test.each([
  ["Isolation", "no_row_leaks", 0],
  ["Another", "no_row_leaks", 1],
  ["Isolation", "another", 1],
])(
  "a threat with the requirement %s and the test %s has %i faults",
  (requirement, name, count) => {
    const text = `| A leak | \`specs/a/b\` "${requirement}" | the test \`${name}\` of \`a.rs\` |`;
    expect(
      threatFindings(
        { path: "model.md", text },
        new Set(["a/b#Isolation"]),
        () => "fn no_row_leaks() {}",
      ),
    ).toHaveLength(count);
  },
);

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

test.each([
  ["Apache-2.0", "Apache-2.0", "LICENSE", 0],
  ["Apache-2.0", "AGPL-3.0-only", "LICENSE", 1],
  ["Apache-2.0", "Apache-2.0", "nothing", 1],
  ["AGPL-3.0-only", "AGPL-3.0-only", "nothing", 0],
])(
  "a part under %s that depends on one under %s and on a crate of another repository, and holds %s, has %i faults",
  (license, dependencyLicense, held, count) => {
    const parts = [
      { name: "a", directory: "a", license, dependencies: ["b", "serde"] },
      {
        name: "b",
        directory: "b",
        license: dependencyLicense,
        dependencies: [],
      },
    ];
    expect(
      boundaryFindings(
        parts,
        (directory) => directory === "b" || held === "LICENSE",
      ),
    ).toHaveLength(count);
  },
);

test("a package whose licence the list lacks is found", () => {
  expect(
    licenseFindings(
      { MIT: [{ name: "a" }], "(MIT OR GPL-3.0)": [{ name: "b" }] },
      new Set(["MIT"]),
    ),
  ).toEqual([
    {
      place: "b",
      message: "(MIT OR GPL-3.0) is no licence of deny.toml's list",
    },
  ]);
});

test("a component needs an entry, and each state a story or a reason, not both", () => {
  const source = {
    path: "packages/player-components/src/a.ts",
    text: 'customElements.define("a-b", AB);',
  };
  /** The faults of an entry that shows two states and explains `absent`. */
  const faults = (absent: readonly string[]) =>
    galleryFindings(
      [source],
      [
        {
          path: "packages/player-components/gallery/a.stories.ts",
          text: [
            "const META = {",
            '  component: "a-b",',
            "  parameters: { absentStates: {",
            ...absent.map((state) => `    "${state}": "None.",`),
            "  } },",
            "};",
            "export const Default: Story = {};",
            "export const RightToLeft: Story = {};",
          ].join("\n"),
        },
      ],
    ).length;
  const others = [
    "focused",
    "selected",
    "disabled",
    "invalid",
    "held",
    "held while the connection is lost",
    "saved",
    "refused",
    "read-only",
    "review",
  ];
  expect(galleryFindings([source], [])).toHaveLength(1);
  expect(faults(others)).toBe(0);
  expect(faults(others.slice(1))).toBe(1);
  expect(faults([...others, "default"])).toBe(1);
});

test("a story needs a screenshot", () => {
  const entry = {
    path: "packages/player-components/gallery/a.stories.ts",
    text: [
      "const META = {",
      '  title: "Interactions/Text entry",',
      "};",
      "export const Default: Story = {};",
      "export const RightToLeft: Story = {};",
    ].join("\n"),
  };
  const taken = (name: string) =>
    `packages/player-components/test/gallery/screenshots/interactions-text-entry--${name}--light.png`;
  expect(
    unpicturedStories([entry], [taken("default"), taken("right-to-left")]),
  ).toEqual([]);
  expect(unpicturedStories([entry], [taken("default")])).toEqual([
    {
      place: entry.path,
      message:
        "no screenshot interactions-text-entry--right-to-left--light.png",
    },
  ]);
});

test.each([
  ["image: postgres:17", 1],
  [`image: postgres:17@sha256:${"a".repeat(64)}`, 0],
  ["  - uses: actions/checkout@v5", 1],
  [`  - uses: actions/checkout@${"a".repeat(40)}`, 0],
  ["  - uses: ./.github/actions/rustup", 0],
  ["  - uses: docker://alpine:3", 1],
  ["container: node:26", 1],
  ["-P ubuntu-latest=act:latest", 1],
  ["FROM scratch", 0],
  [`FROM rust@sha256:${"a".repeat(64)} AS build\nFROM build`, 0],
  ["FROM rust:1 AS build\nFROM build", 1],
])("%j has %i references that could change", (text, count) => {
  expect(pinFindings({ path: "a.yaml", text })).toHaveLength(count);
});

test("a requirement of the main specs that an active change modifies or removes has the change's scenarios alone", () => {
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
    "#### Scenario: Started",
    "## MODIFIED Requirements",
    "### Requirement: Admission",
    "#### Scenario: Admitted with no attempt",
    "## REMOVED Requirements",
    "### Requirement: Each alone",
  ].join("\n");
  expect(
    [
      ...scenariosOf(
        [
          { path: "openspec/specs/a/b/spec.md", text: main },
          { path: "openspec/changes/c/specs/a/b/spec.md", text: delta },
        ],
        [],
      ),
    ].toSorted(),
  ).toEqual(["a/b#Admitted with no attempt", "a/b#Refused", "a/b#Started"]);
});

/** The scenarios asked of a change whose tasks are `tasks`. */
function askedOf(...tasks: string[]): string[] {
  const text = [
    "## ADDED Requirements",
    "### Requirement: Start",
    "#### Scenario: Started",
    "#### Scenario: Started twice",
    "### Requirement: End",
    "#### Scenario: Ended",
  ].join("\n");
  return [
    ...scenariosOf(
      [{ path: "openspec/changes/c/specs/a/b/spec.md", text }],
      [{ path: "openspec/changes/c/tasks.md", text: tasks.join("\n") }],
    ),
  ];
}

test("a scenario is asked for once a task that quotes it is ticked", () => {
  const start = '1.1 Start; verify `a/b` "Start", and `pnpm check`';
  const end = '1.2 End; verify `a/b` "End"';
  expect(askedOf(`- [ ] ${start}`, `- [ ] ${end}`)).toEqual([]);
  expect(askedOf(`- [x] ${start}`, `- [ ] ${end}`)).toEqual([
    "a/b#Started",
    "a/b#Started twice",
  ]);
  expect(askedOf(`- [x] ${start}`, `- [x] ${end}`)).toHaveLength(3);
});

test("a ticked task that quotes one scenario asks for that one alone", () => {
  const whole = '- [ ] 1.2 Repeat; verify `a/b` "Start" and "End"';
  expect(
    askedOf('- [x] 1.1 Start; verify `a/b` "Start" "Started"', whole),
  ).toEqual(["a/b#Started"]);
  expect(askedOf('- [x] 1.1 Start; verify `a/b` "Started"', whole)).toEqual([
    "a/b#Started",
  ]);
});

test("a scenario that no task quotes is asked for", () => {
  expect(askedOf('- [ ] 1.1 Start; verify `a/b` "Start"')).toEqual([
    "a/b#Ended",
  ]);
});

test("a scenario is named whole, at the end of a line or before a quote", () => {
  const scenarios = new Set(["a/b#Late save"]);
  expect(unnamed(scenarios, "/// a/b#Late save")).toEqual([]);
  expect(unnamed(scenarios, '"a/b#Late save"')).toEqual([]);
  expect(unnamed(scenarios, "/// a/b#Late save refused")).toHaveLength(1);
});

test("a reference that names no scenario or requirement of its spec is found", () => {
  const specs = [{ path: "openspec/specs/a/b/spec.md", text: "" }];
  const titles = new Set(["a/b#Late save", "a/b#Saving"]);
  const references = (text: string) =>
    unknownReferences(specs, titles, [{ path: "c.rs", text }]);
  expect(references("/// a/b#Late save\n/// a/b#Saving")).toEqual([]);
  expect(references("`a/b#Late save\\`")).toEqual([]);
  expect(references("/// x/a/b#Late saves")).toEqual([]);
  expect(references("// of\n// a/b#Saving.")).toEqual([]);
  expect(references("\n/// a/b#Late saves")).toEqual([
    {
      place: "c.rs:2",
      message: "a/b#Late saves names no scenario or requirement",
    },
  ]);
});

test("a quoted title that its spec lacks is found, wherever a line ends", () => {
  const titles = new Set(["a/b#Late save", "a/b#Saving"]);
  // Not written out, since the check reads this file too.
  const spec = ["specs", "a", "b"].join("/");
  const quotations = (text: string) =>
    unknownQuotations(titles, [{ path: "c.rs", text }]);
  expect(quotations(`// ${spec} "Late\n// save", and "Saving"`)).toEqual([]);
  expect(quotations(`${spec} says "Late saves"`)).toEqual([]);
  expect(quotations(`\n * ${spec}\n * "Saving" and "Late\n * saves"`)).toEqual([
    {
      place: "c.rs:2",
      message: "a/b#Late saves names no scenario or requirement",
    },
  ]);
});

test("a design decision named by its number, or by a title no design has, is found", () => {
  // Apart, so that the check does not read this test as a citation.
  const [cited, number] = ["design decision", 12];
  const decisions = (text: string) =>
    unknownDecisions(new Set(["Results leave as documents"]), [
      { path: "c.rs", text },
    ]).map(({ message }) => message);
  expect(
    decisions(`/// (${cited} "Results leave\n/// as documents").`),
  ).toEqual([]);
  expect(
    decisions(`-- [${cited}](a.md)\n-- "Results leave as documents"`),
  ).toEqual([]);
  expect(decisions(`{ "reason": "(${cited} \\"Results\\")" }`)).toEqual([
    'no design has a decision "Results"',
  ]);
  expect(decisions(`//! none (${cited}\n//! ${number}).`)).toEqual([
    `decision ${number} is named by its number: quote its title`,
  ]);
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

test("an export, a string, and a class that nothing uses are found", () => {
  const files = Object.entries({
    "src/index.ts": "export const entry = used;",
    "src/a.ts": "export const used = 1;\nexport function idle() {}",
    "src/b.ts": "export type Idle = 1;\nexport type Own = 1; let a: Own;",
    "src/c.ts": 'used; strings.shown; <p class="card">',
    "src/locales/english.ts":
      '{\n  shown: "Shown",\n  hidden: "Hidden",\n  of_the_api: "Its",',
    "src/locales/first/english.ts": '{\n  shown: "Shown",\n  first: "First",',
    "test/c.test.ts": "strings.hidden; support()",
    "test/support.ts":
      "export function support() {}\nexport const own = 1; own;",
    "gallery/a.stories.ts": "export const Shown = {};",
    "src/a.css": ".card { margin: 0; }\n.empty { margin: 0.5; }",
  })
    .map(([path, text]) => ({ path: `packages/a/${path}`, text }))
    .concat({
      path: "tools/b/src/d.ts",
      text: "strings.hidden;\nexport const alone = 1;",
    });
  expect(
    unusedNames(files, new Set(["packages/a/src/index.ts"])).map(
      ({ place }) => place,
    ),
  ).toEqual([
    "packages/a/src/a.ts:2",
    "packages/a/src/b.ts:1",
    "packages/a/test/support.ts:2",
    "tools/b/src/d.ts:2",
    "packages/a/src/locales/english.ts:3",
    "packages/a/src/locales/first/english.ts:3",
    "packages/a/src/a.css:2",
  ]);
});

/** kernel/api-conventions#Path named by a verb */
test.each([
  ["/v1/attempts/{attempt}/suspend", 1],
  ["/v1/staff-members/{staff_member}/deactivate", 1],
  ["/v1/examinations/{examination}/items/{item}/adjudicate-next", 1],
  ["/v1/attempts/{attempt}/suspension", 0],
  ["/v1/examinations/{examination}/close", 0],
  ["/v1/examinations/{examination}/release", 0],
])("%s names an act by a verb %i times", (route, count) => {
  const description = JSON.stringify({ paths: { [route]: {} } });
  expect(apiNameFindings("a.json", description)).toHaveLength(count);
});

/**
 * kernel/api-conventions#Member holding a time
 * platform/api-conventions#Member holding a time
 */
test.each([
  ["closes_at", 0],
  ["waiting_since", 1],
  ["reserved_until", 1],
])("a member %s holding a time breaks the rule %i times", (name, count) => {
  const description = JSON.stringify({
    components: {
      schemas: { A: { properties: { [name]: { format: "date-time" } } } },
    },
  });
  expect(timeNameFindings("a.json", description)).toHaveLength(count);
});

/** kernel/api-conventions#Creation at the singular of a collection */
test.each([
  [["/v1/entry/attempt", "/v1/entry/attempts/{attempt}/choice"], 1],
  [["/v1/entry/attempts", "/v1/entry/attempts/{attempt}/choice"], 0],
  [["/v1/entry", "/v1/examinations/{examination}/entries"], 0],
  [["/v1/delivery", "/v1/deliveries/{delivery}"], 1],
])("POST %j creates at a singular %i times", (routes, count) => {
  const description = JSON.stringify({
    paths: Object.fromEntries(routes.map((route) => [route, { post: {} }])),
  });
  expect(apiNameFindings("a.json", description)).toHaveLength(count);
});

/** kernel/api-conventions#Parameter of two kinds */
test.each([
  ["item", 1],
  ["item_key", 0],
])(
  "an item's key named {%s} beside its identifier {item} breaks the rule %i times",
  (key, count) => {
    const parameter = (name: string, schema: object) => ({
      get: { parameters: [{ name, in: "path", schema }] },
    });
    const description = JSON.stringify({
      paths: {
        "/v1/items/{item}": parameter("item", {
          $ref: "#/components/schemas/ItemId",
        }),
        [`/v1/attempts/{attempt}/items/{${key}}/responses`]: parameter(key, {
          type: "string",
        }),
      },
    });
    expect(parameterNameFindings("a.json", description)).toHaveLength(count);
  },
);

/** kernel/api-conventions#Location of a started attempt */
test.each([
  [{}, 1],
  [{ Location: {} }, 0],
])("a 201 with the headers %j lacks a Location %i times", (headers, count) => {
  const description = JSON.stringify({
    paths: {
      "/v1/groups": { post: { responses: { "201": { headers } } } },
      "/v1/groups/{group}": { get: {} },
    },
  });
  expect(locationFindings("a.json", description)).toHaveLength(count);
});

/** platform/api-conventions#Change without a tag */
test.each([
  [true, ["412", "428"], { ETag: {} }, 0],
  [false, ["412", "428"], { ETag: {} }, 1],
  [true, ["412"], { ETag: {} }, 1],
  [true, ["412", "428"], {}, 2],
])(
  "a PATCH whose If-Match is required %s, answering %j, with the headers %j breaks %i rules",
  (required, statuses, headers, count) => {
    const answers = Object.fromEntries(
      [...statuses, "200"].map((status) => [
        status,
        status === "200" ? { headers } : {},
      ]),
    );
    const description = JSON.stringify({
      paths: {
        "/v1/me": {
          get: { responses: { "200": { headers } } },
          patch: {
            parameters: [{ name: "If-Match", in: "header", required }],
            responses: answers,
          },
        },
      },
    });
    expect(conditionalChangeFindings("a.json", description)).toHaveLength(
      count,
    );
  },
);

test.each([
  ["", undefined, 0],
  ["null\n", undefined, 1],
  ["null\n", { language: "json", text: '{ "state": "closed" }\n' }, 1],
  [
    '{"id":"ent_01mabnsrepe5faykcbnn3h8anx","entry_number":7,"at":"2026-12-21T06:49:37Z"}\n',
    {
      language: "json",
      text: '{ "id": "ent_01m9x6ggw8ery8v38can10tgrf", "entry_number": 731604, "at": "2027-01-11T08:00:00Z" }\n',
    },
    0,
  ],
  ["a,1\r\nb,2\r\n", { language: "csv", text: "a,1\nb,3\n" }, 1],
  [
    '{"markup":"<qti-assessment-item identifier=\\"I1\\"/>"}\n',
    { language: "json", text: '{ "markup": "<qti-assessment-item ...>" }\n' },
    0,
  ],
  [
    '{"markup":"<qti-assessment-stimulus/>"}\n',
    { language: "json", text: '{ "markup": "<qti-assessment-item ...>" }\n' },
    1,
  ],
])(
  "a guide's step that prints %j where its page shows %j differs %i times",
  (printed, shown, count) => {
    const step = { place: "a.md:1", commands: "", ...(shown && { shown }) };
    expect(differenceOf(step, printed)).toHaveLength(count);
  },
);

test("a guide's files are in the run's directory, also where that begins as their names do", () => {
  const steps = [
    { place: "a.md:1", commands: "cat /tmp/provatia-planets.zip\n" },
  ];
  expect(scriptOf(steps, "/tmp/provatia-guide-1")).toContain(
    "{\ncat /tmp/provatia-guide-1/planets.zip\n} >/tmp/provatia-guide-1/outputs/0",
  );
});

test.each(["editor", "late-parts"])(
  "a chunk's text stays the same when the file %s it names changes",
  (name) => {
    const text = (hash: string) =>
      withSettledNames(`import("./${name}-${hash}.js")`, {
        // Vite's manifest lists no file of late parts.
        "src/editor.ts": { file: `assets/editor-${hash}.js` },
      });
    expect(text("C3qXbHGz")).toBe(text("Bc9GmPc_"));
    expect(text("C3qXbHGz").replace(/[\w-]{8}\.js/, "")).toBe(
      `import("./${name}-")`,
    );
  },
);

test("a bill of materials names each crate once, and no path", () => {
  const tree = [
    "provatia-a v0.0.0 (/home/someone/provatia-a)|AGPL-3.0-only",
    "provatia-b v0.0.0 (/home/someone/provatia-b)|Apache-2.0",
    "memchr v2.8.3|Unlicense/MIT",
    "memchr v2.8.3|Unlicense/MIT",
    "",
  ].join("\n");
  expect(billOfMaterials("provatia-a", "0.0.0", tree)).toMatchObject({
    components: [
      {
        name: "memchr",
        version: "2.8.3",
        purl: "pkg:cargo/memchr@2.8.3",
        licenses: [{ expression: "Unlicense OR MIT" }],
      },
      { name: "provatia-b", licenses: [{ expression: "Apache-2.0" }] },
    ],
  });
  expect(
    JSON.stringify(billOfMaterials("provatia-a", "0.0.0", tree)),
  ).not.toContain("/home");
});

test("a check of no file, or of a bundle without an entry, fails", () => {
  expect(() => trackedFiles(/^nowhere\//)).toThrow("no tracked file");
  expect(() => initialChunks({ "a.ts": { file: "a.js" } })).toThrow("no entry");
});

test.each([
  ["#[derive(Debug, Clone)]", "pub id_token: Option<String>", ["a.rs:4"]],
  ["#[derive(Clone)]", "pub id_token: Option<String>", []],
  ["#[derive(Debug)]", "password: Password", []],
  ["#[derive(Debug)]", "secret_digest: Vec<u8>", []],
])("a type with %s that holds %s is found at %j", (derive, field, places) => {
  const text = `${derive}\npub struct Answer {\n    /// What it holds.\n    ${field},\n}\n`;
  expect(
    secretFindings({ path: "a.rs", text }).map(({ place }) => place),
  ).toEqual(places);
});
