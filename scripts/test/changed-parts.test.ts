import { dirname } from "node:path";

import { expect, test } from "vitest";

import {
  changedParts,
  NAMED_PATHS,
  readSuites,
  shared,
} from "../changed-parts.ts";
import { trackedFiles, trackedPaths } from "../lib/workspace.ts";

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
  kernel: ["filesystem", "s3"],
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
  [["docs/glossary.md", "openspec/specs/kernel/access/spec.md"], {}],
  [["scripts/check-pins.ts"], { code: true }],
  [["docs/player.md"], { suites: ["packages/player"] }],
  [["crates/provatia-api/README.md"], { crates: ["crates/provatia-api"] }],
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
      kernel: ["filesystem"],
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
      packages: ["packages/player-components"],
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
      packages: ["packages/player-components"],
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

test.each([
  "content/adaptive/test.xml",
  "tools/provatia-test-cat-engine/src/engine.rs",
])("a change to %s needs every suite that takes it", (path) => {
  expect(changed(path)).toMatchObject({
    suites: expect.arrayContaining([
      "scripts/test-kernel-api-guide.ts",
      "packages/player",
    ]) as unknown,
  });
});

test("the platform's guide is run again for a change of what gives its administrator and codes", () => {
  expect(changed("tools/platform-testing/src/authenticator.ts")).toMatchObject({
    suites: expect.arrayContaining([
      "scripts/test-platform-api-guide.ts",
    ]) as unknown,
  });
});

test("a plugin of the bundles' builds needs what the player does, and no kernel test", () => {
  const needed = changed("scripts/bundles/late-parts.ts");
  expect(needed).toEqual(changed("packages/player/src/index.ts"));
  expect(needed).not.toHaveProperty("kernel");
});

/** What the suites are of, as the repository holds them. */
test("scripts/test-with-kernel.sh lists every suite against a kernel", () => {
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
});

test("every path that decides what CI runs is one of the repository", () => {
  const paths = trackedPaths().map((path) => `${path}/`);
  expect(
    NAMED_PATHS.filter(
      (name) => !paths.some((path) => path.startsWith(`${name}/`)),
    ),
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
