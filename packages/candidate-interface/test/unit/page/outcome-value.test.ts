import { expect, test } from "vitest";

import type { Language } from "../../../src/locales/locale.ts";
import { SCORE_STRINGS } from "../../../src/locales/score.ts";
import { outcomeLabel, shownValue } from "../../../src/page/outcome-value.ts";

/** platform/test-assembly#Pass mark without a label */
test("whether a candidate passed is named in their language where the test names it in none", () => {
  const read = (language: Language) => [
    outcomeLabel({ identifier: "PASS" }, SCORE_STRINGS[language]),
    shownValue({ base: { boolean: true } }, language),
  ];
  expect(read("id")).toEqual(["Lulus", "Ya"]);
  expect(read("en")).toEqual(["Passed", "Yes"]);
  expect(outcomeLabel({ identifier: "SCORE" }, SCORE_STRINGS.en)).toBe("Score");
});
