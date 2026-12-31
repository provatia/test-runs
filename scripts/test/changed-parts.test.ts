import { execFileSync } from "node:child_process";
import { dirname } from "node:path";

import { expect, test } from "vitest";

import {
  read,
  repositoryFiles,
  repositoryPaths,
  ROOT,
} from "../lib/workspace.ts";

/** The parts of CI that a change of the files at `paths` alters. */
function altered(...paths: string[]): string[] {
  const printed = execFileSync("scripts/changed-parts.sh", {
    cwd: ROOT,
    input: paths.map((path) => `${path}\n`).join(""),
    encoding: "utf8",
  });
  return Array.from(
    printed.matchAll(/^(\w+)=true$/gm),
    ([, part = ""]) => part,
  );
}

const EVERY_PART = ["code", "crates", "packages"];

test.each([
  ["docs/glossary.md", []],
  ["openspec/specs/qti/grouping/spec.md", []],
  ["packages/player/README.md", []],
  // The commands of a guide run, and tests read the other two.
  ["docs/installing.md", EVERY_PART],
  ["openspec/specs/platform/access/spec.md", EVERY_PART],
  ["crates/provatia-lti/README.md", ["code", "crates"]],
  ["crates/provatia-kernel/src/lib.rs", ["code", "crates"]],
  ["packages/player/src/index.ts", ["code", "packages"]],
  ["tools/end-to-end/steps/staff.ts", ["code", "packages"]],
  // The player's conformance report, and the pages of the assessment platform.
  ["crates/provatia-qti/src/lib.rs", EVERY_PART],
  ["packages/tokens/src/parts/button.css", EVERY_PART],
  ["Cargo.lock", EVERY_PART],
  [".github/workflows/ci.yml", EVERY_PART],
  ["a-file-nobody-knows", EVERY_PART],
])("a change of %s alters %j", (path, parts) => {
  expect(altered(path)).toEqual(parts);
  expect(altered("docs/glossary.md", path)).toEqual(parts);
});

test("changes of a crate and of an npm package alter both, and an unknown change everything", () => {
  expect(
    altered("crates/provatia-lti/src/lib.rs", "packages/player/src/index.ts"),
  ).toEqual(EVERY_PART);
  expect(altered()).toEqual(EVERY_PART);
});

test("CI runs every suite against a kernel, on one machine each", () => {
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
  const shares = JSON.parse(
    execFileSync("scripts/test-with-kernel.sh", ["--shares"], {
      cwd: ROOT,
      encoding: "utf8",
    }),
  ) as string[];
  const cut = "tools/end-to-end/simulations";
  const cutByNumber = "packages/staff-interface";
  const suites = shares.flatMap((share) => share.split(" "));
  expect(
    [
      ...suites.filter(
        (suite) => !/^[^/]+\/[^/]+\/(simulations\/|\d)/.test(suite),
      ),
      cut,
      cutByNumber,
    ].toSorted(),
  ).toEqual([...packages, ...others].toSorted());
  const cuts = suites.filter((suite) => suite.startsWith(`${cutByNumber}/`));
  expect(cuts.toSorted()).toEqual(
    cuts.map((_, at) => `${cutByNumber}/${at + 1}-of-${cuts.length}`),
  );
  const programmes = repositoryPaths().flatMap(
    (path) =>
      /^.*\/simulations\/programmes\/(.*)\.spec\.ts$/.exec(path)?.[1] ?? [],
  );
  expect(
    suites
      .filter((suite) => suite.startsWith(`${cut}/`))
      .flatMap((suite) => suite.slice(cut.length + 1).split(","))
      .toSorted(),
  ).toEqual(programmes.toSorted());
});

test("CI tests the gallery of every package that has one", () => {
  const galleries = repositoryPaths().flatMap(
    (path) =>
      /^(.*)\/test\/(?:gallery|pictures)\/playwright\.config\.ts$/.exec(
        path,
      )?.[1] ?? [],
  );
  const [, tested = ""] =
    /^ {8}package:\n((?: {10}- .*\n)+)/m.exec(
      read(".github/workflows/ci.yml"),
    ) ?? [];
  expect(Array.from(tested.matchAll(/- (.*)/g), ([, name]) => name)).toEqual(
    [...new Set(galleries)].toSorted(),
  );
});
