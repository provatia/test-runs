import { expect, test } from "vitest";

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
    `a(()=>import("./assets/alone.js"));b(()=>import("./${loader}").then(l=>l.load("./essay.js")))`,
  );
  expect(source).toMatch(
    /^const PARTS = \{"\.\/essay\.js":\["\.\/essay\.js","\.\/field\.js"\]\};/,
  );
});

test("a part of several files that is imported in a way unknown here fails the build", () => {
  expect(() =>
    loadingLater('import("./assets/alone.js");import("./assets/"+"essay.js")'),
  ).toThrow("entry.js loads assets/essay.js in a way unknown here");
});
