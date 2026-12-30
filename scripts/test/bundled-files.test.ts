import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

import { expect, test } from "vitest";

import { read, ROOT } from "../lib/workspace.ts";

test("whoever Temml's code names beside its own author is named in the bundle", () => {
  const { resolve } = createRequire(
    join(ROOT, "packages/staff-interface/package.json"),
  );
  const holders = readFileSync(resolve("temml"), "utf8").match(
    /Copyright \(c\) .+/g,
  );
  expect(holders).not.toBeNull();

  const notices = read(
    "packages/staff-interface/src/screens/item-bank/question/formula/temml-and-mathlive-notices.txt",
  );
  expect(holders?.filter((holder) => !notices.includes(holder))).toEqual([]);
});
