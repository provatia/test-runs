import { dirname } from "node:path";

import { expect, test } from "vitest";

import {
  changedParts,
  NAMED_PATHS,
  readSuites,
  shared,
} from "../changed-parts.ts";
import { read, repositoryFiles, repositoryPaths } from "../lib/workspace.ts";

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
const EVERY_GALLERY = [
  "packages/candidate-interface",
  "packages/player-components",
  "packages/staff-interface",
];
const EVERYTHING = {
  code: true,
  crates: expect.arrayContaining([
    "crates/provatia-api",
    "tools/provatia-programmes",
  ]) as unknown,
  kernel: true,
  packages: expect.arrayContaining(["packages/tokens"]) as unknown,
  galleries: EVERY_GALLERY,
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
  "tools/end-to-end/access",
];

test.each([
  [[], EVERYTHING],
  [["Cargo.lock"], EVERYTHING],
  [["scripts/lib/a-file-nothing-names.ts"], EVERYTHING],
  [["docs/glossary.md", "openspec/specs/kernel/access/spec.md"], {}],
  [["scripts/check-pins.ts", "eslint.config.js"], { code: true }],
  [["docs/player.md"], { suites: ["packages/player"] }],
  [["docs/installing.md"], { installation: true }],
  // Its examples are tests of the crate, which includes it.
  [["crates/provatia-api/README.md"], { crates: ["crates/provatia-api"] }],
  [
    [
      "crates/provatia-kernel/README.md",
      "crates/provatia-kernel/migrations/README.md",
      "tools/provatia-programmes/README.md",
    ],
    {},
  ],
  [["programmes/README.md"], {}],
  [
    ["programmes/coverage-matrix.md"],
    { crates: ["tools/provatia-programmes"] },
  ],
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
        "crates/provatia-authoring",
        "crates/provatia-qti",
        "crates/provatia-qti-runtime",
        "tools/provatia-runtime-adapter",
        "crates/provatia-qti-package",
        "crates/provatia-platform",
        "tools/provatia-conformance",
        "tools/provatia-programmes",
      ],
      kernel: true,
      packages: ["packages/player-components"],
      suites: EVERY_SUITE,
      installation: true,
      start: true,
    },
  ],
  [
    ["tools/provatia-runtime-adapter/src/session.rs"],
    {
      code: true,
      crates: [
        "crates/provatia-qti-runtime",
        "tools/provatia-runtime-adapter",
        "tools/provatia-conformance",
        "tools/provatia-programmes",
      ],
      suites: ["tools/end-to-end/simulations"],
    },
  ],
  [
    ["conformance/fixtures/runtime/time-limits/section-maximum/fixture.json"],
    {
      code: true,
      crates: [
        "crates/provatia-qti",
        "crates/provatia-qti-runtime",
        "tools/provatia-runtime-adapter",
        "tools/provatia-conformance",
      ],
    },
  ],
  [
    ["crates/provatia-qti-runtime/doc/scored_planets.rs"],
    { code: true, crates: ["crates/provatia-qti-runtime"] },
  ],
  [
    ["crates/provatia-kernel/tests/kernel/events.rs"],
    { code: true, kernel: true },
  ],
  [
    ["crates/provatia-lti-tool/tests/against_kernel/main.rs"],
    { code: true, suites: ["crates/provatia-lti-tool"] },
  ],
  [
    ["tools/end-to-end/local-start/sample-attempt.spec.ts"],
    { code: true, start: true },
  ],
  [
    ["tools/media-testing/src/png.ts"],
    {
      code: true,
      packages: ["packages/attempt-controller", "packages/player-components"],
      galleries: ["packages/player-components"],
      suites: [
        "packages/attempt-controller",
        "packages/player-components",
        "packages/player",
      ],
    },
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
    ["packages/tokens/src/parts/button.css"],
    {
      code: true,
      crates: ["crates/provatia-lti-tool", "tools/provatia-lti-tool-testing"],
      packages: expect.arrayContaining(["packages/tokens"]) as unknown,
      galleries: EVERY_GALLERY,
      suites: expect.arrayContaining([
        ...OF_STAFF,
        "crates/provatia-lti-tool",
      ]) as unknown,
      installation: true,
      start: true,
    },
  ],
  [
    ["packages/staff-interface/test/a-file-nothing-names.ts"],
    {
      code: true,
      packages: ["packages/staff-interface"],
      galleries: ["packages/staff-interface"],
      suites: ["packages/staff-interface"],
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
    [
      "packages/staff-interface/test/gallery/stories.ts",
      "packages/staff-interface/.storybook/main.ts",
    ],
    { code: true, galleries: ["packages/staff-interface"] },
  ],
  [
    ["scripts/gallery-image/Dockerfile", "scripts/compose.yaml"],
    { code: true, galleries: EVERY_GALLERY },
  ],
  [
    [
      "packages/attempt-controller/test/environment.ts",
      "packages/attempt-controller/vitest.config.ts",
    ],
    {
      code: true,
      packages: ["packages/attempt-controller"],
      suites: ["packages/attempt-controller"],
    },
  ],
  [
    ["programmes/demands.json", "programmes/eps-topik/journey.json"],
    { code: true, crates: ["tools/provatia-programmes"] },
  ],
  [
    ["tools/provatia-programmes/tests/exit_status.rs"],
    { code: true, crates: ["tools/provatia-programmes"] },
  ],
  [
    ["programmes/eps-topik/format.json"],
    {
      code: true,
      crates: ["tools/provatia-programmes"],
      suites: [
        "scripts/test-platform-api-guide.ts",
        "tools/end-to-end/examination",
        "tools/end-to-end/simulations",
        "tools/end-to-end/access",
      ],
    },
  ],
  [["Dockerfile"], { code: true, installation: true }],
  [["installation/proxy/nginx.conf"], { code: true, installation: true }],
])("a change to %j needs %j", (paths, needed) => {
  expect(changed(...paths)).toEqual(needed);
});

