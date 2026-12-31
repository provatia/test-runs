/** Numbers among the answers of a result, and among what traces its score. */
import { expect, test } from "vitest";

import {
  shownText,
  ValueList,
} from "../../../../../src/screens/examinations/results/values.tsx";
import { showScreen } from "../../../../support.tsx";

/** platform/staff-interface/results#Answer wrong in the fourth decimal */
test("a number that was typed is shown with each of its decimals", () => {
  const typed = [0.0821, 0.0823, 0.0004, 12.5];
  expect(typed.map((float) => shownText({ base: { float } }, "id"))).toEqual([
    "0,0821",
    "0,0823",
    "0,0004",
    "12,5",
  ]);
});

/** platform/staff-interface/results#Long number wrong in its last digit */
test("a whole number of 16 digits is shown with each of them", () => {
  const typed = [3273012345670001, 3273012345670002];
  expect(typed.map((float) => shownText({ base: { float } }, "id"))).toEqual([
    "3.273.012.345.670.001",
    "3.273.012.345.670.002",
  ]);
});

test("what traces a score is shown with each of its decimals, and without what adding them left", () => {
  const { host } = showScreen(
    <ValueList
      attempt="att_1"
      values={{
        ABILITY: { base: { float: -1.2345 } },
        RAW: { list: { float: [0.1 + 0.2, 1234.5] } },
      }}
    />,
  );
  expect(host.textContent).toBe("ABILITY -1.2345RAW 0.31,234.5");
});
