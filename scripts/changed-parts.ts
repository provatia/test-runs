/**
 * Prints what of CI a change can alter, as the outputs of the job `changes`
 * of .github/workflows/ci.yml, from the paths of the files changed on standard
 * input. A path that nothing here names, and no path at all, alter everything.
 *
 * Usage: `git diff --name-only --no-renames <base> | node scripts/changed-parts.ts`
 */
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { basename, dirname, relative } from "node:path";

import { outputOf, read, ROOT, trackedFiles } from "./lib/workspace.ts";

const KERNEL = "crates/provatia-kernel";
const LTI_TOOL = "crates/provatia-lti-tool";
const PLATFORM = "crates/provatia-platform";
const CONFORMANCE = "tools/provatia-conformance";
const PROGRAMMES = "tools/provatia-programmes";
const COMPONENTS = "packages/player-components";
const INTERFACES = ["packages/staff-interface", "packages/candidate-interface"];
const END_TO_END = "tools/end-to-end";

/** What only documents hold, which the checks alone read. */
const DOCUMENT = /^openspec\/|\.md$/;

/** Code that the checks alone read. */
const CHECKED = /^performance\/|^scripts\/(check|compose\.yaml$|test\/)/;

/** A document or a directory of them, which code names where it reads it. */
const READ = /^(docs\/[^/]+|(conformance|content|programmes)\/)/;

/** What tests the gallery of any package, and what each of these has. */
const GALLERY = /^scripts\/(gallery-image\/|test-gallery\.sh$)/;
const GALLERY_CONFIGURATION =
  /\/test\/(gallery|pictures)\/playwright\.config\.ts$/;

/** The tests of a crate or package: those of a gallery, a suite, or neither. */
type Tests = "units" | "galleries" | "suites";

