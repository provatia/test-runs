/**
 * The candidate pages of an examination taken in Safe Exam Browser: what an
 * ordinary browser is told, and an attempt taken where the browser's
 * JavaScript API gives the hashes of its keys, as Safe Exam Browser for
 * macOS does. No test runs the browser itself: the API is given to the page
 * as the developer page "Config Key" of Safe Exam Browser describes it.
 */
import { createHash } from "node:crypto";

import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";
import type { Examination } from "@provatia/platform-client";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { waysOutOf } from "@provatia/browser-testing/ways-out";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import {
  enterCode,
  entryOf,
  expectPage,
  PAGES,
  publishedExamination,
  type PublishedExamination,
  startAttempt,
  test,
  withinPages,
} from "./support.ts";

/** The English strings of the pages. */
const { strings: STRINGS } = ENGLISH;

/** A Browser Exam Key of the tests: the SHA-256 of `browser`. */
const BROWSER_EXAM_KEY =
  "d4c3e8a11256ab82a4fc72560eb4a2b0e87bad820c290dd9b03616de240aa6db";

/** The SHA-256, in lower-case hexadecimal, of `address` followed by `key`. */
function hash(address: string, key: string): string {
  return createHash("sha256").update(`${address}${key}`).digest("hex");
}

/** platform/safe-exam-browser#Code entered in an ordinary browser */
test("an access code entered in an ordinary browser is answered with the link that opens Safe Exam Browser", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    browserExamKeys: [BROWSER_EXAM_KEY],
  });

  await enterCode(page, examination.accessCode);

  await expect(page.locator(".provatia-notice")).toHaveText(
    STRINGS.entry.safeExamBrowser,
  );
  const opening = page.getByRole("link", {
    name: STRINGS.entry.openSafeExamBrowser,
  });
  // The pages of the tests are served over http, opened as seb://.
  await expect(opening).toHaveAttribute(
    "href",
    /^seb:\/\/127\.0\.0\.1:\d+\/v1\/safe-exam-browser-configurations\/[^/]+$/,
  );
  await expect(
    page.getByText(STRINGS.entry.withoutSafeExamBrowser),
  ).toBeVisible();
  expect((await entryOf(examination)).state).toBe("absent");
});

/** platform/safe-exam-browser#Before the opening */
test("an access code entered before the opening is told the time, with no link", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    opensAt: new Date(Date.now() + 1_200_000),
    browserExamKeys: [BROWSER_EXAM_KEY],
  });

  await enterCode(page, examination.accessCode);

  await expect(page.locator(".provatia-notice")).toContainText(
    "This examination opens on",
  );
  await expect(
    page.getByRole("link", { name: STRINGS.entry.openSafeExamBrowser }),
  ).toHaveCount(0);
});

/**
 * An examination taken in Safe Exam Browser, published with `differences`,
 * whose page `page` shows as the browser for macOS, whose JavaScript API
 * gives the hashes of its keys for the address of the candidate pages.
 */
async function inSafeExamBrowser(
  page: Page,
  baseURL: string | undefined,
  differences: Parameters<typeof publishedExamination>[1] = {},
): Promise<{
  readonly examination: PublishedExamination;
  readonly loaded: string;
}> {
  const examination = await publishedExamination(
    differences.resultsReleased === undefined ? "nothing" : "score",
    { ...differences, browserExamKeys: [BROWSER_EXAM_KEY] },
  );
  const { config_key: configKey } = await asStaff<Examination>(
    "GET",
    `/v1/examinations/${examination.id}`,
  );
  if (configKey === undefined) {
    throw new Error("the published examination has no Config Key");
  }
  const loaded = new URL(PAGES, baseURL).toString();
  await page.addInitScript(
    (security) => {
      Object.assign(globalThis, { SafeExamBrowser: { security } });
    },
    {
      configKey: hash(loaded, configKey),
      browserExamKey: hash(loaded, BROWSER_EXAM_KEY),
    },
  );
  return { examination, loaded };
}

/**
 * Takes the attempt of `examination` on `page` to its end: enters, waits,
 * is admitted, starts, answers the first question, and ends.
 */
async function taken(
  page: Page,
  examination: PublishedExamination,
): Promise<void> {
  await startAttempt(page, examination);
  const saved = page.waitForResponse(
    (response) =>
      response.request().method() === "POST" &&
      response.url().endsWith("/responses"),
  );
  await page.getByRole("radio").first().check();
  expect((await saved).status()).toBe(200);
  await endTest(page);
}

/**
 * kernel/safe-exam-browser#Browser on macOS without headers
 * platform/safe-exam-browser#Browser left at the end
 * platform/safe-exam-browser#Pages of an attempt read for links
 */
test("a candidate in Safe Exam Browser for macOS enters, waits, answers, ends, and is offered to leave the browser, through pages whose links stay in the candidate interface", async ({
  page,
  baseURL,
  waysOut,
}) => {
  const { examination, loaded } = await inSafeExamBrowser(page, baseURL, {
    resultsReleased: "at_completion",
    scoreBoard: true,
  });

  await taken(page, examination);

  await expectPage(page, STRINGS.end.allSaved(STRINGS.end.ended));
  await expect(
    page.getByRole("link", { name: BOARD_STRINGS.en.toBoard }),
  ).toBeVisible();
  const leave = page.getByRole("link", {
    name: STRINGS.end.quitSafeExamBrowser,
  });
  await expect(leave).toHaveAttribute("href", "quit.html");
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

/** platform/safe-exam-browser#Choice still open */
test("the link that leaves Safe Exam Browser is offered once the candidate has kept or cancelled the result", async ({
  page,
  baseURL,
}) => {
  const { examination } = await inSafeExamBrowser(page, baseURL, {
    resultsReleased: "at_completion",
    candidatesMayCancel: true,
  });

  await taken(page, examination);

  const keep = page.getByRole("button", { name: STRINGS.choice.keep });
  await expect(keep).toBeVisible();
  const leave = page.getByRole("link", {
    name: STRINGS.end.quitSafeExamBrowser,
  });
  await expect(leave).toHaveCount(0);
  await keep.click();
  await expect(leave).toBeVisible();
});
