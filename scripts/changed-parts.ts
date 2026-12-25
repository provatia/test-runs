/**
 * Prints what of CI a change can alter, as the outputs of the job `changes`
 * of .github/workflows/ci.yml, from the paths of the files changed on standard
 * input. A path that nothing here names, and no path at all, alter everything.
 *
 * Usage: `git diff --name-only --no-renames <base> | node scripts/changed-parts.ts`
 */
import { readFileSync } from "node:fs";
import { basename, dirname, relative } from "node:path";

import { outputOf, read, ROOT, trackedFiles } from "./lib/workspace.ts";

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

/** Code that the checks alone read. */
const CHECKED =
  /^performance\/|^scripts\/(check|compose\.yaml$|test\/)|^(conformance|content)\/(generate-|test\/)/;

/** The files that code reads beside code, each by a name in its text. */
const DATA = /^(conformance|content|docs|programmes)\//;

/** A name of a file of `DATA`, or of a directory whose files are all read. */
const NAME_OF_DATA =
  /(?:[^=]["}](?=\w+\/)|["}`]\/?(?:\.\.\/)+)((?:conformance\/|(?:content|docs|programmes)(?![\w.-]))[^"`$*{}\\?#]*)/g;

/** What the program of a crate reads of `DATA` as it is checked alone. */
const CHECKED_DATA = /^conformance\/|\.md$/;

/** What tests the gallery of any package, and what each of these has. */
const GALLERY = /^scripts\/(gallery-image\/|test-gallery\.sh$)/;
const GALLERY_CONFIGURATION =
  /\/test\/(gallery|pictures)\/playwright\.config\.ts$/;

/** The tests of a crate or package: those of a gallery, a suite, or neither. */
type Tests = "units" | "galleries" | "suites";

/** The tests that a file is of alone; the first pattern that matches holds. */
const TESTS: readonly (readonly [RegExp, readonly Tests[]])[] = [
  [/\/tests\/against_kernel\/|\/test\/kernel\//, ["suites"]],
  [/\/(test\/(gallery|pictures)|\.storybook)\//, ["galleries"]],
  [/\.spec\.ts$/, ["suites"]],
  [/\.test\.tsx?$|^(crates|tools)\/[^/]+\/(tests\/|README\.md$)/, ["units"]],
  [/^packages\/[^/]+\/gallery\//, ["units", "galleries"]],
  [/^(packages|tools)\/[^/]+\/test\//, ["units", "galleries", "suites"]],
];

/** What a crate or package takes from another that its manifest leaves out. */
const NEEDS: Readonly<Record<string, readonly string[]>> = {
  // The stylesheets of its pages.
  [LTI_TOOL]: ["packages/tokens"],
  // The sheets it writes the reference simulations from.
  [PROGRAMMES]: ["programmes"],
  // The plugins of their builds.
  "packages/player": ["scripts/bundles"],
  "packages/staff-interface": ["scripts/bundles"],
  "packages/candidate-interface": ["scripts/bundles"],
};

/** What a suite runs whose candidates sit an examination. */
const EXAMINATION = [END_TO_END, PLATFORM, PROGRAMMES, ...INTERFACES];

/**
 * What a suite runs or reads beside the kernel, the CAT engine, and the
 * package or crate it is of.
 */
const SUITE_NEEDS: Readonly<Record<string, readonly string[]>> = {
  "scripts/test-kernel-api-guide.ts": ["content/adaptive", "content/planets"],
  "scripts/test-platform-api-guide.ts": [
    PLATFORM,
    PROGRAMMES,
    "tools/platform-testing",
    "content/examination",
    "content/planets",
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
  "content/planets",
  "Dockerfile",
  "Dockerfile.dockerignore",
  "docs/installing.md",
  "docs/operating.md",
  "installation",
];

/** What the local start takes. */
const LOCAL_START = [
  KERNEL,
  PLATFORM,
  "packages/player",
  ...INTERFACES,
  END_TO_END,
  "tools/end-to-end/local-start",
  "content/sample",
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

/** The manifest of each npm package, by its directory. */
function readManifests(): Map<string, Manifest> {
  return new Map(
    trackedFiles(/^(packages|tools)\/[^/]+\/package\.json$/).map(
      ({ path, text }) => [dirname(path), JSON.parse(text) as Manifest],
    ),
  );
}

/** The suites against a kernel, as scripts/test-with-kernel.sh lists them. */
export function readSuites(): Suite[] {
  const [, list = ""] =
    /^SUITES="\n(.*?)^"$/ms.exec(read("scripts/test-with-kernel.sh")) ?? [];
  return [...list.matchAll(/^(\S+) (\d+)$/gm)].map(
    ([, name = "", minutes]) => ({ name, minutes: Number(minutes) }),
  );
}

/** The crates, the packages, and what the tables above name, with their needs. */
function graphOf(
  crates: Graph,
  manifests: ReadonlyMap<string, Manifest>,
): Graph {
  const directories = new Map(
    [...manifests].map(([directory, { name }]) => [name, directory]),
  );
  const programs = new Map<string, readonly string[]>([
    ...NAMED_PATHS.map((name) => [name, []] as const),
    ...crates.programs,
  ]);
  const tests = new Map(crates.tests);
  for (const [directory, { dependencies, devDependencies }] of manifests) {
    const needs = Object.keys({ ...dependencies, ...devDependencies }).flatMap(
      (name) => directories.get(name) ?? [],
    );
    // No package holds a package of tools/ in what it builds.
    const ofTests = (need: string) =>
      directory.startsWith("packages/") && need.startsWith("tools/");
    programs.set(
      directory,
      needs.filter((need) => !ofTests(need)),
    );
    tests.set(directory, needs.filter(ofTests));
  }
  for (const [name, needs] of Object.entries(NEEDS)) {
    programs.set(name, [...(programs.get(name) ?? []), ...needs]);
  }
  return { programs, tests };
}

/** What holds a file changed, and the tests that it is of alone, if any. */
interface Change {
  readonly holder: string;
  readonly of?: readonly Tests[] | undefined;
}

/** Each name of data in the text of code, with the file that has it. */
const NAMES_OF_DATA = trackedFiles(
  /^(crates|packages|tools)\/.*\.(json|rs|tsx?)$|^scripts\/test-.*\.ts$/,
).flatMap(({ path, text }) =>
  [...text.matchAll(NAME_OF_DATA)].map(([, name = ""]) => ({ path, name })),
);

/** The changes that a change of the file at `path` counts as. */
function changesOf(path: string, graph: Graph): Change[] {
  const holders = [...graph.programs.keys()];
  const own = (path: string): Change[] => {
    const [, of] = TESTS.find(([pattern]) => pattern.test(path)) ?? [];
    return holders
      .filter((holder) => `${path}/`.startsWith(`${holder}/`))
      .toSorted((one, other) => other.length - one.length)
      .slice(0, 1)
      .map((holder) => ({ holder, of }));
  };
  if (GALLERY.test(path)) {
    return trackedFiles(GALLERY_CONFIGURATION).flatMap((file) =>
      own(file.path),
    );
  }
  const isDocument =
    DOCUMENT.test(path) &&
    // The examples in the README of a crate are tests of the crate.
    !/^(crates|tools)\//.test(path) &&
    !holders.includes(path);
  const changes = isDocument ? [] : own(path);
  if (DATA.test(path)) {
    // Who names a directory reads its data, and no document beside them.
    const isNamed = /^(?!docs\/).*\.md$/.test(path)
      ? (name: string) => name === path
      : (name: string) => path.startsWith(name);
    const readers = NAMES_OF_DATA.filter(({ name }) => isNamed(name));
    for (const reader of new Set(readers.map((reader) => reader.path))) {
      const ofChecks = CHECKED_DATA.test(path) && reader.includes("/src/");
      changes.push(
        ...own(reader).map(({ holder, of }) => ({
          holder,
          of: ofChecks ? (["units"] as const) : of,
        })),
      );
    }
  }
  return changes.length > 0 || isDocument || CHECKED.test(path)
    ? changes
    : holders.map((holder) => ({ holder }));
}

/**
 * What of `graph` the `changes` alter for `tests`, or for the programs when
 * it is not given: what holds each and, unless it is of tests alone, whatever
 * needs that.
 */
function altered(
  changes: readonly Change[],
  graph: Graph,
  tests?: Tests,
): Set<string> {
  const found = new Set(
    changes.flatMap(({ holder, of }) => (of === undefined ? [holder] : [])),
  );
  const needing = (names: ReadonlySet<string>, needs: Needs) =>
    [...needs].flatMap(([other, of]) =>
      of.some((name) => names.has(name)) ? [other] : [],
    );
  for (let count = 0; count < found.size;) {
    count = found.size;
    needing(found, graph.programs).forEach((name) => found.add(name));
  }
  if (tests === undefined) {
    return found;
  }
  return new Set([
    ...found,
    ...needing(found, graph.tests),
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
  const crates = readCrates();
  const manifests = readManifests();
  const graph = graphOf(crates, manifests);
  // An empty path is one that nothing holds.
  const changes = (paths.length === 0 ? [""] : paths).flatMap((path) =>
    changesOf(path, graph),
  );
  const units = altered(changes, graph, "units");
  if (units.has(ADAPTER) || units.has(CONFORMANCE)) {
    // The suite takes the verdicts of the adapter and of the components.
    units.add(ADAPTER).add(CONFORMANCE).add(COMPONENTS);
  }
  const galleries = altered(changes, graph, "galleries");
  const configurations = trackedFiles(GALLERY_CONFIGURATION);
  const ofSuites = altered(changes, graph, "suites");
  const programs = altered(changes, graph);
  const withScript = (names: ReadonlySet<string>, script: string) =>
    [...manifests]
      .filter(([name, { scripts }]) => names.has(name) && scripts?.[script])
      .map(([name]) => name);
  const isAltered = (needs: readonly string[]) =>
    needs.some((need) => programs.has(need));
  return {
    code: paths.length === 0 || paths.some((path) => !DOCUMENT.test(path)),
    crates: [...crates.programs.keys()].filter(
      (name) => name !== KERNEL && units.has(name),
    ),
    // Nothing but the kernel itself tells its object stores apart.
    kernel: units.has(KERNEL)
      ? changes.some(({ holder }) => holder === KERNEL)
        ? ["filesystem", "s3"]
        : ["filesystem"]
      : [],
    packages: withScript(units, "test"),
    galleries: [...manifests.keys()].filter(
      (name) =>
        galleries.has(name) &&
        configurations.some(({ path }) => path.startsWith(`${name}/`)),
    ),
    suites: readSuites().filter(
      ({ name }) =>
        ofSuites.has(name) ||
        isAltered([KERNEL, CAT_ENGINE, ...(SUITE_NEEDS[name] ?? [])]),
    ),
    installation: isAltered(INSTALLATION),
    start: isAltered(LOCAL_START),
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
    kernel: JSON.stringify(parts.kernel),
    suites: JSON.stringify(shared(parts.suites)),
  };
  for (const [name, value] of Object.entries(outputs)) {
    console.log(`${name}=${String(value)}`);
  }
}
