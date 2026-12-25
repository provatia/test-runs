import { expect, test } from "vitest";

import { formulaOnOneLine } from "../../../src/content/formula-on-one-line.ts";

import FORMULAS from "../../../../../crates/provatia-authoring/tests/formulas.json" with { type: "json" };

test("a formula is written on one line as the assessment platform writes it in a title", () => {
  const written = FORMULAS.map(({ formula }) => {
    const { documentElement } = new DOMParser().parseFromString(
      formula,
      "application/xml",
    );
    return formulaOnOneLine(documentElement).replaceAll(/\s+/g, " ").trim();
  });
  expect(written).toEqual(FORMULAS.map(({ line }) => line));
});
