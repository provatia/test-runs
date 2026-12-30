/**
 * The candidate pages of an examination taken in Safe Exam Browser: what an
 * ordinary browser is told before the opening, and an attempt taken where the
 * browser's JavaScript API gives the hashes of its keys, as Safe Exam Browser
 * for macOS does. No test runs the browser itself: the API is given to the
 * page as the developer page "Config Key" of Safe Exam Browser describes it.
 */
import { createHash } from "node:crypto";

import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import type { Examination } from "@provatia/platform-client";
import { listBrowserExamKeys } from "@provatia/platform-testing/examinations";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { waysOutOf } from "@provatia/player-testing/ways-out";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage, PAGES } from "../page.ts";
import {
  CANDIDATE_NAME,
  enterCode,
  publishedExamination,
  type PublishedExamination,
  startAttempt,
  test,
  withinPages,
} from "./support.ts";

/** A Browser Exam Key of the tests: the SHA-256 of `browser`. */
const BROWSER_EXAM_KEY =
  "d4c3e8a11256ab82a4fc72560eb4a2b0e87bad820c290dd9b03616de240aa6db";
/** The key of another configuration, or of another version. */
const OTHER_KEY = "0".repeat(64);

/** An examination taken in the browser of that key. */
const TAKEN_IN_IT = {
  safe_exam_browser: true,
  browser_exam_keys: [BROWSER_EXAM_KEY],
};

/** The SHA-256, in lower-case hexadecimal, of `address` followed by `key`. */
function hash(address: string, key: string): string {
  return createHash("sha256").update(`${address}${key}`).digest("hex");
}

/** The Config Key of `examination`, published. */
async function configKeyOf({
  id,
}: Pick<PublishedExamination, "id">): Promise<string> {
  const { config_key: configKey } = await asStaff<Examination>(
    "GET",
    `/v1/examinations/${id}`,
  );
  if (configKey === undefined) {
    throw new Error("the published examination has no Config Key");
  }
  return configKey;
}

/**
 * Has `page` be read in Safe Exam Browser, open with the configuration whose
 * Config Key is `configKey`, which computes `browserExamKey`. It gives the
 * hashes of both for the entry page, at `loaded`, 300 ms after a page began.
 */
async function readInSafeExamBrowser(
  page: Page,
  loaded: string,
  configKey: string,
  browserExamKey: string,
): Promise<void> {
  await page.addInitScript(
    (hashes) => {
      const security = { configKey: "", browserExamKey: "" };
      Object.assign(globalThis, { SafeExamBrowser: { security } });
      setTimeout(() => Object.assign(security, hashes), 300);
    },
    {
      configKey: hash(loaded, configKey),
      browserExamKey: hash(loaded, browserExamKey),
    },
  );
}

/** platform/safe-exam-browser#Before the opening */
test("an access code entered before the opening is told the time, with no link", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    ...TAKEN_IN_IT,
    opens_at: new Date(Date.now() + 1_200_000).toISOString(),
  });

  await enterCode(page, examination.accessCode);

  await expect(page.locator(".provatia-notice")).toContainText(
    "Your turn is from",
  );
  await expect(
    page.getByRole("link", { name: ENGLISH.entry.openSafeExamBrowser }),
  ).toHaveCount(0);
});

/** platform/safe-exam-browser#Browser open for another examination */
test("a Safe Exam Browser open for another examination says so, and offers no link", async ({
  page,
  baseURL,
}) => {
  const examination = await publishedExamination("nothing", TAKEN_IN_IT);
  const loaded = new URL(PAGES, baseURL).href;
  await readInSafeExamBrowser(page, loaded, OTHER_KEY, BROWSER_EXAM_KEY);

  await enterCode(page, examination.accessCode);

  await expect(page.getByText(ENGLISH.entry.otherConfiguration)).toBeVisible();
  await expect(page.getByRole("link")).toHaveCount(0);
});

/** platform/safe-exam-browser#Version whose key is not listed */
test("a Safe Exam Browser of a version that is not listed says so, offers no link, and enters by the same code once it is", async ({
  page,
  baseURL,
}) => {
  const examination = await publishedExamination("nothing", TAKEN_IN_IT);
  const loaded = new URL(PAGES, baseURL).href;
  const configKey = await configKeyOf(examination);
  await readInSafeExamBrowser(page, loaded, configKey, OTHER_KEY);

  await enterCode(page, examination.accessCode);

  await expect(page.getByText(ENGLISH.entry.otherVersion)).toBeVisible();
  await expect(page.getByRole("link")).toHaveCount(0);
  await listBrowserExamKeys(examination.id, [BROWSER_EXAM_KEY, OTHER_KEY]);
  await page.getByRole("button", { name: ENGLISH.entry.retry }).click();
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));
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
    ...TAKEN_IN_IT,
    results_released: "at_completion",
    score_board: true,
  });
  const configKey = await configKeyOf(examination);
  const loaded = new URL(PAGES, baseURL).toString();
  await readInSafeExamBrowser(page, loaded, configKey, BROWSER_EXAM_KEY);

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
