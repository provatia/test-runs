/** When the score board asks for its results, and what it then shows. */
import { expect, type Page, test } from "@playwright/test";
import { refusal } from "@provatia/platform-testing/stand-in";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { expectPage, PAGES } from "../page.ts";
import { answerWith, board } from "./stand-in.ts";

/** Has `page` tell its document that its tab is hidden, or shown again. */
async function setHidden(page: Page, isHidden: boolean): Promise<void> {
  await page.evaluate(
    (state) => {
      Object.defineProperty(document, "visibilityState", {
        configurable: true,
        get: () => state,
      });
      document.dispatchEvent(new Event("visibilitychange"));
    },
    isHidden ? "hidden" : "visible",
  );
}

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

  await setHidden(page, true);
  await page.clock.runFor(600_000);
  expect(readings).toBe(2);
  isOff = true;
  await setHidden(page, false);

  await expectPage(page, BOARD_STRINGS.en.gone.title);
  expect(readings).toBe(3);
  await expect(page.getByRole("table")).toHaveCount(0);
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
