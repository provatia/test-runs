import { expect, test } from "vitest";

import { answered } from "../lib/waits.ts";

test("the slowest answer is the one held to the bound", () => {
  expect(answered("An end", [10, 50, 20], 50)).toEqual({
    of: "An end",
    measured: "3 answers, median 20.0 ms, slowest 50.0 ms after the change",
    met: true,
  });
  expect(answered("An end", [10, 50.4], 50).met).toBe(false);
});

test("no answer meets no bound", () => {
  expect(answered("An end", [], 50).met).toBe(false);
});
