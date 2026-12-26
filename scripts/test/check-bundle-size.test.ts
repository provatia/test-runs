import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { pathToFileURL } from "node:url";

import { expect, onTestFinished, test } from "vitest";

import type { Chunk } from "../bundles/manifest.ts";
import { checkInterface, checkPlayer } from "../check-bundle-size.ts";
import { type Finding, ROOT } from "../lib/workspace.ts";

/** A chunk of a bundle, and the bytes that its file takes compressed. */
type Load = Omit<Chunk, "file"> & { readonly bytes: number };

/** The directory of a bundle that Vite wrote of `chunks`, by their keys. */
function bundle(chunks: Readonly<Record<string, Load>>): URL {
  const directory = mkdtempSync(join(tmpdir(), "provatia-bundle-"));
  onTestFinished(() => {
    rmSync(directory, { recursive: true });
  });
  const manifest = Object.entries(chunks).map(([key, load], index) => {
    const { bytes, ...chunk } = load;
    const file = `${index}.js`;
    // Nothing compresses the bytes that the text stands for.
    writeFileSync(join(directory, file), randomBytes(bytes).toString("base64"));
    return [key, { ...chunk, file }];
  });
  mkdirSync(join(directory, ".vite"));
  writeFileSync(
    join(directory, ".vite/manifest.json"),
    JSON.stringify(Object.fromEntries(manifest)),
  );
  return pathToFileURL(`${directory}/`);
}

/** The findings of `check` on the bundle in `directory`, `_` for each size. */
function found(
  directory: URL,
  check: (directory: URL, findings: Finding[]) => void,
): string[] {
  const findings: Finding[] = [];
  check(directory, findings);
  const place = relative(ROOT, directory.pathname);
  return findings.map((finding) => {
    expect(finding.place).toBe(place);
    return finding.message.replaceAll(/\b\d{4,}\b/g, "_");
  });
}

test("the player's first item and each part loaded later keep to their budgets", () => {
  /** The findings on a player whose loads take these bytes. */
  const player = (first: number, indonesian: number, later: number) =>
    found(
      bundle({
        "src/index.js": {
          bytes: first,
          isEntry: true,
          dynamicImports: later === 0 ? [] : ["src/later.js"],
        },
        "src/interactions/choice-interaction.js": { bytes: 100 },
        "src/locales/english.js": { bytes: 100 },
        "src/locales/indonesian.js": { bytes: indonesian },
        ...(later === 0
          ? {}
          : {
              "src/later.js": { bytes: 100, imports: ["src/shared.js"] },
              "src/shared.js": { bytes: later, imports: ["src/index.js"] },
            }),
      }),
      checkPlayer,
    );
  expect(player(50_000, 5_000, 12_000)).toEqual([]);
  // The strings of the language that has the most count, and those alone.
  expect(player(50_000, 7_000, 12_000)).toEqual([
    "the code of the player before the first item takes _ bytes compressed, and its budget is _",
  ]);
  // A part counts with what it imports that the first load lacks.
  expect(player(50_000, 5_000, 12_400)).toEqual([
    "the part src/later.js takes _ bytes compressed, and its budget is _",
  ]);
  expect(player(50_000, 5_000, 0)).toEqual(["the player loads no part later"]);
});

test("the font of formulas keeps to a budget of its own, and the other parts to one of their sum", () => {
  /** The findings on a player whose parts loaded later take these bytes. */
  const player = (parts: Readonly<Record<string, number>>) =>
    found(
      bundle({
        "src/index.js": {
          bytes: 100,
          isEntry: true,
          dynamicImports: Object.keys(parts),
        },
        "src/interactions/choice-interaction.js": { bytes: 100 },
        "src/locales/english.js": { bytes: 100 },
        "src/locales/indonesian.js": { bytes: 100 },
        ...Object.fromEntries(
          Object.entries(parts).map(([key, bytes]) => [key, { bytes }]),
        ),
      }),
      checkPlayer,
    );
  /** As many parts, each within the budget of one. */
  const others = (count: number) =>
    Object.fromEntries(
      Array.from({ length: count }, (_, index) => [`${index}.js`, 12_000]),
    );
  const font = "src/built-formula-font.js";
  expect(player({ [font]: 200_000, ...others(17) })).toEqual([]);
  expect(player({ [font]: 207_000 })).toEqual([
    `the part ${font} takes _ bytes compressed, and its budget is _`,
  ]);
  expect(player(others(18))).toEqual([
    "the sum of the parts loaded later takes _ bytes compressed, and its budget is _",
  ]);
});

test("the first load of an interface keeps to its budget", () => {
  /** The findings on an interface whose largest strings take these bytes. */
  const page = (strings: number) =>
    found(
      bundle({
        "index.html": { bytes: 1_000, isEntry: true },
        english: { bytes: 100 },
        indonesian: { bytes: strings },
      }),
      (directory, findings) => {
        checkInterface(
          {
            name: "board",
            directory,
            firstParts: ["english", "indonesian"],
            budgetBytes: 1_500,
          },
          findings,
        );
      },
    );
  expect(page(400)).toEqual([]);
  expect(page(600)).toEqual([
    "the first load of the board takes _ bytes compressed, and its budget is _",
  ]);
});
