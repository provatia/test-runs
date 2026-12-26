/**
 * Fails when the bundle of the player, of the staff interface, or of the
 * candidate interface exceeds its code budgets:
 *
 * - player/performance#First item on the reference device: the initial code,
 *   with the choice interaction and the strings of the language that has the
 *   most;
 * - player/performance#Part loaded later: at most 12.4 kB for each part
 *   loaded later, a chunk any chunk imports dynamically, with the chunks it
 *   imports statically that the initial code lacks, and 207 kB for the font of
 *   formulas, which a device without its own loads;
 * - all those parts together, but for the font, within a budget that no
 *   scenario states: most are far smaller than 12.4 kB, so that one could
 *   double and pass by that alone;
 * - platform/staff-interface/loading#First load of the staff interface: the initial
 *   code and the stylesheet, with the strings of the language that has the
 *   most;
 * - platform/candidate-interface#First load of the candidate interface: the
 *   initial code and the stylesheet, with the strings of the language that
 *   has the most;
 * - platform/score-board#First load of the board: as the candidate
 *   interface, from the page of the board;
 * - the lookup page of score reports, as the board, within a budget that no
 *   scenario states of it.
 *
 * The player's code is measured compressed with gzip at its highest level,
 * and the interfaces' with Brotli, as the assessment platform sends it. What
 * the player loads before a first item depends on what runs as the attempt
 * opens, which the files do not tell:
 * `packages/player/test/budget/code.spec.ts` counts it in a browser.
 *
 * Each budget is the size measured when it was last lowered, with a margin
 * of 1 % rounded to 100 bytes, less than a component adds, such as the 908
 * bytes of `<provatia-comment>`, so that code added to a load fails here and
 * is weighed before a budget is raised. Of the parts together 1 % would hide
 * a component, so their margin is 500 bytes.
 *
 * The hashes in the names of imported files are settled before a file is
 * compressed, since they alone moved the first load of the staff interface
 * by 46 bytes when a chunk it loads later changed.
 *
 * On x64, which CI runs on, zlib makes the player's first load some 70 bytes
 * larger than on the arm64 of a Mac: a size that near its budget here fails
 * there.
 *
 * Usage: `pnpm check-bundle-size`, after `pnpm build`.
 */
import { readFileSync } from "node:fs";
import { relative } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliCompressSync, gzipSync } from "node:zlib";

import {
  bundleManifest,
  chunk,
  initialChunks,
  type Manifest,
  staticImportClosure,
  withSettledNames,
} from "./bundles/manifest.ts";
import { FIRST_ITEM_BUDGET_BYTES } from "./bundles/player-budget.ts";
import { type Finding, report, ROOT } from "./lib/workspace.ts";

/** A page of the assessment platform, with what it loads. */
export interface Interface {
  readonly name: string;
  /** The directory `vite build` writes its bundle to. */
  readonly directory: URL;
  /** The path of its manifest within the directory, if not Vite's own. */
  readonly manifest?: string;
  /** The parts of which the page loads one as it opens: its locales, if any. */
  readonly firstParts: readonly string[];
  readonly budgetBytes: number;
}

/** The directory `vite build` writes the player's bundle to. */
const PLAYER = new URL("../packages/player/dist/bundle/", import.meta.url);

/** The budget of each part loaded later, in bytes. */
const PART_BUDGET_BYTES = 12_400;

/**
 * The budget of what the parts loaded later load, but for the font, summed: a
 * chunk that several import counts for each, as each loads it.
 */
const PARTS_BUDGET_BYTES = 217_200;

/** The part that holds the font of formulas, and its budget, in bytes. */
const FORMULA_FONT = { name: "built-formula-font.js", budgetBytes: 207_000 };

/** The part of the interaction of a first item, by the end of its key. */
const FIRST_INTERACTION = "/interactions/choice-interaction.js";

/** The parts of which the player loads one: its locales. */
const LOCALES = ["/locales/english.js", "/locales/indonesian.js"];

/** The interfaces of the assessment platform. */
const INTERFACES: readonly Interface[] = [
  {
    name: "staff interface",
    directory: new URL("../packages/staff-interface/dist/", import.meta.url),
    firstParts: ["src/locales/english.ts", "src/locales/indonesian.ts"],
    budgetBytes: 79_300,
  },
  {
    name: "candidate interface",
    directory: new URL(
      "../packages/candidate-interface/dist/",
      import.meta.url,
    ),
    firstParts: [
      "src/locales/first/english.ts",
      "src/locales/first/indonesian.ts",
    ],
    budgetBytes: 14_600,
  },
  {
    name: "score board",
    directory: new URL(
      "../packages/candidate-interface/dist/",
      import.meta.url,
    ),
    manifest: ".vite/board-manifest.json",
    firstParts: [],
    budgetBytes: 11_100,
  },
  {
    name: "lookup page of score reports",
    directory: new URL(
      "../packages/candidate-interface/dist/",
      import.meta.url,
    ),
    manifest: ".vite/report-manifest.json",
    firstParts: [],
    budgetBytes: 11_700,
  },
];

