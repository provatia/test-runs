import { expect, test } from "vitest";

import { labelOf } from "../../../src/interactions/choice-labels.ts";

/** The labels of the choices at `places` in an interaction of `classes`. */
function labels(classes: string, ...places: readonly number[]) {
  const interaction = document.createElement("div");
  interaction.className = classes;
  return places.map((place) => labelOf(interaction, place));
}

test("a label class numbers the choices in its style, past the last letter with two", () => {
  expect(labels("qti-labels-decimal", 1, 10)).toEqual(["1.", "10."]);
  expect(labels("qti-labels-lower-alpha", 1, 2, 26, 27, 28)).toEqual([
    "a.",
    "b.",
    "z.",
    "aa.",
    "ab.",
  ]);
  expect(labels("qti-labels-upper-alpha", 3, 702, 703)).toEqual([
    "C.",
    "ZZ.",
    "AAA.",
  ]);
  expect(labels("qti-labels-cjk-ideographic", 1, 9, 10, 11, 20, 99)).toEqual([
    "一.",
    "九.",
    "十.",
    "十一.",
    "二十.",
    "九十九.",
  ]);
});

test("a suffix class follows the number, a full stop without one", () => {
  const suffixes = ["period", "parenthesis", "none"].map((suffix) =>
    labels(`qti-labels-decimal qti-labels-suffix-${suffix}`, 1),
  );
  expect(suffixes).toEqual([["1."], ["1)"], ["1"]]);
});

test("without a label class, or with qti-labels-none, a choice has no label", () => {
  expect(labels("", 1)).toEqual([undefined]);
  expect(labels("qti-labels-none qti-labels-suffix-period", 1)).toEqual([
    undefined,
  ]);
});
