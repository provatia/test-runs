import { expect, test } from "vitest";

import type { Language } from "../../../src/locales/locale.ts";
import { SCORE_STRINGS } from "../../../src/locales/score.ts";
import {
  outcomeLabel,
  rangeOf,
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
  expect(rangeOf({ maximum: 1500 }, "en")).toBe("of 1,500");
  expect(rangeOf({ minimum: 31, maximum: 68 }, "en")).toBe(
    "on a scale from 31 to 68",
  );
  expect(rangeOf({ minimum: 31, maximum: 68 }, "id")).toBe(
    "pada skala 31 sampai 68",
  );
  expect(rangeOf({}, "en")).toBeUndefined();
});
