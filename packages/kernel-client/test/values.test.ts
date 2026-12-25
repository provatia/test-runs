import { expect, test } from "vitest";

import type { QtiValue } from "../src/types.ts";
import { numberOf } from "../src/values.ts";

test("a single float or integer gives its number", () => {
  expect(numberOf({ base: { float: 4 } })).toBe(4);
  expect(numberOf({ base: { integer: 12 } })).toBe(12);
});

test.each<[string, QtiValue]>([
  ["a string", { base: { string: "4" } }],
  ["a multiple value", { list: { float: [4] } }],
  ["a null", { base: null }],
  ["a float that is no number", { base: { float: "4" } }],
])("%s gives no number", (_, value) => {
  expect(numberOf(value)).toBeUndefined();
});
