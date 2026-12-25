import { expect, test } from "vitest";

import { isQtiValue } from "../src/index.ts";

test("a value with one member of the JSON binding has its form", () => {
  for (const value of [
    { base: { identifier: "ChoiceB" } },
    { base: null },
    { list: [{ identifier: "ChoiceA" }] },
    { record: null },
  ]) {
    expect(isQtiValue(value)).toBe(true);
  }
});

test("a value without one member of the JSON binding has not", () => {
  for (const value of [
    null,
    "ChoiceB",
    [{ base: null }],
    { identifier: "ChoiceB" },
    { base: null, list: null },
    {},
  ]) {
    expect(isQtiValue(value)).toBe(false);
  }
});
