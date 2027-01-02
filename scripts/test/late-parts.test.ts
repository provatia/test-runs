import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

import { afterEach, expect, test, vi } from "vitest";

import { LATE_PARTS, type Output } from "../bundles/late-parts.ts";

/** A chunk that imports `imports`, and `dynamicImports` by its code `code`. */
function chunk(
  fileName: string,
  code: string,
  imports: readonly string[],
  dynamicImports: readonly string[] = [],
): Extract<Output, { type: "chunk" }> {
  const isEntry = fileName === "entry.js";
  return { type: "chunk", fileName, isEntry, imports, dynamicImports, code };
}

/**
 * The code of an entry that loads later, by `code`, the part `alone`, which
 * needs only what the entry does, and `essay`, which needs `field` too, as
 * `field` needs it; and the files written beside them, by name.
 */
function loadingLater(code: string) {
  const entry = chunk(
    "entry.js",
    code,
    ["assets/first.js"],
    ["assets/alone.js", "assets/essay.js"],
  );
  const chunks = [
    entry,
    chunk("assets/first.js", "", []),
    chunk("assets/alone.js", "", ["assets/first.js"]),
    chunk("assets/essay.js", "", ["assets/first.js", "assets/field.js"]),
    chunk("assets/field.js", "", ["assets/first.js", "assets/essay.js"]),
  ];
  const written = new Map<string, string>();
  LATE_PARTS.generateBundle.handler.call(
    {
      emitFile: ({ fileName, source }) => {
        written.set(fileName, source);
        return fileName;
      },
    },
    undefined,
    {
      "assets/entry.css": { type: "asset" },
      ...Object.fromEntries(chunks.map((one) => [one.fileName, one])),
    },
  );
  return { code: entry.code, written };
}

test("a part of several files is loaded with them all, and one of a single file as it is", () => {
  const { code, written } = loadingLater(
    'a(()=>import("./assets/alone.js"));b(()=>import(`./assets/essay.js`))',
  );
  const [[loader = "", source] = []] = written;
  expect(loader).toMatch(/^assets\/late-parts-[\w-]{8}\.js$/);
  expect(code).toBe(
    `a(()=>import("./assets/alone.js"));b(()=>import("./${loader}").then(l=>l.load(0)))`,
  );
  expect(source).toMatch(
    /^const PARTS = \[\["\.\/essay\.js","\.\/field\.js"\]\];/,
  );
});

test("a part of several files that is imported in a way unknown here fails the build", () => {
  expect(() =>
    loadingLater('import("./assets/alone.js");import("./assets/"+"essay.js")'),
  ).toThrow("entry.js loads assets/essay.js in a way unknown here");
});

/** What the code of late parts exports. */
interface Loader {
  /** Imports the part at `place`, whose namespace says which it is. */
  readonly load: (place: number) => Promise<{ readonly part: string }>;
}

/** The directories of the test, removed after it. */
const directories: string[] = [];

afterEach(() => {
  vi.unstubAllGlobals();
  for (const directory of directories.splice(0)) {
    rmSync(directory, { recursive: true });
  }
});

/**
 * The code of late parts for a page with the parts `result`, of `score` too,
 * `review`, of `score` and `player`, and `check`, of `player`, in this order,
 * in a document whose links bring every file but those in `away`; and each file
 * a link asked for, since they were last taken.
 */
function partsOfPage(away: ReadonlySet<string>) {
  const parts = {
    result: ["score"],
    review: ["score", "player"],
    check: ["player"],
  };
  const at = (name: string) => `assets/${name}.js`;
  const own = Object.keys(parts).map(at);
  const entry = chunk(
    "entry.js",
    own.map((file) => `import("./${file}")`).join(";"),
    [],
    own,
  );
  const bundle = [
    entry,
    ...Object.entries(parts).map(([name, shared]) =>
      chunk(at(name), "", shared.map(at)),
    ),
    chunk(at("score"), "", []),
    chunk(at("player"), "", []),
  ];
  const directory = mkdtempSync(join(tmpdir(), "late-parts-"));
  directories.push(directory);
  for (const name of Object.keys(parts)) {
    writeFileSync(
      join(directory, `${name}.js`),
      `export const part = ${JSON.stringify(name)};`,
    );
  }
  writeFileSync(join(directory, "package.json"), '{ "type": "module" }');
  let loader = "";
  LATE_PARTS.generateBundle.handler.call(
    {
      emitFile: ({ fileName, source }) => {
        loader = join(directory, basename(fileName));
        writeFileSync(loader, source);
        return fileName;
      },
    },
    undefined,
    Object.fromEntries(bundle.map((one) => [one.fileName, one])),
  );
  const asked: string[] = [];
  interface Link {
    readonly href: string;
    readonly onload: () => void;
    readonly onerror: () => void;
  }
  vi.stubGlobal("document", {
    createElement: () => ({
      relList: { supports: () => true },
      remove: () => undefined,
    }),
    head: {
      append: ({ href, onload, onerror }: Link) => {
        const file = basename(new URL(href).pathname, ".js");
        asked.push(file);
        queueMicrotask(away.has(file) ? onerror : onload);
      },
    },
  });
  // By Node.js itself: Vitest would resolve what the code imports.
  const { load } = createRequire(import.meta.url)(loader) as Loader;
  return { load, taken: () => asked.splice(0).toSorted() };
}

const [RESULT, REVIEW, CHECK] = [0, 1, 2];

test("a part that is shown again after another failed asks for none of the files they share", async () => {
  const away = new Set(["player"]);
  const { load, taken } = partsOfPage(away);
  await load(RESULT);
  expect(taken()).toEqual(["result", "score"]);

  await expect(load(REVIEW)).rejects.toThrow("./player.js did not load");
  expect(taken()).toEqual(["player", "review"]);
  expect(await load(RESULT)).toMatchObject({ part: "result" });
  expect(taken()).toEqual([]);
});

test("a part that failed asks at the next try for every file that no imported part has", async () => {
  const away = new Set(["player"]);
  const { load, taken } = partsOfPage(away);
  await load(RESULT);
  await expect(load(REVIEW)).rejects.toThrow("./player.js did not load");
  taken();

  away.clear();
  expect(await load(REVIEW)).toMatchObject({ part: "review" });
  expect(taken()).toEqual(["player", "review"]);
  expect(await load(CHECK)).toMatchObject({ part: "check" });
  expect(taken()).toEqual(["check"]);
});

test("of two parts asked for at once, the one that fails leaves the other the files they share", async () => {
  const away = new Set(["player"]);
  const { load, taken } = partsOfPage(away);
  const [review, result] = await Promise.allSettled([
    load(REVIEW),
    load(RESULT),
  ]);
  expect([review.status, result.status]).toEqual(["rejected", "fulfilled"]);
  expect(taken()).toEqual(["player", "result", "review", "score"]);

  await load(RESULT);
  expect(taken()).toEqual([]);
  away.clear();
  await load(REVIEW);
  expect(taken()).toEqual(["player", "review"]);
});
