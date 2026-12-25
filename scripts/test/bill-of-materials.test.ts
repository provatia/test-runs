import { expect, test } from "vitest";

import { billOfMaterials } from "../lib/bill-of-materials.ts";

test("a bill of materials names each crate once, and no path", () => {
  const tree = [
    "provatia-a v0.0.0 (/home/someone/provatia-a)|AGPL-3.0-only",
    "provatia-b v0.0.0 (/home/someone/provatia-b)|Apache-2.0",
    "memchr v2.8.3|Unlicense/MIT",
    "memchr v2.8.3|Unlicense/MIT",
    "",
  ].join("\n");
  expect(billOfMaterials("provatia-a", "0.0.0", tree)).toHaveProperty(
    "components",
    [
      {
        type: "library",
        name: "memchr",
        version: "2.8.3",
        purl: "pkg:cargo/memchr@2.8.3",
        licenses: [{ expression: "Unlicense OR MIT" }],
      },
      {
        type: "library",
        name: "provatia-b",
        version: "0.0.0",
        licenses: [{ expression: "Apache-2.0" }],
      },
    ],
  );
  expect(
    JSON.stringify(billOfMaterials("provatia-a", "0.0.0", tree)),
  ).not.toContain("/home");
});
