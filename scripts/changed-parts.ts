/**
 * Prints what of CI a change can alter, as the outputs of the job `changes`
 * of .github/workflows/ci.yml, from the paths of the files changed on standard
 * input. A path that nothing here names, and no path at all, alter everything.
 *
 * Usage: `git diff --name-only --no-renames <base> | node scripts/changed-parts.ts`
 */
import { readFileSync } from "node:fs";
import { basename, dirname, join, relative } from "node:path";

import {
  outputOf,
  read,
  repositoryFiles,
  repositoryPaths,
  ROOT,
} from "./lib/workspace.ts";

const KERNEL = "crates/provatia-kernel";
const LTI_TOOL = "crates/provatia-lti-tool";
const PLATFORM = "crates/provatia-platform";
const CONFORMANCE = "tools/provatia-conformance";
const ADAPTER = "tools/provatia-runtime-adapter";
const PROGRAMMES = "tools/provatia-programmes";
const CAT_ENGINE = "tools/provatia-test-cat-engine";
const COMPONENTS = "packages/player-components";
const INTERFACES = ["packages/staff-interface", "packages/candidate-interface"];
const END_TO_END = "tools/end-to-end";

/** What only documents hold, which the checks alone read. */
const DOCUMENT = /^openspec\/|\.md$/;

/** What the checks alone read, and the release build, which nothing of CI runs. */
const CHECKED = [
  /^(\.gitignore|\.gitleaks\.toml|\.prettierignore|deny\.toml)$/,
  /^(eslint|vitest)\.config\.[jt]s$/,
  /^\.github\/(dependabot|workflows\/dependencies)\.yml$/,
  /^performance\//,
  /^scripts\/(build-release|changed-parts|check|compose\.yaml$|test\/)/,
  /^(conformance|content)\/(generate-|test\/)/,
];

/** What other code reads by its name, and nothing else does. */
const READ =
  /^(conformance|content|docs|programmes)\/|^scripts\/(bundles|lib)\/.*\.ts$/;

/**
 * The name of a file or a directory from where the code that has it stands.
 * `../` alone names none: it is what code takes from the front of a name.
 */
const RELATIVE_NAME = /["'\s](\.\.?\/[^"'?*$\s]+)(?=["'?*\s])/g;

/**
 * The name in the text of code of a file which it reads beside code, or of a
 * directory whose files are all read.
 */
