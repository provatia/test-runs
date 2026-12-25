import { expect, test } from "vitest";

import { exampleFindings, examplesOf } from "../check-doc-examples.ts";

test("the blocks of a README and of a comment are examples, without the margin", () => {
  expect(
    examplesOf({ path: "README.md", text: "Text\n```ts\nstart();\n```\n" }),
  ).toEqual([
    { language: "ts", code: "start();\n", path: "README.md", line: 3 },
  ]);
  expect(
    examplesOf({
      path: "a.ts",
      text: "/**\n * ```tsx\n * <A>\n *\n *   b\n * ```\n */\n",
    }),
  ).toEqual([{ language: "tsx", code: "<A>\n\n  b\n", path: "a.ts", line: 3 }]);
});

test("an example that does not compile is found at its line", () => {
  const code = "const one = 1;\nexport const two: number = String(one);\n";
  expect(
    exampleFindings("packages/tokens", [
      { language: "ts", code, path: "packages/tokens/README.md", line: 5 },
    ]),
  ).toEqual([
    {
      place: "packages/tokens/README.md:6",
      message: "Type 'string' is not assignable to type 'number'.",
    },
  ]);
});
