import { expect, test } from "vitest";

import type { Language } from "../../../src/locales/locale.ts";
import { SCORE_STRINGS } from "../../../src/locales/score.ts";
import {
  measureAmong,
  measureOf,
  outcomeLabel,
  shownValue,
} from "../../../src/page/outcome-value.ts";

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

/** platform/results-release#Score on a scale from 31 to 68 */
test("a value is one of its maximum, or on a scale that does not begin at 0", () => {
  expect(measureOf({ maximum: 1500 }, "en")).toBe("of 1,500");
  expect(measureOf({ minimum: 31, maximum: 68 }, "en")).toBe(
    "on a scale from 31 to 68",
  );
  expect(measureOf({ minimum: 31, maximum: 68 }, "id")).toBe(
    "pada skala 31 sampai 68",
  );
  expect(measureOf({}, "en")).toBe("");
});

/** platform/cohort-scoring#Score among two */
test("a standardised score says how many candidates it compares", () => {
  expect(measureAmong({ maximum: 1000, compared_with: 2 }, "en")).toBe(
    "of 1,000 among 2 candidates",
  );
  expect(measureAmong({ compared_with: 1 }, "en")).toBe("among 1 candidate");
  expect(measureAmong({ compared_with: 1200 }, "id")).toBe(
    "di antara 1.200 peserta",
  );
});

/** platform/test-assembly#Section below its least score */
test("a value that has to be reached says from what on it passes", () => {
  expect(measureOf({ maximum: 10, pass_score: 6 }, "en")).toBe(
    "of 10 (6 to pass)",
  );
  expect(measureOf({ pass_score: 6 }, "id")).toBe("(batas lulus 6)");
});