/** The tests that a file is of alone; the first pattern that matches holds. */
const TESTS: readonly (readonly [RegExp, readonly Tests[]])[] = [
  [/\/tests\/against_kernel\/|\/test\/kernel\//, ["suites"]],
  [/\/test\/(gallery|pictures)\//, ["galleries"]],
  [/\.spec\.ts$/, ["suites"]],
  [/\.test\.tsx?$|^(crates|tools)\/[^/]+\/(tests\/|README\.md$)/, ["units"]],
  [/^packages\/[^/]+\/gallery\//, ["units", "galleries"]],
  [/^(packages|tools)\/[^/]+\/test\//, ["units", "galleries", "suites"]],
];

/** What a crate or package takes from another that its manifest leaves out. */
const NEEDS: Readonly<Record<string, readonly string[]>> = {
  // The stylesheets of its pages.
  [LTI_TOOL]: ["packages/tokens"],
  // The program whose report it compares.
  [CONFORMANCE]: ["tools/provatia-runtime-adapter"],
  // The plugins of their builds.
  "packages/player": ["scripts/bundles"],
  "packages/staff-interface": ["scripts/bundles"],
  "packages/candidate-interface": ["scripts/bundles"],
};

/** What serves the kernel of the suites of `PUBLIC_API`. */
const PUBLIC_API_KERNEL = [
  "installation/compose.yaml",
  "installation/test/compose.public-api.yaml",
  "installation/create-databases.sh",
  "scripts/test-public-api.sh",
];

/** What a suite runs beside the kernel and the package or crate it is of. */
const SUITE_NEEDS: Readonly<Record<string, readonly string[]>> = {
  [LTI_TOOL]: PUBLIC_API_KERNEL,
  [PLATFORM]: PUBLIC_API_KERNEL,
  "scripts/test-kernel-api-guide.ts": [],
  "scripts/test-platform-api-guide.ts": [
    PLATFORM,
    PROGRAMMES,
    "tools/platform-testing",
  ],
  "packages/staff-interface": [PLATFORM],
  "packages/candidate-interface": [PLATFORM],
  "tools/end-to-end/launch": [END_TO_END, LTI_TOOL],
  "tools/end-to-end/attempts": [END_TO_END],
  "tools/end-to-end/examination": [
    END_TO_END,
    PLATFORM,
    PROGRAMMES,
    ...INTERFACES,
  ],
  "tools/end-to-end/simulations": [
    END_TO_END,
    PLATFORM,
    PROGRAMMES,
    ...INTERFACES,
  ],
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
  "Dockerfile",
  "Dockerfile.dockerignore",
  "docs/installing.md",
  "docs/lti-tool.md",
  "docs/operating.md",
  "installation",
  "installation/compose.yaml",
  "installation/create-databases.sh",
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

/**
 * The suites of the services that reach the kernel through its public API
 * alone, which CI runs against a kernel whose database nothing else reaches.
 */
const PUBLIC_API = [LTI_TOOL, PLATFORM];

/** The paths that the tables above name. */
export const NAMED_PATHS = [
  INSTALLATION,
  LOCAL_START,
  ...Object.entries(NEEDS),
  ...Object.entries(SUITE_NEEDS),
].flat(2);

/** The minutes of suites that one machine takes, beside what prepares it. */
const MACHINE_MINUTES = 20;

/** What each crate, npm package, and other path of the tables above needs. */
type Graph = ReadonlyMap<string, readonly string[]>;

interface Metadata {
  readonly packages: readonly {
    readonly manifest_path: string;
    readonly dependencies: readonly { readonly path?: string }[];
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
function readCrates(): Map<string, string[]> {
  const { packages } = JSON.parse(
    outputOf("cargo", ["metadata", "--no-deps", "--format-version", "1"]),
  ) as Metadata;
  return new Map(
    packages.map(({ manifest_path, dependencies }) => [
      relative(ROOT, dirname(manifest_path)),
      dependencies.flatMap(({ path }) =>
        path === undefined ? [] : [relative(ROOT, path)],
      ),
    ]),
  );
}

/** The manifest of each npm package, by its directory. */
function readManifests(): Map<string, Manifest> {
  return new Map(
    trackedFiles(/^(packages|tools)\/[^/]+\/package\.json$/).map(
      ({ path, text }) => [dirname(path), JSON.parse(text) as Manifest],
    ),
  );
}

/** The suites against a kernel, as scripts/lib/suites.sh lists them. */
export function readSuites(): Suite[] {
  const [, list = ""] =
    /^SUITES="\n(.*?)^"$/ms.exec(read("scripts/lib/suites.sh")) ?? [];
  return [...list.matchAll(/^(\S+) (\d+)$/gm)].map(
    ([, name = "", minutes]) => ({ name, minutes: Number(minutes) }),
  );
}

function graphOf(
  crates: ReadonlyMap<string, readonly string[]>,
  manifests: ReadonlyMap<string, Manifest>,
): Graph {
  const directories = new Map(
    [...manifests].map(([directory, { name }]) => [name, directory]),
  );
  const graph = new Map(
    NAMED_PATHS.map((name) => [name, [] as readonly string[]]),
  );
  for (const [directory, { dependencies, devDependencies }] of manifests) {
    const names = Object.keys({ ...dependencies, ...devDependencies });
    graph.set(directory, [
      ...names.flatMap((name) => directories.get(name) ?? []),
      ...(NEEDS[directory] ?? []),
    ]);
  }
  for (const [directory, needs] of crates) {
    graph.set(directory, [...needs, ...(NEEDS[directory] ?? [])]);
  }
  return graph;
}

/**
 * The files whose change a change of `path` counts as: of a document, those
 * of the code that name it, or its directory, in a text; and of what tests the
 * galleries, the configurations of their tests.
 */
function altering(path: string): string[] {
  if (INSTALLATION.includes(path)) {
    return [path];
  }
  if (GALLERY.test(path)) {
    return trackedFiles(GALLERY_CONFIGURATION).map((file) => file.path);
  }
  const [place] = READ.exec(path) ?? [];
  if (place !== undefined) {
    const pattern = `["}][./]*${place}`;
    const places = ["crates", "packages", "tools", "scripts/test-*.ts"];
    return spawnSync("git", ["grep", "-lE", pattern, "--", ...places], {
      cwd: ROOT,
      encoding: "utf8",
    })
      .stdout.split("\n")
      .filter(Boolean);
  }
  // The examples in the README of a crate are tests of the crate.
  return CHECKED.test(path) ||
    (DOCUMENT.test(path) && !/^(crates|tools)\//.test(path))
    ? []
    : [path];
}

/** What holds a file changed, and the tests that it is of alone, if any. */
interface Change {
  readonly holder: string;
  readonly of?: readonly Tests[] | undefined;
}

/** The changes of the files at `paths`, or of everything if one is unknown. */
function changesOf(paths: readonly string[], graph: Graph): Change[] {
  const changes: Change[] = [];
  for (const path of paths) {
    const [holder] = [...graph.keys()]
      .filter((name) => `${path}/`.startsWith(`${name}/`))
      .toSorted((one, other) => other.length - one.length);
    if (holder === undefined) {
      return [...graph.keys()].map((name) => ({ holder: name }));
    }
    const [, of] = TESTS.find(([pattern]) => pattern.test(path)) ?? [];
    changes.push({ holder, of });
  }
  return changes;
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
  // A set visits what is added to it on the way.
  for (const name of found) {
    for (const [other, needs] of graph) {
      if (needs.includes(name)) {
        found.add(other);
      }
    }
  }
  for (const { holder, of } of changes) {
    if (tests !== undefined && of?.includes(tests)) {
      found.add(holder);
    }
  }
  return found;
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
  // The readers of a directory are searched for once, however much of it changed.
  const changed = new Set(paths.map((path) => READ.exec(path)?.[0] ?? path));
  const changes = changesOf(
    // An empty path is one that nothing holds.
    paths.length === 0 ? [""] : [...changed].flatMap(altering),
    graph,
  );
  const units = altered(changes, graph, "units");
  if (units.has(CONFORMANCE)) {
    // It reports the verdicts of their rendering tests.
    units.add(COMPONENTS);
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
    crates: [...crates.keys()].filter(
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
        ofSuites.has(name) || isAltered([KERNEL, ...(SUITE_NEEDS[name] ?? [])]),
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
    galleries: parts.galleries.join(" "),
    kernel: JSON.stringify(parts.kernel),
    suites: JSON.stringify(
      shared(parts.suites.filter(({ name }) => !PUBLIC_API.includes(name))),
    ),
    "public-api": parts.suites
      .map(({ name }) => name)
      .filter((name) => PUBLIC_API.includes(name))
      .join(" "),
  };
  for (const [name, value] of Object.entries(outputs)) {
    console.log(`${name}=${String(value)}`);
  }
}
