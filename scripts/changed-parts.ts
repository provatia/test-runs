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
const PLAYER = "packages/player";
const INTERFACES = ["packages/staff-interface", "packages/candidate-interface"];
const END_TO_END = "tools/end-to-end";

/** What only documents hold, which the checks alone read. */
const DOCUMENT = /^openspec\/|\.md$/;

/**
 * What the checks alone read, and what nothing of CI runs: the release build,
 * and the tests with a screen reader or of the budgets of time.
 */
const CHECKED = [
  /(^|\/)LICENSE$|\/screen-reader\/|\/budget\.spec\.ts$/,
  /^(\.gitignore|\.gitleaks\.toml|\.prettierignore|deny\.toml|tsconfig\.json)$/,
  /^(eslint|vitest)\.config\.[jt]s$/,
  /^\.github\/(dependabot|workflows\/dependencies)\.yml$/,
  /^performance\//,
  /^scripts\/(build-release|changed-parts|check|compose\.yaml$|test\/)/,
  /^(conformance|content)\/(generate-|test\/)/,
];

/** What rustfmt, Clippy, and rustdoc read, beside the README of a crate. */
const RUST = /\.rs$|(^|\/)Cargo\.(lock|toml)$|^rust-toolchain\.toml$/;
/** What tells Clippy its lints, and stands for a run of them. */
const LINTS = "clippy.toml";

/** What other code reads by its name, and nothing else does. */
const READ =
  /^(conformance|content|docs|programmes)\/|^scripts\/(bundles|lib)\/.*\.ts$/;

/**
 * The name of a file or a directory from where the code that has it stands.
 * `../` alone names none: it is what code takes from the front of a name.
 */