/** Where a finding about the bundle in `directory` is, from the root. */
function placeOf(directory: URL): string {
  return relative(ROOT, fileURLToPath(directory));
}

/**
 * What compares the loads of the bundle in `directory` with their budgets: it
 * prints the size of each, and adds one that exceeds its budget to `findings`.
 */
function comparison(directory: URL, findings: Finding[]) {
  return (subject: string, size: number, budget: number): void => {
    console.log(`${subject}: ${size} bytes compressed, budget ${budget}`);
    if (size > budget) {
      findings.push({
        place: placeOf(directory),
        message: `${subject} takes ${size} bytes compressed, and its budget is ${budget}`,
      });
    }
  };
}

/**
 * The size of the chunks `keys` of the bundle in `directory`, with their
 * stylesheets, each file compressed by `compress`, in bytes.
 */
function compressedSize(
  directory: URL,
  manifest: Manifest,
  keys: Iterable<string>,
  compress: (file: Buffer) => Buffer,
): number {
  const files = new Set(
    [...keys].flatMap((key) => {
      const { file, css = [] } = chunk(manifest, key);
      return [file, ...css];
    }),
  );
  let size = 0;
  for (const file of files) {
    const text = readFileSync(new URL(file, directory), "utf8");
    size += compress(Buffer.from(withSettledNames(text, manifest))).length;
  }
  return size;
}

/** The key of the chunk of `manifest` that ends in `ending`. */
function keyOf(manifest: Manifest, ending: string): string {
  const key = Object.keys(manifest).find((found) => found.endsWith(ending));
  if (key === undefined) {
    throw new Error(`the manifest has no chunk that ends in ${ending}`);
  }
  return key;
}

/**
 * Compares what the player whose bundle is in `directory` loads before its
 * first item, and each part loaded later, with their budgets, and adds what
 * exceeds one to `findings`.
 */
export function checkPlayer(directory: URL, findings: Finding[]): void {
  const compare = comparison(directory, findings);
  const manifest = bundleManifest(directory);
  const size = (keys: Iterable<string>) =>
    compressedSize(directory, manifest, keys, (file) =>
      gzipSync(file, { level: 9 }),
    );
  const initial = initialChunks(manifest);
  const first = staticImportClosure(
    manifest,
    keyOf(manifest, FIRST_INTERACTION),
    new Set(initial),
  );
  compare(
    "the code of the player before the first item",
    Math.max(
      ...LOCALES.map((locale) =>
        size(
          staticImportClosure(
            manifest,
            keyOf(manifest, locale),
            new Set(first),
          ),
        ),
      ),
    ),
    FIRST_ITEM_BUDGET_BYTES,
  );
  const parts = new Set(
    Object.values(manifest).flatMap((found) => found.dynamicImports ?? []),
  );
  if (parts.size === 0) {
    findings.push({
      place: placeOf(directory),
      message: "the player loads no part later",
    });
  }
  let sum = 0;
  for (const part of parts) {
    const loaded = size(
      [...staticImportClosure(manifest, part)].filter(
        (key) => !initial.has(key),
      ),
    );
    const isFont = part.endsWith(`/${FORMULA_FONT.name}`);
    compare(
      `the part ${part}`,
      loaded,
      isFont ? FORMULA_FONT.budgetBytes : PART_BUDGET_BYTES,
    );
    sum += isFont ? 0 : loaded;
  }
  compare("the sum of the parts loaded later", sum, PARTS_BUDGET_BYTES);
}

/**
 * Compares the first load of `checked` with its budget, and adds one that
 * exceeds it to `findings`.
 */
export function checkInterface(checked: Interface, findings: Finding[]): void {
  const compare = comparison(checked.directory, findings);
  const manifest = bundleManifest(checked.directory, checked.manifest);
  const initial = initialChunks(manifest);
  const size = (keys: Iterable<string>) =>
    compressedSize(checked.directory, manifest, keys, brotliCompressSync);
  compare(
    `the first load of the ${checked.name}`,
    Math.max(
      size(initial),
      ...checked.firstParts.map((part) =>
        size(staticImportClosure(manifest, part, new Set(initial))),
      ),
    ),
    checked.budgetBytes,
  );
}

if (import.meta.main) {
  const findings: Finding[] = [];
  checkPlayer(PLAYER, findings);
  for (const checked of INTERFACES) {
    checkInterface(checked, findings);
  }
  report(findings);
}