const NAME_OF_DATA =
  /(?:[^=]["}](?=\w+\/)|["}`]\/?(?:\.\.\/)+)((?:conformance\/|(?:content|docs|programmes)(?![\w.-]))[^"`$*{}\\?#]*)/g;

/** What of these the program of a crate reads as it is checked alone. */
const CHECKED_DATA = /^conformance\/|\.md$/;

/** What of the testing programmes the check of their tool reads alone. */
const CHECKED_SHEETS = /^programmes\/(\w+|[\w-]+\/journey)\.json$/;

/** What tests the gallery of any package, and the configuration of each. */
const GALLERY = /^scripts\/(gallery-image\/|test-gallery\.sh$)/;
const GALLERIES = repositoryPaths().filter((path) =>
  /\/test\/(gallery|pictures)\/playwright\.config\.ts$/.test(path),
);

/** The tests of a crate or package: those of a gallery, a suite, or neither. */
const EVERY_TEST = ["units", "galleries", "suites"] as const;
type Tests = (typeof EVERY_TEST)[number];

/** The tests that a file is of alone; the first pattern that matches holds. */
const TESTS: readonly (readonly [RegExp, readonly Tests[]])[] = [
  [/\/tests\/against_kernel\/|\/test\/kernel\//, ["suites"]],
  [/\/(test\/(gallery|pictures)|\.storybook)\//, ["galleries"]],
  [/\.spec\.ts$|\/playwright\.config\.ts$/, ["suites"]],
  // The `doc/` of a crate is what the examples in its documentation read.
  [/\.test\.tsx?$|^(crates|tools)\/[^/]+\/(doc|tests)\//, ["units"]],
  [/^packages\/[^/]+\/gallery\//, ["units", "galleries"]],
  [/\/vitest\.config\.ts$/, ["units", "suites"]],
  // What tests share is of those that read it.
  [/^(packages|tools)\/[^/]+\/test\/|^tools\/end-to-end\/steps\//, []],
];

/** What a crate or package takes from another that its manifest leaves out. */
const NEEDS: Readonly<Record<string, readonly string[]>> = {
  // The stylesheets of its pages.
  [LTI_TOOL]: ["packages/tokens"],
};

/** What a suite runs whose candidates sit an examination. */
const EXAMINATION = [END_TO_END, PLATFORM, PROGRAMMES, ...INTERFACES];

/**
 * What a suite runs or reads beside the kernel, the CAT engine, and the
 * package or crate it is of.
 */
const SUITE_NEEDS: Readonly<Record<string, readonly string[]>> = {
  "scripts/test-kernel-api-guide.ts": [],
  "scripts/test-platform-api-guide.ts": [
    PLATFORM,
    PROGRAMMES,
    "tools/platform-testing",
    "scripts/lib/authenticator-code.ts",
  ],
  "packages/staff-interface": [PLATFORM],
  "packages/candidate-interface": [PLATFORM],
  "tools/end-to-end/launch": [
    END_TO_END,
    LTI_TOOL,
    "tools/provatia-test-learning-platform",
  ],
  "tools/end-to-end/attempts": [END_TO_END],
  "tools/end-to-end/examination": EXAMINATION,
  "tools/end-to-end/simulations": [...EXAMINATION, ADAPTER],
  // Its configuration and its setup are those of the simulations.
  "tools/end-to-end/access": [...EXAMINATION, "tools/end-to-end/simulations"],
};

/**
 * What an installation from the release images takes, the guides whose commands
 * its test gives included.
 */
const INSTALLATION = [
  KERNEL,
  LTI_TOOL,
  PLATFORM,
  "packages/player",
  ...INTERFACES,
  "tools/provatia-test-learning-platform",
  "tools/browser-testing",
  "tools/platform-testing",
  "Dockerfile",
  "Dockerfile.dockerignore",
  "docs/installing.md",
  "docs/lti-tool.md",
  "docs/operating.md",
  "installation",
  "scripts/crate-notices.sh",
];

/** What the local start takes. */
const LOCAL_START = [
  KERNEL,
  PLATFORM,
  "packages/player",
  ...INTERFACES,
  END_TO_END,
  "tools/end-to-end/local-start",
  "scripts/serve-local.sh",
  "scripts/test-local-start.sh",
];

/** The paths that the tables above name. */
export const NAMED_PATHS = [
  INSTALLATION,
  LOCAL_START,
  ...Object.entries(NEEDS),
  ...Object.entries(SUITE_NEEDS),
].flat(2);

/** The minutes of suites that one machine takes, beside what prepares it. */
const MACHINE_MINUTES = 12;

/** What each crate, npm package, and other path of the tables above needs. */
type Needs = ReadonlyMap<string, readonly string[]>;

/** What each needs to be built, and what its tests need beside that. */
interface Graph {
  readonly programs: Needs;
  readonly tests: Needs;
}

interface Metadata {
  readonly packages: readonly {
    readonly manifest_path: string;
    readonly dependencies: readonly {
      readonly path?: string;
      readonly kind: "dev" | "build" | null;
    }[];
  }[];
}

interface Manifest {
  readonly name: string;
  readonly scripts?: Readonly<Record<string, string>>;
  readonly dependencies?: Readonly<Record<string, string>>;
  readonly devDependencies?: Readonly<Record<string, string>>;
}

interface Suite {
  readonly name: string;
  readonly minutes: number;
}

/** What each crate depends on in the workspace, all by their directories. */
function readCrates(): Graph {
  const { packages } = JSON.parse(
    outputOf("cargo", ["metadata", "--no-deps", "--format-version", "1"]),
  ) as Metadata;
  const needs = (ofTests: boolean) =>
    new Map(
      packages.map(({ manifest_path, dependencies }) => [
        relative(ROOT, dirname(manifest_path)),
        dependencies.flatMap(({ path, kind }) =>
          path === undefined || (kind === "dev") !== ofTests
            ? []
            : [relative(ROOT, path)],
        ),
      ]),
    );
  return { programs: needs(false), tests: needs(true) };
}
const CRATES = readCrates();

/** The manifest of each npm package, by its directory. */
const MANIFESTS = new Map(
  repositoryFiles(/^(packages|tools)\/[^/]+\/package\.json$/).map(
    ({ path, text }) => [dirname(path), JSON.parse(text) as Manifest],
  ),
);

/** The suites against a kernel, as scripts/test-with-kernel.sh lists them. */
export function readSuites(): Suite[] {
  const [, list = ""] =
    /^SUITES="\n(.*?)^"$/ms.exec(read("scripts/test-with-kernel.sh")) ?? [];
  return [...list.matchAll(/^(\S+) (\d+)$/gm)].map(
    ([, name = "", minutes]) => ({ name, minutes: Number(minutes) }),
  );
}

/** The crates, the packages, and what the tables above name, with their needs. */
function readGraph(): Graph {
  const directories = new Map(
    [...MANIFESTS].map(([directory, { name }]) => [name, directory]),
  );
  const programs = new Map<string, readonly string[]>([
    ...NAMED_PATHS.map((name) => [name, []] as const),
    ...CRATES.programs,
  ]);
  const tests = new Map(CRATES.tests);
  for (const [directory, { dependencies, devDependencies }] of MANIFESTS) {
    const inWorkspace = (named: Manifest["dependencies"] = {}) =>
      Object.keys(named).flatMap((name) => directories.get(name) ?? []);
    // The code of a package of tools/ is of tests itself.
    const isOfTests = directory.startsWith("tools/");
    programs.set(
      directory,
      inWorkspace({ ...dependencies, ...(isOfTests && devDependencies) }),
    );
    tests.set(directory, inWorkspace(devDependencies));
  }
  for (const [name, needs] of Object.entries(NEEDS)) {
    programs.set(name, [...(programs.get(name) ?? []), ...needs]);
  }
  return { programs, tests };
}
const GRAPH = readGraph();

/** What holds a file changed, and the tests that it is of alone, if any. */
interface Change {
  readonly holder: string;
  readonly of?: readonly Tests[] | undefined;
}

/**
 * Each name in the text of code of a file, or of a directory by its slash, from
 * the repository's root, with the code that has it.
 */
const NAMES = repositoryFiles(
  /^(crates|installation|packages|scripts|tools)\/.*\.(json|rs|tsx?)$/,
).flatMap(({ path: reader, text }) =>
  [
    ...Array.from(text.matchAll(RELATIVE_NAME), ([, name = ""]) =>
      // A module of Rust in files of its own is named by the first of them.
      join(dirname(reader), name).replace(/\/mod\.rs$/, "/"),
    ).filter((name) => /\/$|\/.*\.\w+$/.test(name)),
    ...Array.from(text.matchAll(NAME_OF_DATA), ([, name = ""]) => name),
  ].map((name) => ({ reader, name })),
);

/**
 * The files whose text names the file at `path`, or a directory that holds it:
 * who names a directory reads its data, and no document beside them.
 */
function readersOf(path: string): string[] {
  const isNamed = /^(?!docs\/).*\.md$/.test(path)
    ? (name: string) => name === path
    : (name: string) => path.startsWith(name);
  return NAMES.flatMap(({ reader, name }) => (isNamed(name) ? [reader] : []));
}

/** What a change of the files at `paths` alters, by itself and by what reads it. */
function changesOf(paths: readonly string[]): Change[] {
  const holders = [...GRAPH.programs.keys()].toSorted(
    (one, other) => other.length - one.length,
  );
  const holderOf = (path: string) =>
    holders.find((holder) => `${path}/`.startsWith(`${holder}/`)) ?? "";
  const changes: Change[] = [];
  const files = new Set(paths);
  for (const path of files) {
    if (CHECKED.some((pattern) => pattern.test(path))) {
      continue;
    }
    if (CHECKED_SHEETS.test(path)) {
      changes.push({ holder: PROGRAMMES, of: ["units"] });
      continue;
    }
    const readers = GALLERY.test(path) ? GALLERIES : readersOf(path);
    for (const reader of readers) {
      if (CHECKED_DATA.test(path) && reader.includes("/src/")) {
        changes.push({ holder: holderOf(reader), of: ["units"] });
      } else {
        files.add(reader);
      }
    }
    const holder = holderOf(path);
    const isOfReaders =
      GALLERY.test(path) ||
      (READ.test(path) && holder === "" && readers.length > 0) ||
      (DOCUMENT.test(path) && path !== holder);
    if (!isOfReaders) {
      const [, of] = TESTS.find(([pattern]) => pattern.test(path)) ?? [];
      const isOfAnyTest = of?.length === 0 && readers.length === 0;
      for (const name of holder === "" ? holders : [holder]) {
        changes.push({ holder: name, of: isOfAnyTest ? EVERY_TEST : of });
      }
    }
  }
  return changes;
}

/**
 * What the `changes` alter for `tests`, or for the programs when it is not
 * given: what holds each and, unless it is of tests alone, whatever needs that.
 */
function altered(changes: readonly Change[], tests?: Tests): Set<string> {
  const found = new Set(
    changes.flatMap(({ holder, of }) => (of === undefined ? [holder] : [])),
  );
  const needing = (names: ReadonlySet<string>, needs: Needs) =>
    [...needs].flatMap(([other, of]) =>
      of.some((name) => names.has(name)) ? [other] : [],
    );
  for (let count = 0; count < found.size;) {
    count = found.size;
    needing(found, GRAPH.programs).forEach((name) => found.add(name));
  }
  if (tests === undefined) {
    return found;
  }
  return new Set([
    ...found,
    ...needing(found, GRAPH.tests),
    ...changes.flatMap(({ holder, of }) => (of?.includes(tests) ? holder : [])),
  ]);
}

/**
 * The names of `suites` for each machine, of as few as they need: the longest
 * first, each for the machine that has the least.
 */
export function shared(suites: readonly Suite[]): string[] {
  const total = suites.reduce((sum, { minutes }) => sum + minutes, 0);
  const machines = Array.from(
    { length: Math.ceil(total / MACHINE_MINUTES) },
    () => ({ names: [] as string[], minutes: 0 }),
  );
  for (const { name, minutes } of suites.toSorted(
    (one, other) => other.minutes - one.minutes,
  )) {
    const least = machines.reduce((least, machine) =>
      machine.minutes < least.minutes ? machine : least,
    );
    least.names.push(name);
    least.minutes += minutes;
  }
  return machines.map(({ names }) => names.join(" "));
}

/** What of each part of CI a change of `paths` alters. */
export function changedParts(paths: readonly string[]) {
  // An empty path is one that nothing holds.
  const changes = changesOf(paths.length === 0 ? [""] : paths);
  const programs = altered(changes);
  const units = altered(changes, "units");
  if (units.has(ADAPTER) || units.has(CONFORMANCE)) {
    units.add(ADAPTER).add(CONFORMANCE);
  }
  if (programs.has(CONFORMANCE)) {
    // It writes the report of the components' verdicts too.
    units.add(COMPONENTS);
  }
  const galleries = altered(changes, "galleries");
  const ofSuites = altered(changes, "suites");
  const withScript = (names: ReadonlySet<string>, script: string) =>
    [...MANIFESTS]
      .filter(([name, { scripts }]) => names.has(name) && scripts?.[script])
      .map(([name]) => name);
  const isAltered = (needs: readonly string[]) =>
    needs.some((need) => programs.has(need));
  return {
    code: paths.length === 0 || paths.some((path) => !DOCUMENT.test(path)),
    crates: [...CRATES.programs.keys()].filter(
      (name) => name !== KERNEL && units.has(name),
    ),
    kernel: units.has(KERNEL),
    packages: withScript(units, "test"),
    galleries: [...MANIFESTS.keys()].filter(
      (name) =>
        galleries.has(name) &&
        GALLERIES.some((path) => path.startsWith(`${name}/`)),
    ),
    suites: readSuites().filter(
      ({ name }) =>
        ofSuites.has(name) ||
        isAltered([KERNEL, CAT_ENGINE, ...(SUITE_NEEDS[name] ?? [])]),
    ),
    installation: isAltered(INSTALLATION),
    start:
      ofSuites.has("tools/end-to-end/local-start") || isAltered(LOCAL_START),
  };
}

if (import.meta.main) {
  const paths = readFileSync(0, "utf8").split("\n").filter(Boolean);
  const parts = changedParts(paths);
  const outputs = {
    ...parts,
    crates: parts.crates.map((name) => `--package ${basename(name)}`).join(" "),
    packages: parts.packages.map((name) => `--filter ./${name}`).join(" "),
    galleries: JSON.stringify(parts.galleries),
    suites: JSON.stringify(shared(parts.suites)),
  };
  for (const [name, value] of Object.entries(outputs)) {
    console.log(`${name}=${String(value)}`);
  }
}