const RELATIVE_NAME =
  /(?:["'\s](?=\.\.?\/[^"'?*$\s])|\bnew URL\(\s*["'])([^"'?*$\s]+)(?=["'?*\s])/g;

/** What code imports of a package of the workspace: its name, and the entry. */
const IMPORT = /["'](@provatia\/[\w-]+)((?:\/[\w./-]+)?)["']/g;

/**
 * The name in the text of code of a file which it reads beside code, or of a
 * directory whose files are all read.
 */
const NAME_OF_DATA =
  /(?:[^=]["}](?=\w+\/)|["}`]\/?(?:\.\.\/)+)((?:conformance\/|(?:content|docs|programmes)(?![\w.-]))[^"`$*{}\\?#]*)/g;

/** What the source of a crate reads in its own tests alone, whose code it is. */
const CHECKED_DATA = /^conformance\/|\/tests\/|\.(md|ts)$|\/openapi\.json$/;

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

/**
 * The tests that a file is of alone, by the first pattern that matches. A file
 * that tests share has none here, and is of those that read it.
 */
const TESTS: readonly (readonly [RegExp, readonly Tests[]])[] = [
  [/^tools\/(end-to-end\/steps|[a-z]+-testing\/src)\//, []],
  [/^packages\/[^/]+\/samples\//, []],
  [/\/tests\/against_kernel\/|\/test\/kernel\//, ["suites"]],
  [/^tools\/end-to-end\/[^/]+\/|^scripts\/test-.*-guide\.ts$/, ["suites"]],
  [
    /^packages\/[^/]+\/(gallery|test\/(gallery|pictures)|\.storybook)\//,
    ["galleries"],
  ],
  [/\.spec\.ts$|\/playwright\.config\.ts$/, ["suites"]],
  // The `doc/` of a crate is what the examples in its documentation read.
  [/\.test\.tsx?$|^(crates|tools)\/[^/]+\/(doc|tests)\//, ["units"]],
  // The suites of the interfaces run on Playwright alone.
  [/-interface\/vitest\.config\.ts$/, ["units"]],
  [/\/vitest\.config\.ts$/, ["units", "suites"]],
  [/^(packages|tools)\/[^/]+\/test\//, []],
];

/** The host page of the player, and what serves it. */
const HOST_PAGE = ["packages/player/example", "packages/player/scripts"];

/** What every suite against a kernel takes. */
const WITH_KERNEL = [
  KERNEL,
  CAT_ENGINE,
  "local-services",
  "scripts/lib/services.sh",
  "scripts/test-with-kernel.sh",
];

/** What a suite serves whose candidates sit an examination. */
const EXAMINATION = [END_TO_END, PLATFORM, PROGRAMMES, ...INTERFACES];

/**
 * What a suite serves or runs beside that and the package or crate it is of.
 * What it imports is read from its code.
 */
const SUITE_NEEDS: Readonly<Record<string, readonly string[]>> = {
  "scripts/test-kernel-api-guide.ts": [],
  "scripts/test-platform-api-guide.ts": [
    PLATFORM,
    PROGRAMMES,
    "scripts/lib/authenticator-code.ts",
  ],
  [PLAYER]: HOST_PAGE,
  "packages/staff-interface": [PLATFORM],
  "packages/candidate-interface": [PLATFORM],
  [LTI_TOOL]: [PLAYER],
  "tools/end-to-end/launch": [
    END_TO_END,
    LTI_TOOL,
    PLAYER,
    "tools/provatia-test-learning-platform",
  ],
  "tools/end-to-end/attempts": [END_TO_END, PLAYER, ...HOST_PAGE],
  "tools/end-to-end/examination": EXAMINATION,
  "tools/end-to-end/simulations": [...EXAMINATION, ADAPTER],
  "tools/end-to-end/access": EXAMINATION,
};

/**
 * What an installation from the release images takes, the guides whose commands
 * its test gives included.
 */
const INSTALLATION = [
  KERNEL,
  LTI_TOOL,
  PLATFORM,
  PLAYER,
  ...INTERFACES,
  "tools/provatia-test-learning-platform",
  "content/planets",
  "Dockerfile",
  "Dockerfile.dockerignore",
  "docs/installing.md",
  "docs/lti-tool.md",
  "docs/operating.md",
  "installation",
  "scripts/executable-notices.sh",
  "scripts/notices",
  "scripts/lib/services.sh",
];

/** What the local start takes. */
const LOCAL_START = [
  KERNEL,
  PLATFORM,
  PLAYER,
  ...HOST_PAGE,
  ...INTERFACES,
  END_TO_END,
  "tools/end-to-end/local-start",
  "content/sample",
  "local-services",
  "scripts/lib/services.sh",
  "scripts/serve-local.sh",
  "scripts/test-local-start.sh",
];

/** The paths that the tables above name. */
export const NAMED_PATHS = [
  LINTS,
  ...WITH_KERNEL,
  ...INSTALLATION,
  ...LOCAL_START,
  ...Object.entries(SUITE_NEEDS).flat(2),
];

/** The minutes of suites that one machine takes, beside what prepares it. */
const MACHINE_MINUTES = 12;

/** What each crate, npm package, and other path of the tables above needs. */
type Needs = ReadonlyMap<string, readonly string[]>;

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
  readonly exports?: Readonly<Record<string, string | Record<string, string>>>;
  readonly dependencies?: Readonly<Record<string, string>>;
}

interface Suite {
  readonly name: string;
  readonly minutes: number;
}

/**
 * What each crate depends on in the workspace to be built, and what its tests
 * need beside that, all by their directories.
 */
function readCrates(): { readonly programs: Needs; readonly tests: Needs } {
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
/** The directory of each npm package, by its name. */
const DIRECTORIES = new Map(
  [...MANIFESTS].map(([directory, { name }]) => [name, directory]),
);

/** What each needs to be built: the tests of a package are told by their code. */
const PROGRAMS: Needs = new Map([
  ...NAMED_PATHS.map((name) => [name, []] as const),
  ...CRATES.programs,
  ...[...MANIFESTS].map(
    ([directory, { dependencies = {} }]) =>
      [
        directory,
        Object.keys(dependencies).flatMap(
          (name) => DIRECTORIES.get(name) ?? [],
        ),
      ] as const,
  ),
]);

/** What fetches the documents of the standards, or finds them. */
const STANDARDS =
  /^\.github\/actions\/qti-schemas\/|^conformance\/(catalog\.xml|fetch-sources\.sh|sources\.sha256)$/;

/** What a file alters that no code names, and of which tests alone, if any. */
const ALTERS: readonly (readonly [
  RegExp,
  readonly string[],
  (readonly Tests[])?,
])[] = [
  [/^(Cargo\.(lock|toml)|rust-toolchain\.toml)$/, [...CRATES.programs.keys()]],
  [
    /^(package\.json|pnpm-(lock|workspace)\.yaml|tsconfig\.(base|build)\.json)$|^patches\//,
    [...MANIFESTS.keys()],
  ],
  [/^\.github\/actions\/report-fonts\//, [PLATFORM]],
  [/^local-services\//, [...CRATES.programs.keys()], ["units"]],
  [STANDARDS, [...CRATES.programs.keys()], ["units"]],
  [STANDARDS, [PLATFORM], ["suites"]],
  // The job of the crates validates the programmes' simulations by it.
  [/^conformance\/validate-documents\.sh$/, [PROGRAMMES], ["units"]],
];

/** The suites against a kernel, as scripts/test-with-kernel.sh lists them. */
export function readSuites(): Suite[] {
  const [, list = ""] =
    /^SUITES="\n(.*?)^"$/ms.exec(read("scripts/test-with-kernel.sh")) ?? [];
  return [...list.matchAll(/^(\S+) (\d+)$/gm)].map(
    ([, name = "", minutes]) => ({ name, minutes: Number(minutes) }),
  );
}

/** What holds a file changed, and the tests that it is of alone, if any. */
interface Change {
  readonly holder: string;
  readonly of?: readonly Tests[] | undefined;
}

/** The files of the package `name` that an import of its `entry` reads. */
function importedFiles(name: string, entry: string): string[] {
  const directory = DIRECTORIES.get(name);
  if (directory === undefined) {
    return [];
  }
  const exported =
    MANIFESTS.get(directory)?.exports?.[`.${entry}`] ?? "./dist/";
  const files =
    typeof exported === "string" ? [exported] : Object.values(exported);
  return files.map((file) => join(directory, file));
}

/**
 * Each name in the text of code of a file, or of a directory by its slash, from
 * the repository's root, with the code that has it. The names that a manifest
 * has of its own package are those that others import.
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
    ...Array.from(text.matchAll(IMPORT), ([, name = "", entry = ""]) =>
      importedFiles(name, entry),
    ).flat(),
  ].flatMap((name) =>
    reader.endsWith("/package.json") && name.startsWith(`${dirname(reader)}/`)
      ? []
      : [{ reader, name }],
  ),
);

/** Who has each name, by the name. */
const READERS = Map.groupBy(NAMES, ({ name }) => name);

/**
 * The files whose text names the file at `path`, or a directory that holds it:
 * who names a directory reads its data, and no document beside them.
 */
function readersOf(path: string): string[] {
  const isNamed = /^(?!docs\/).*\.md$/.test(path)
    ? (name: string) => name === path
    : (name: string) => path.startsWith(name);
  return [...READERS].flatMap(([name, readers]) =>
    isNamed(name) ? readers.map(({ reader }) => reader) : [],
  );
}

/**
 * Whether `reader` takes the file at `path` as it is checked alone: a crate in
 * the tests of its source, unless it is one of helpers for tests, or a client,
 * whose types alone are written from the description of an API.
 */
function isCheck(reader: string, path: string): boolean {
  return reader.endsWith(".rs")
    ? /^(?!.*-testing\/).*\/src\//.test(reader) && CHECKED_DATA.test(path)
    : reader.endsWith("/package.json") && path.endsWith("/openapi.json");
}

/** The tests that the file at `path` is of alone, or nothing for a program's. */
function testsOf(path: string): readonly Tests[] | undefined {
  return TESTS.find(([pattern]) => pattern.test(path))?.[1];
}

/** What a change of the files at `paths` alters, by itself and by what reads it. */
function changesOf(paths: readonly string[]): Change[] {
  const holders = [...PROGRAMS.keys()].toSorted(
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
    const alters = ALTERS.filter(
      ([pattern]) => pattern.test(path) && !DOCUMENT.test(path),
    );
    for (const [, names, of] of alters) {
      changes.push(...names.map((holder) => ({ holder, of })));
    }
    const readers = GALLERY.test(path) ? GALLERIES : readersOf(path);
    for (const reader of readers) {
      // A crate takes the text of a file, which only its own change alters.
      const isText = reader.endsWith(".rs") && !path.endsWith(".rs");
      if (isText && !paths.includes(path)) {
        continue;
      }
      if (isCheck(reader, path)) {
        changes.push({ holder: holderOf(reader), of: ["units"] });
      } else {
        files.add(reader);
      }
    }
    const holder = holderOf(path);
    const isOfReaders =
      GALLERY.test(path) ||
      (holder === "" && alters.length > 0) ||
      (READ.test(path) && holder === "" && readers.length > 0) ||
      (DOCUMENT.test(path) && path !== holder);
    if (!isOfReaders) {
      const of = testsOf(path);
      const isOfAnyTest = of?.length === 0 && readers.length === 0;
      for (const name of holder === "" ? holders : [holder]) {
        changes.push({ holder: name, of: isOfAnyTest ? EVERY_TEST : of });
      }
    }
  }
  return changes;
}

/** Which of `needs` names one of `names`. */
function needing(names: ReadonlySet<string>, needs: Needs): string[] {
  return [...needs].flatMap(([other, of]) =>
    of.some((name) => names.has(name)) ? [other] : [],
  );
}

/** What the `changes` alter that is built, and whatever needs that. */
function programsOf(changes: readonly Change[]): Set<string> {
  const found = new Set(
    changes.flatMap(({ holder, of }) => (of === undefined ? [holder] : [])),
  );
  for (let count = 0; count < found.size;) {
    count = found.size;
    needing(found, PROGRAMS).forEach((name) => found.add(name));
  }
  return found;
}

/** The files of tests that import a package of `programs`, as it is built. */
function testsImporting(programs: ReadonlySet<string>): string[] {
  const built = [...programs]
    .filter((name) => MANIFESTS.has(name))
    // A package of tools/ is imported as it stands.
    .map((name) => (name.startsWith("tools/") ? `${name}/` : `${name}/dist/`));
  return [...READERS].flatMap(([name, readers]) =>
    built.some((directory) => name.startsWith(directory))
      ? readers.flatMap(({ reader }) => (testsOf(reader) ? [reader] : []))
      : [],
  );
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
  const direct = changesOf(paths.length === 0 ? [""] : paths);
  const changes = [...direct, ...changesOf(testsImporting(programsOf(direct)))];
  const programs = programsOf(changes);
  const altered = (tests: Tests) =>
    new Set([
      ...programs,
      ...needing(programs, CRATES.tests),
      ...changes.flatMap(({ holder, of }) =>
        of?.includes(tests) ? holder : [],
      ),
    ]);
  const units = altered("units");
  if (units.has(ADAPTER) || units.has(CONFORMANCE)) {
    units.add(ADAPTER).add(CONFORMANCE);
  }
  if (programs.has(CONFORMANCE)) {
    // It writes the report of the components' verdicts too.
    units.add(COMPONENTS);
  }
  const galleries = altered("galleries");
  const ofSuites = altered("suites");
  const withScript = (names: ReadonlySet<string>, script: string) =>
    [...MANIFESTS]
      .filter(([name, { scripts }]) => names.has(name) && scripts?.[script])
      .map(([name]) => name);
  const isAltered = (needs: readonly string[]) =>
    needs.some((need) => programs.has(need));
  return {
    code: paths.length === 0 || paths.some((path) => !DOCUMENT.test(path)),
    rust:
      programs.has(LINTS) ||
      paths.some(
        (path) =>
          RUST.test(path) ||
          (/^(crates|tools)\/[^/]+\/README\.md$/.test(path) &&
            readersOf(path).length > 0),
      ),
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
        isAltered([...WITH_KERNEL, ...(SUITE_NEEDS[name] ?? [])]),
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
