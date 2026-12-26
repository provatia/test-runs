import { expect, test } from "vitest";

import { ON_ONE_LINE } from "../../../src/content/formula-on-one-line.ts";
import { textAlternativeOf } from "../../../src/interactions/text-alternative.ts";

import FORMULAS from "../../../../../crates/provatia-authoring/tests/formulas.json" with { type: "json" };

test("a formula and a script are written on one line as the assessment platform writes them in a title", () => {
  const written = FORMULAS.map(({ formula }) =>
    textAlternativeOf(
      new DOMParser().parseFromString(`<p>${formula}</p>`, "application/xml")
        .documentElement,
      ON_ONE_LINE,
    ),
  );
  expect(written).toEqual(FORMULAS.map(({ line }) => line));
});
