/** The marks of a response, as staff read them beside its score. */
import type { Mark } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { Marks } from "../../../../../src/screens/examinations/results/marks.tsx";
import { showScreen } from "../../../../support.tsx";

const WORDS = EXAMINATIONS.results;

const COUNTED: Mark = {
  id: "mrk_1",
  marked_by: "stf_ani",
  marked_at: "2027-01-17T02:00:00Z",
  values: { SCORE: 3 },
};

/** The rows of the table of `marks`, each cell's text, its columns' first. */
async function rowsOf(marks: readonly Mark[]): Promise<readonly string[][]> {
  const { host } = showScreen(
    <Marks
      question="Question 3"
      given={{
        response: "rsp_1",
        examination: "exm_1",
        state: "settled",
        marks: [...marks],
        corrections: [],
      }}
      labels={{ LANGUAGE: "Language" }}
      names={new Map()}
      heading="h2"
    />,
  );
  const rows = () => [...host.querySelectorAll("tr")];
  await expect.poll(rows).toHaveLength(marks.length + 1);
  return rows().map((row) => [...row.cells].map((cell) => cell.innerText));
}

/**
 * platform/marking#Mark that a rescoring has put outside the range
 * platform/staff-interface/results#Mark its marker changed
 */
test("a mark that a rescoring has put outside the range and one that its marker changed are said not to count, and no column says so where each counts", async () => {
  const refused = {
    ...COUNTED,
    id: "mrk_2",
    values: { SCORE: 5 },
    refused: "5 exceeds the declared maximum 4",
  };
  const replaced = {
    ...COUNTED,
    id: "mrk_3",
    replaced_at: "2027-01-17T02:02:00Z",
  };

  const [columns, ...rows] = await rowsOf([refused, replaced, COUNTED]);
  expect(columns?.at(-1)).toBe(WORDS.doesNotCount);
  expect(rows.map((row) => row.at(-1))).toEqual([
    WORDS.outsideRange,
    WORDS.changedByMarker,
    "",
  ]);

  const [allCount] = await rowsOf([COUNTED]);
  expect(allCount).not.toContain(WORDS.doesNotCount);
});

/** platform/staff-interface/results#Essay of two criteria */
test("the marks of an essay of two criteria stand under what each criterion means", async () => {
  const [columns] = await rowsOf([
    { ...COUNTED, values: { SCORE: 3, LANGUAGE: 2 } },
  ]);
  expect(columns).toContain("Language");
  expect(columns).not.toContain("LANGUAGE");
});
