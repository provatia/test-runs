import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { checkScreen, reach } from "@provatia/platform-testing/screen-check";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import {
  CANDIDATE_NAME,
  enterCode,
  entryOf,
  expectPage,
  PAGES,
  pressStart,
  publishedExamination,
  type PublishedExamination,
  test,
} from "./support.ts";

/** The English strings of the pages. */
const { strings: STRINGS } = ENGLISH;

/**
 * An examination admitted automatically whose results are released as each
 * attempt ends, with its score board on.
 */
function withBoard(): Promise<PublishedExamination> {
  return publishedExamination("score", {
    admittedBy: "automatic",
    resultsReleased: "at_completion",
    scoreBoard: true,
  });
}

/** The number of the entry of `examination`, as the pages write it. */
async function numberOf(examination: PublishedExamination): Promise<string> {
  const { entry_number: number } = await entryOf(examination);
  if (number === undefined) {
    throw new Error("a published examination numbers its entries");
  }
  return String(number);
}

/** The address of the score board of `examination`. */
function boardOf({ id }: PublishedExamination): string {
  return `${PAGES}board.html#${id}`;
}

/**
 * The candidate of `page` takes `examination`, answers the first item
 * rightly, ends, and reads the result released.
 */
async function take(
  page: Page,
  examination: PublishedExamination,
): Promise<void> {
  await enterCode(page, examination.accessCode);
  await pressStart(page);
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await endTest(page);
  await expectPage(page, STRINGS.end.allSaved(STRINGS.end.ended));
  // The result is shown once it is released, and the board has its row.
  await expect(page.locator(".score")).toBeVisible();
}

/** The requests `page` makes of the score board, as they are made. */
function boardReadings(page: Page): string[] {
  const readings: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("/v1/score-boards/")) {
      readings.push(request.url());
    }
  });
  return readings;
}

/**
 * platform/candidate-interface#Board told before the start
 * platform/candidate-interface#Own row found from the result
 * platform/score-board#Value read by a screen reader
 */
test("the start page tells the candidate their number and the board, whose row the result leads to and whose headers name each value", async ({
  page,
}) => {
  const examination = await withBoard();
  const number = await numberOf(examination);
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.start.heading(CANDIDATE_NAME));
  await expect(page.getByText(BOARD_STRINGS.en.told(number))).toBeVisible();
  const address = page.getByRole("link", { name: /board\.html#/ });
  await expect(address).toHaveAttribute(
    "href",
    new RegExp(`${boardOf(examination)}$`),
  );

  await pressStart(page);
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await endTest(page);
  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);
  await expect(
    page.getByText(BOARD_STRINGS.en.yourNumber(number), { exact: true }),
  ).toBeVisible();
  await page.getByRole("link", { name: BOARD_STRINGS.en.toBoard }).click();

  await expectPage(page, examination.title);
  await expect(page.getByRole("heading", { level: 1 })).toHaveAttribute(
    "lang",
    "",
  );
  const row = page.getByRole("row", { name: new RegExp(`^${number}\\b`) });
  await expect(row.getByRole("rowheader")).toHaveText(number);
  await expect(row.getByRole("cell")).toHaveText(["1"]);
  await expect(page.getByRole("columnheader")).toHaveText([
    BOARD_STRINGS.en.number,
    /^\s*Score\s+of 12\s*$/,
  ]);
  await expect(page.getByText(CANDIDATE_NAME)).toHaveCount(0);
  await expect(page.getByText(examination.reference)).toHaveCount(0);
  await reach(page, page.getByRole("region", { name: examination.title }));
  await checkScreen(page, { pages: STRINGS, board: BOARD_STRINGS.en }, [
    examination.title,
    number,
    "1",
    "12",
  ]);
});

/**
 * platform/score-board#Board left open in a hidden tab
 * platform/score-board#Board turned off
 */
test("a board asks for nothing while hidden and again once shown, and says when it was turned off, showing no value", async ({
  page,
}) => {
  const examination = await withBoard();
  const number = await numberOf(examination);
  await take(page, examination);
  await page.clock.install();
  const readings = boardReadings(page);
  await page.goto(boardOf(examination));
  await expect(page.getByRole("rowheader", { name: number })).toBeVisible();
  const read = readings.length;
  await page.clock.runFor(10_000);
  await expect.poll(() => readings.length).toBe(read + 1);

  await page.evaluate(() => {
    Object.defineProperty(document, "visibilityState", {
      configurable: true,
      get: () => "hidden",
    });
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await page.clock.runFor(600_000);
  expect(readings).toHaveLength(read + 1);
  await asStaff("PATCH", `/v1/examinations/${examination.id}`, {
    score_board: false,
  });
  const row = page.getByRole("rowheader", { name: number });
  await page.evaluate(() => {
    Object.defineProperty(document, "visibilityState", {
      configurable: true,
      get: () => "visible",
    });
    document.dispatchEvent(new Event("visibilitychange"));
  });

  await expect.poll(() => readings.length).toBe(read + 2);
  await expectPage(page, BOARD_STRINGS.en.gone.title);
  await expect(row).toHaveCount(0);
  await expect(page.getByRole("table")).toHaveCount(0);
});

/** platform/score-board#Board in Indonesian */
test.describe("with a browser that prefers Indonesian", () => {
  test.use({ locale: "id-ID" });

  test("a board is in Indonesian, its title in a language not stated", async ({
    page,
  }) => {
    const examination = await withBoard();
    await page.goto(boardOf(examination));

    await expectPage(page, examination.title);
    await expect(page.locator("html")).toHaveAttribute("lang", "id");
    await expect(page.getByRole("heading", { level: 1 })).toHaveAttribute(
      "lang",
      "",
    );
    await expect(page.getByText(BOARD_STRINGS.id.empty)).toBeVisible();
    await checkScreen(
      page,
      { pages: INDONESIAN.strings, board: BOARD_STRINGS.id },
      [examination.title],
    );
  });
});
