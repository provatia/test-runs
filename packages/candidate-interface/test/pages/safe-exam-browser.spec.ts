/**
 * The candidate pages of an examination taken in Safe Exam Browser: what an
 * ordinary browser is told before the opening, and an attempt taken where the
 * browser's JavaScript API gives the hashes of its keys, as Safe Exam Browser
 * for macOS does. No test runs the browser itself: the API is given to the
 * page as the developer page "Config Key" of Safe Exam Browser describes it.
 */
import { createHash } from "node:crypto";

import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import type { Examination } from "@provatia/platform-client";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { waysOutOf } from "@provatia/player-testing/ways-out";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage, PAGES } from "../page.ts";
import {
  enterCode,
  publishedExamination,
  startAttempt,
  test,
  withinPages,
} from "./support.ts";

/** A Browser Exam Key of the tests: the SHA-256 of `browser`. */
const BROWSER_EXAM_KEY =
  "d4c3e8a11256ab82a4fc72560eb4a2b0e87bad820c290dd9b03616de240aa6db";

/** The SHA-256, in lower-case hexadecimal, of `address` followed by `key`. */
function hash(address: string, key: string): string {
  return createHash("sha256").update(`${address}${key}`).digest("hex");
}

/** platform/safe-exam-browser#Before the opening */
test("an access code entered before the opening is told the time, with no link", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    opens_at: new Date(Date.now() + 1_200_000).toISOString(),
    safe_exam_browser: true,
    browser_exam_keys: [BROWSER_EXAM_KEY],
  });

  await enterCode(page, examination.accessCode);

  await expect(page.locator(".provatia-notice")).toContainText(
    "Your turn is from",
  );
  await expect(
    page.getByRole("link", { name: ENGLISH.entry.openSafeExamBrowser }),
  ).toHaveCount(0);
});

/** platform/safe-exam-browser#Code entered in another Safe Exam Browser */
test("a candidate in a Safe Exam Browser whose keys the examination does not list is told so, with no link", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    safe_exam_browser: true,
    browser_exam_keys: [BROWSER_EXAM_KEY],
  });
  await page.addInitScript(() => {
    const security = {
      configKey: "0".repeat(64),
      browserExamKey: "0".repeat(64),
    };
    Object.assign(globalThis, { SafeExamBrowser: { security } });
  });

  await enterCode(page, examination.accessCode);

  await expect(page.locator(".provatia-notice")).toHaveText(
    ENGLISH.entry.otherSafeExamBrowser,
  );
  await expect(page.getByRole("link")).toHaveCount(0);
});

/**
 * kernel/safe-exam-browser#Browser on macOS without headers
 * platform/safe-exam-browser#Page loaded again on macOS
 * platform/safe-exam-browser#Browser left at the end
 * platform/safe-exam-browser#Browser left from the result
 * platform/safe-exam-browser#Pages of an attempt read for links
 */
test("a candidate in Safe Exam Browser for macOS enters, waits, answers, loads the page again, ends, reviews, and is offered to leave the browser, through pages whose links stay in the candidate interface", async ({
  page,
  baseURL,
  waysOut,
}) => {
  const examination = await publishedExamination("score_and_responses", {
    results_released: "at_completion",
    score_board: true,
    safe_exam_browser: true,
    browser_exam_keys: [BROWSER_EXAM_KEY],
  });
  const { config_key: configKey } = await asStaff<Examination>(
    "GET",
    `/v1/examinations/${examination.id}`,
  );
  if (configKey === undefined) {
    throw new Error("the published examination has no Config Key");
  }
  const loaded = new URL(PAGES, baseURL).toString();
  await page.addInitScript(
    (hashes) => {
      const security = { configKey: "", browserExamKey: "" };
      Object.assign(globalThis, { SafeExamBrowser: { security } });
      setTimeout(() => Object.assign(security, hashes), 300);
    },
    {
      configKey: hash(loaded, configKey),
      browserExamKey: hash(loaded, BROWSER_EXAM_KEY),
    },
  );

  await startAttempt(page, examination);
  const saved = page.waitForResponse(
    (response) =>
      response.request().method() === "POST" &&
      response.url().endsWith("/responses"),
  );
  await page.getByRole("radio").first().check();
  expect((await saved).status()).toBe(200);
  await page.reload();
  await expect(page.getByRole("radio").first()).toBeChecked();
  await endTest(page);

  await expectPage(page, ENGLISH.end.allSaved(ENGLISH.end.ended));
  await expect(
    page.getByRole("link", { name: BOARD_STRINGS.en.toBoard }),
  ).toBeVisible();
  const leave = page.getByRole("link", {
    name: ENGLISH.end.quitSafeExamBrowser,
  });
  await expect(leave).toHaveAttribute("href", "quit.html");
  await page.getByRole("button", { name: ENGLISH.result.review }).click();
  await expectPage(page, ENGLISH.review.title);
  await page.getByRole("button", { name: ENGLISH.review.toResult }).click();
  await expectPage(page, examination.title);
  await expect(leave).toBeVisible();
  // Every link each page offered, recorded as the page rendered it: the
  // board's, on the start page and beside the result, and the quit link.
  const board = new URL(`board.html#${examination.id}`, loaded).href;
  const quit = new URL("quit.html", loaded).href;
  expect(new Set(waysOut.map(({ address }) => address))).toEqual(
    new Set([board, quit]),
  );
  expect(waysOutOf(waysOut, withinPages(baseURL))).toEqual([]);
  const boardPage = await page.context().newPage();
  await boardPage.goto(board);
  await expectPage(boardPage, examination.title);
  await leave.click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "The examination is over.",
  );
});
