import { expect, test } from "vitest";

import { importFindings, versionFindings } from "../check-manifests.ts";

const ROOT = { path: "package.json", name: "provatia" };
const PLAYER = {
  path: "packages/player/package.json",
  name: "@provatia/player",
  dependencies: { "@provatia/tokens": "workspace:*" },
  devDependencies: { "@provatia/media-testing": "workspace:*" },
};

// The check reads this file too, so no case holds a name whole.
const code = (path: string, before: string, module: string) => ({
  path,
  text: `${before}"@provatia/${module}"`,
});

test.each([
  ["packages/player/src/a.ts", "import { a } from ", "tokens/parts"],
  ["packages/player/src/a.ts", "import ", "player"],
  ["packages/player/test/a.ts", "await import(", "media-testing/png"],
  ["packages/player/test/a.ts", 'run("--filter", ', "kernel-client"],
])("%s may hold %s%s", (path, before, module) => {
  expect(importFindings(code(path, before, module), [ROOT, PLAYER])).toEqual(
    [],
  );
});

test.each([
  [
    "packages/player/test/kernel/a.ts",
    "\nawait import(",
    "kernel-client",
    "packages/player/test/kernel/a.ts:2",
    "packages/player/package.json does not name @provatia/kernel-client among its dependencies or devDependencies",
  ],
  [
    "packages/player/src/a.css",
    "@import ",
    "media-testing/a.css",
    "packages/player/src/a.css:1",
    "packages/player/package.json does not name @provatia/media-testing among its dependencies",
  ],
  [
    "conformance/a.ts",
    "import ",
    "tokens",
    "conformance/a.ts:1",
    "package.json does not name @provatia/tokens among its dependencies or devDependencies",
  ],
])("%s may not hold %s%s", (path, before, module, place, message) => {
  expect(importFindings(code(path, before, module), [ROOT, PLAYER])).toEqual([
    { place, message },
  ]);
});

test("the catalog holds the versions that several manifests name, and no other", () => {
  expect(
    versionFindings([
      {
        ...ROOT,
        devDependencies: {
          "@provatia/tokens": "workspace:*",
          shared: "catalog:",
          apart: "1.0.0",
          own: "1.0.0",
        },
      },
      {
        ...PLAYER,
        dependencies: { shared: "catalog:", apart: "1.0.0", alone: "catalog:" },
        devDependencies: { "@provatia/tokens": "workspace:*" },
      },
    ]),
  ).toEqual([
    {
      place: "package.json",
      message:
        "another manifest names apart too, so its version belongs in the catalog",
    },
    {
      place: "packages/player/package.json",
      message:
        "another manifest names apart too, so its version belongs in the catalog",
    },
    {
      place: "packages/player/package.json",
      message: "no other manifest names alone, so its version belongs here",
    },
  ]);
});
