import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage, PAGES } from "../page.ts";
import {
  answerFirst,
  CANDIDATE_NAME,
  enterCode,
  entryOf,
  pressStart,
  publishedExamination,
  test,
} from "./support.ts";

/**
 * platform/candidate-interface#Board told before the start
 * platform/candidate-interface#Own row found from the result
 * platform/score-board#Value read by a screen reader
 */
test("the start page tells the candidate their number and the board, whose row the result leads to and whose headers name each value", async ({
  page,
}) => {
  const examination = await publishedExamination("score", {
    admitted_by: "automatic",
    results_released: "at_completion",
    score_board: true,
  });
  const number = String((await entryOf(examination)).entry_number);
  await enterCode(page, examination.accessCode);
  await expect(page.getByText(ENGLISH.scoreBoard.told(number))).toBeVisible();
  await expect(
    page.getByRole("link", { name: /board\.html#/ }),
  ).toHaveAttribute(
    "href",
    new RegExp(`${PAGES}board\\.html#${examination.id}$`),
  );

  await pressStart(page);
  await answerFirst(page);
  await endTest(page);
  await expect(
    page.getByText(ENGLISH.scoreBoard.yourNumber(number), { exact: true }),
  ).toBeVisible();
  await page.getByRole("link", { name: ENGLISH.scoreBoard.toBoard }).click();

  await expectPage(page, examination.title);
  const row = page.getByRole("row", { name: new RegExp(`^${number}\\b`) });
  await expect(row.getByRole("rowheader")).toHaveText(number);
  await expect(row.getByRole("cell")).toHaveText(["1"]);
  await expect(page.getByRole("columnheader")).toHaveText([
    BOARD_STRINGS.en.number,
    new RegExp(`^\\s*${ENGLISH.result.score}\\s+of 12\\s*$`),
  ]);
  await expect(page.getByText(CANDIDATE_NAME)).toHaveCount(0);
  await expect(page.getByText(examination.reference)).toHaveCount(0);
});
