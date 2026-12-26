import type { OutcomeToMark } from "@provatia/platform-client";
import { expect, test } from "vitest";

import {
  afterKey,
  wholeMarks,
} from "../../../../../src/screens/examinations/marking/mark.ts";

/** An outcome from `minimum` to `maximum`. */
function outcome(
  minimum: number | undefined,
  maximum: number | undefined,
  type: "float" | "integer" = "float",
): OutcomeToMark {
  return {
    identifier: "SCORE",
    base_type: type,
    ...(minimum === undefined ? {} : { minimum }),
    ...(maximum === undefined ? {} : { maximum }),
  };
}

/** What `keys` type one after another for `of`. */
function typed(of: OutcomeToMark, ...keys: readonly string[]): string {
  return keys.reduce((before, key) => afterKey(of, before, key) ?? before, "");
}

test("an outcome of few whole marks has a button for each, the greatest first", () => {
  expect(wholeMarks(outcome(0, 5))).toEqual([5, 4, 3, 2, 1, 0]);
  expect(wholeMarks(outcome(-1, 1, "integer"))).toEqual([1, 0, -1]);
  expect(wholeMarks(outcome(0.5, 2.5))).toEqual([2, 1]);
});

test("an outcome of many marks, or without an end, has none", () => {
  expect(wholeMarks(outcome(0, 10))).toHaveLength(11);
  expect(wholeMarks(outcome(0, 11))).toEqual([]);
  expect(wholeMarks(outcome(0, undefined))).toEqual([]);
});

test("a digit that leads out of the range starts the mark anew", () => {
  expect(typed(outcome(0, 5), "3")).toBe("3");
  expect(typed(outcome(0, 5), "3", "5")).toBe("5");
  expect(typed(outcome(0, 20), "1", "5")).toBe("15");
  expect(typed(outcome(0, 20), "1", "5", "2")).toBe("2");
  expect(typed(outcome(0, 5), "0", "4")).toBe("4");
});

/** platform/staff-interface/results#Mark of several digits */
test("a mark is typed whole where the least one has several digits, or lies below zero", () => {
  expect(typed(outcome(100, 200), "1", "5", "0")).toBe("150");
  expect(typed(outcome(-20, 0), "-", "1", "5")).toBe("-15");
  expect(typed(outcome(-20, 20), "-", "0", "5")).toBe("-5");
  expect(typed(outcome(-0.5, 0.5), "-", ".", "5")).toBe("-0.5");
});

test("a point or a comma begins decimals where the outcome takes them, and a hyphen a mark below zero", () => {
  expect(typed(outcome(0, 5), "3", ",", "5")).toBe("3,5");
  expect(typed(outcome(0, 5), ".", "5")).toBe("0.5");
  expect(typed(outcome(0, 5, "integer"), "3", ".", "5")).toBe("5");
  expect(typed(outcome(-2, 2), "-", "1")).toBe("-1");
  expect(typed(outcome(0, 5), "-", "1")).toBe("1");
});

test("the Backspace key takes the last digit back, and a letter types nothing", () => {
  expect(typed(outcome(0, 20), "1", "5", "Backspace")).toBe("1");
  expect(afterKey(outcome(0, 5), "3", "a")).toBeUndefined();
});
