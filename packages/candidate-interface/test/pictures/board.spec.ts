/** When the score board asks for its results, and what it then shows. */
import { expect, test } from "@playwright/test";
import { refusal } from "@provatia/platform-testing/stand-in";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { expectPage, PAGES, tellHidden } from "../page.ts";
import { answerWith, board } from "./stand-in.ts";

/**
 * platform/score-board#Board left open in a hidden tab
 * platform/score-board#Board turned off
 */
test("a board asks for nothing while hidden and again once shown, and says when it was turned off, showing no value", async ({
  page,
}) => {
  const path = "GET /v1/score-boards/exm_1";
  let readings = 0;
  let isOff = false;
  await answerWith(page, {
    [path]: () => {
      readings += 1;
      return isOff ? refusal(404, "not_found") : board(4);
    },
  });
  await page.clock.install();
  await page.goto(`${PAGES}board.html#exm_1`);
  await expect(page.getByRole("rowheader")).toHaveCount(4);
  await page.clock.runFor(10_000);
  await expect.poll(() => readings).toBe(2);

  await page.evaluate(tellHidden, true);
  await page.clock.runFor(600_000);
  expect(readings).toBe(2);
  isOff = true;
  await page.evaluate(tellHidden, false);

  await expectPage(page, BOARD_STRINGS.en.gone.title);
  expect(readings).toBe(3);
  await expect(page.getByRole("table")).toHaveCount(0);
});

test("a board that is not read says so beside what it showed, and is read again", async ({
  page,
}) => {
  let readings = 0;
  await answerWith(page, {
    "GET /v1/score-boards/exm_1": () => {
      readings += 1;
      return readings === 2
        ? refusal(503, "temporarily_unavailable")
        : board(4);
    },
  });
  await page.clock.install();
  await page.goto(`${PAGES}board.html#exm_1`);
  const unavailable = page.getByText(BOARD_STRINGS.en.unavailable);
  await expect(page.getByRole("rowheader")).toHaveCount(4);
  await page.clock.runFor(10_000);
  await expect(unavailable).toBeVisible();
  await expect(page.getByRole("rowheader")).toHaveCount(4);

  await page.clock.runFor(10_000);

  await expect(unavailable).toHaveCount(0);
  expect(readings).toBe(3);
});

test("an address corrected in the tab of the board shows the board that it names now", async ({
  page,
}) => {
  await answerWith(page, {
    "GET /v1/score-boards/exm_l": refusal(404, "not_found"),
    "GET /v1/score-boards/exm_1": board(4),
  });
  await page.goto(`${PAGES}board.html#exm_l`);
  await expectPage(page, BOARD_STRINGS.en.gone.title);

  await page.goto(`${PAGES}board.html#exm_1`);

  await expect(page.getByRole("rowheader")).toHaveCount(4);
});