test.each([
  ["docs/kernel-api/openapi.json", "packages/kernel-client"],
  ["docs/platform-api/openapi.json", "packages/platform-client"],
])("a change to %s needs %s, whose build reads it", (description, client) => {
  expect(changedParts([description]).packages).toContain(client);
});

test("a change of the content needs whatever serves a kernel", () => {
  expect(changed("content/planets/test.xml")).toMatchObject({
    kernel: true,
    suites: EVERY_SUITE,
    installation: true,
    start: true,
  });
});

test("a change of the CAT engine needs every suite", () => {
  expect(changed("tools/provatia-test-cat-engine/src/engine.rs")).toMatchObject(
    { suites: EVERY_SUITE },
  );
});

test("the platform's guide is run again for a change of what gives its administrator and codes", () => {
  expect(changed("tools/platform-testing/src/authenticator.ts")).toMatchObject({
    suites: expect.arrayContaining([
      "scripts/test-platform-api-guide.ts",
    ]) as unknown,
  });
});

test("a plugin of the bundles' builds needs each package that builds with it", () => {
  const interfaces = [
    "packages/candidate-interface",
    "packages/staff-interface",
  ];
  expect(changed("scripts/bundles/late-parts.ts")).toMatchObject({
    packages: interfaces,
    galleries: interfaces,
    suites: expect.arrayContaining(["packages/player"]) as unknown,
    installation: true,
  });
});

test("a change of the player needs the gallery that shows it", () => {
  expect(changed("packages/player/src/index.ts")).toMatchObject({
    galleries: EVERY_GALLERY,
  });
});

test("a change of a tool of tests needs no installation, though it holds the package tested", () => {
  const { packages, installation } = changedParts([
    "tools/player-testing/src/actions.ts",
  ]);
  expect(packages).toContain("packages/player-components");
  expect(installation).toBe(false);
});

/** What a file is of that others read by its name, from where they stand. */
test.each([
  [
    "packages/player-components/test/rendering/shown.ts",
    { packages: ["packages/player-components"] },
  ],
  [
    "packages/player-components/test/wcag.ts",
    {
      packages: ["packages/player-components"],
      galleries: ["packages/player-components"],
    },
  ],
  ["scripts/bundles/player-budget.ts", { suites: ["packages/player"] }],
  [
    "scripts/lib/guide.ts",
    {
      suites: [
        "scripts/test-kernel-api-guide.ts",
        "scripts/test-platform-api-guide.ts",
      ],
    },
  ],
  [
    "crates/provatia-platform/tests/instance/statements.rs",
    {
      crates: ["crates/provatia-platform"],
      suites: ["crates/provatia-platform"],
    },
  ],
])("a change to %s needs %j, which read it", (path, needed) => {
  expect(changed(path)).toEqual({ code: true, ...needed });
});

test("the workflow hands on and asks for each part, by its name", () => {
  const workflow = read(".github/workflows/ci.yml");
  const named = (pattern: RegExp) =>
    [
      ...new Set(Array.from(workflow.matchAll(pattern), ([, name]) => name)),
    ].toSorted();
  const parts = Object.keys(changedParts([])).toSorted();
  expect(named(/^ {6}(\w+): \$\{\{ steps\.\w+\.outputs\.\1 \}\}$/gm)).toEqual(
    parts,
  );
  expect(named(/\bneeds\.changes\.outputs\.([\w-]+)/g)).toEqual(parts);
});

/** What the suites are of, as the repository holds them. */
test("scripts/test-with-kernel.sh lists every suite against a kernel", () => {
  const packages = repositoryFiles(/^packages\/[^/]+\/package\.json$/)
    .filter(({ text }) => text.includes('"test-kernel":'))
    .map(({ path }) => dirname(path));
  const others = repositoryPaths().flatMap((path) => {
    const [, suite] =
      /^(crates\/[^/]+)\/tests\/against_kernel\/main\.rs$|^(tools\/end-to-end\/(?!local-start|screen-reader)[^/]+)\/playwright\.config\.ts$/
        .exec(path)
        ?.filter(Boolean) ?? [];
    return suite ?? (/^scripts\/test-.*-guide\.ts$/.test(path) ? path : []);
  });
  expect(EVERY_SUITE.toSorted()).toEqual([...packages, ...others].toSorted());
});

test("every path that decides what CI runs is one of the repository", () => {
  const paths = repositoryPaths().map((path) => `${path}/`);
  expect(
    NAMED_PATHS.filter(
      (name) => !paths.some((path) => path.startsWith(`${name}/`)),
    ),
  ).toEqual([]);
});

test("no format sheet refers to a journey, whose change starts no suite", () => {
  expect(
    repositoryFiles(/^programmes\/[^/]+\/format\.json$/)
      .filter(({ text }) => text.includes("journey.json"))
      .map(({ path }) => path),
  ).toEqual([]);
});

test("each suite is on one machine, and the longest has the least beside it", () => {
  const suites = [
    { name: "a", minutes: 2 },
    { name: "b", minutes: 12 },
    { name: "c", minutes: 6 },
    { name: "d", minutes: 4 },
  ];
  expect(shared(suites)).toEqual(["b", "c d a"]);
  expect(shared([])).toEqual([]);
});
