import { expect, test } from "vitest";

import { trackedFiles } from "../lib/workspace.ts";

test("a check of no file fails", () => {
  expect(() => trackedFiles(/^nowhere\//)).toThrow("no tracked file");
});
