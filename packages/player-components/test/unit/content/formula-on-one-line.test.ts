import { expect, test } from "vitest";

import { textAlternativeOf } from "../../../src/interactions/text-alternative.ts";

import FORMULAS from "../../../../../crates/provatia-authoring/tests/formulas.json" with { type: "json" };

test("a formula and a script are written on one line as the assessment platform writes them in a title", () => {
  const written = FORMULAS.map(({ formula }) =>
    textAlternativeOf(
      new DOMParser().parseFromString(`<p>${formula}</p>`, "application/xml")
        .documentElement,
    ),
  );
  expect(written).toEqual(FORMULAS.map(({ line }) => line));
});
