import { expect, test } from "vitest";

import { unusedNames } from "../check-unused.ts";

test("an export, a string, and a class that nothing uses are found", () => {
  const files = Object.entries({
    "src/index.ts": "export const entry = used;",
    "src/a.ts": "export const used = 1;\nexport function idle() {}",
    "src/b.ts": "export type Idle = 1;\nexport type Own = 1; let a: Own;",
    "src/c.ts": 'used; strings.shown; <p class="card">',
    "src/locales/english.ts":
      '{\n  shown: "Shown",\n  hidden: "Hidden",\n  human: "A person",\n  of_no_api: "",',
    "src/locales/first/english.ts": '{\n  shown: "Shown",\n  first: "First",',
    "test/c.test.ts": 'strings.hidden; "of_no_api"; support()',
    "test/support.ts":
      "export function support() {}\nexport const own = 1; own;",
    "gallery/a.stories.ts": "export const Shown = {};",
    "src/a.css": ".card { margin: 0; }\n.empty { margin: 0.5; }",
  })
    .map(([path, text]) => ({ path: `packages/a/${path}`, text }))
    .concat(
      {
        path: "tools/b/src/d.ts",
        text: "strings.hidden;\nexport const alone = 1;",
      },
      { path: "docs/a/openapi.json", text: '{ "enum": ["human"] }' },
    );
  expect(
    unusedNames(files, new Set(["packages/a/src/index.ts"])).map(
      ({ place }) => place,
    ),
  ).toEqual([
    "packages/a/src/a.ts:2",
    "packages/a/src/b.ts:1",
    "packages/a/test/support.ts:2",
    "tools/b/src/d.ts:2",
    "packages/a/src/locales/english.ts:3",
    "packages/a/src/locales/english.ts:5",
    "packages/a/src/locales/first/english.ts:3",
    "packages/a/src/a.css:2",
  ]);
});
