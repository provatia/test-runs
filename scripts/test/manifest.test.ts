import { expect, test } from "vitest";

import { initialChunks, withSettledNames } from "../bundles/manifest.ts";

test.each(["editor", "late-parts"])(
  "a chunk's text stays the same when the file %s it names changes",
  (name) => {
    const text = (hash: string) =>
      withSettledNames(`import("./${name}-${hash}.js")`, {
        // Vite's manifest lists no file of late parts.
        "src/editor.ts": { file: `assets/editor-${hash}.js` },
      });
    expect(text("C3qXbHGz")).toBe(text("Bc9GmPc_"));
    expect(text("C3qXbHGz").replace(/[\w-]{8}\.js/, "")).toBe(
      `import("./${name}-")`,
    );
  },
);

test("the first load is the entry and what it imports, which may import each other", () => {
  const initial = initialChunks({
    "src/entry.ts": { file: "entry.js", isEntry: true, imports: ["_one.js"] },
    "_one.js": { file: "one.js", imports: ["_two.js"] },
    "_two.js": { file: "two.js", imports: ["_one.js"] },
    "src/later.ts": { file: "later.js" },
  });
  expect([...initial]).toEqual(["src/entry.ts", "_one.js", "_two.js"]);
});

test("a bundle without an entry is refused", () => {
  expect(() => initialChunks({ "a.ts": { file: "a.js" } })).toThrow("no entry");
});
