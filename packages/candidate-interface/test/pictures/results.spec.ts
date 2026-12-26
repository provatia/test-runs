/** What a candidate reads and does with a result, at the end and after it. */
import { expect, type Page, test } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import { reach } from "@provatia/platform-testing/screen-check";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import { correction, generate } from "lean-qr";
import { toSvgDataURL } from "lean-qr/extras/svg";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { COMMENT_STRINGS } from "../../src/locales/comments.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage } from "../page.ts";
import {
  ADMITTED,
  admitted,
  answerWith,
  COMMENTED,
  COMPLETED,
  endedBy,
  OFFERED,
  PRACTISED,
  released,
  REPORT,
  RESULT,
  REVIEWED,
} from "./stand-in.ts";
import { opening, show, WITH_CODE } from "./states.ts";

/** The button `name` of `page`. */
const buttonOf = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

/**
 * platform/candidate-interface#Comment that holds markup
 * platform/candidate-interface#Comment before a correction
 */
test("a marker's comment stands as it was typed under its question, and says when the score was corrected after it", async ({
  page,
}) => {
  await answerWith(page, released([COMMENTED]));
  await page.goto(WITH_CODE);
  const { commentOn: labelOf, correctedSince } = COMMENT_STRINGS.en;
  const commentOn = (question: string) =>
    page.locator(".comment").filter({ hasText: labelOf(question) });
  const written = commentOn("3").locator("[lang]");
  await expect(written).toBeVisible();
  expect(await written.innerText()).toBe("Use <b>more</b> detail\nSee line 2.");
  await expect(commentOn("3")).not.toContainText(correctedSince);
  await expect(commentOn("4")).toContainText(correctedSince);
});

/** platform/candidate-interface#Second of three results */
test("each of several results is headed by its time, and beside it stand the rank and the review of its attempt alone", async ({
  page,
}) => {
  const attempts = ["att_first", RESULT.attempt, "att_last"];
  const results = attempts.map((attempt, index) => ({
    ...RESULT,
    attempt,
    completed_at: `2027-01-1${String(index + 1)}T02:41:07Z`,
  }));
  const rank = { rank: 2, ranked: 119, attempt: RESULT.attempt };
  await answerWith(page, {
    ...released(results, { rank, reviewable: true }),
    ...REVIEWED,
  });
  await page.goto(WITH_CODE);
  await expect(page.locator(".score")).toHaveCount(3);
  await expect(page.getByRole("heading", { level: 2 })).toHaveText([
    /Jan 11, 2027/,
    /Jan 12, 2027/,
    /Jan 13, 2027/,
  ]);
  await expect(page.locator(".rank")).toHaveCount(1);
  const second = page.locator("section").nth(1);
  await expect(second.locator(".rank")).toBeVisible();
  // The review of the second attempt alone is answered.
  await second.getByRole("button").click();
  await expectPage(page, ENGLISH.review.title);
});

/** platform/candidate-interface#Score with enlarged text */
test("the digits of a score stay on one line 320 pixels wide with text at 200%", async ({
  page,
}) => {
  await answerWith(page, released([RESULT]));
  await page.setViewportSize({ width: 320, height: 720 });
  await page.goto(WITH_CODE);
  await expect(page.locator(".score")).toContainText("412");
  expect(await layoutFailures(page)).toEqual([]);
  await page.evaluate(() => {
    document.documentElement.style.fontSize = "200%";
  });
  const lines = await page.locator(".score").evaluate((score) => {
    const digits = document.createRange();
    digits.setStart(score, 0);
    digits.setEndBefore(score.querySelector(".of") ?? score);
    return new Set([...digits.getClientRects()].map(({ top }) => top)).size;
  });
  expect(lines).toBe(1);
});

/** platform/candidate-interface#Confirmation opened by a key pressed twice */
test("the second Enter of two neither answers the confirmation that the first opened, nor opens it again once closed", async ({
  page,
}) => {
  await answerWith(page, OFFERED);
  await page.clock.install();
  await page.goto(WITH_CODE);
  const cancel = buttonOf(page, ENGLISH.choice.cancel);
  await cancel.focus();
  // Both presses come at one time, however slow the machine is.
  await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 1_000);
  const confirmation = page.getByRole("alertdialog");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(confirmation).toBeVisible();
  await page.clock.runFor(DOUBLE_CLICK_MILLISECONDS + 1);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(confirmation).toBeHidden();
  await expect(cancel).toBeFocused();
});

/**
 * platform/candidate-interface#Result cancelled by keyboard
 * platform/candidate-interface#Result cancelled
 * platform/candidate-interface#Cancel not confirmed
 * platform/candidate-interface#Result at the end
 */
test("a candidate whose attempt ends reads the result, goes back from the confirmation of a cancel, and then cancels it, with the keyboard alone, the heading keeping the focus as the page changes", async ({
  page,
}) => {
  const words = ENGLISH.choice;
  const heading = page.getByRole("heading", { level: 1 });
  const cancel = buttonOf(page, words.cancel);
  const press = async (name: string) => {
    await reach(page, buttonOf(page, name));
    await page.keyboard.press("Enter");
  };
  const answers = {
    ...OFFERED,
    ...admitted({ candidates_may_cancel: true }),
    ...endedBy("ended"),
  };
  await answerWith(page, answers);
  await page.goto(WITH_CODE);
  await reach(page, buttonOf(page, ENGLISH.start.start));
  // What the entry reads once the attempt has begun.
  await answerWith(page, { ...answers, "GET /v1/entry": COMPLETED });
  await page.keyboard.press("Enter");
  await expect(page.locator(".score")).toBeVisible();
  await expectPage(page, ENGLISH.end.allSaved(ENGLISH.end.ended));
  await expect(heading).toBeFocused();
  await expect(buttonOf(page, words.keep)).toBeVisible();
  await expect(page.getByText(words.consequence).first()).toBeVisible();

  await press(words.cancel);
  const confirmation = page.getByRole("alertdialog", {
    name: words.confirmation,
  });
  await expect(confirmation).toHaveAccessibleDescription(words.consequence);
  await expect(buttonOf(page, words.back)).toBeFocused();
  await press(words.back);
  await expect(confirmation).toBeHidden();
  await expect(cancel).toBeFocused();

  await press(words.cancel);
  await page.keyboard.press("Shift+Tab");
  await expect(buttonOf(page, words.confirm)).toBeFocused();
  await page.keyboard.press("Enter");
  // The choice is said once its answer has come, after the heading was read.
  await expect(page.getByRole("status")).toContainText(words.cancelled);
  await expect(page.getByRole("main").getByText(words.cancelled)).toBeVisible();
  await expect(heading).toBeFocused();
  await expect(page.locator(".score")).toHaveCount(0);
  await expect(buttonOf(page, words.keep)).toHaveCount(0);
});

/**
 * platform/candidate-interface#Practice test read at its end
 * platform/candidate-interface#Rank computed after the page
 */
test("the end of a practice test shows the rank once it is computed, without a press, by whose attempt and until when, the answers with their explanations, and the attempts left", async ({
  page,
}) => {
  const entry = {
    admitted_by: "automatic",
    attempt_limit: 3,
    candidates_read: "score_responses_and_solutions",
    results_released: "at_completion",
  } as const;
  const answers = { ...admitted(entry), ...endedBy("ended") };
  await answerWith(page, answers);
  await page.goto(WITH_CODE);
  const start = buttonOf(page, ENGLISH.start.start);
  await expect(start).toBeVisible();
  const { rank, ...unranked } = PRACTISED;
  const completed = {
    ...answers,
    "GET /v1/entry": {
      ...ADMITTED,
      ...entry,
      state: "completed",
      attempts: 1,
      results_readable: true,
    },
  };
  await answerWith(page, {
    ...completed,
    "GET /v1/entry/results": { ...unranked, rank_to_come: true },
  });
  await start.click();
  const words = ENGLISH.result;
  const { attemptsLeft } = ATTEMPT_STRINGS.en;
  await expect(page.getByText(words.rankToCome).first()).toBeVisible();
  await answerWith(page, { ...completed, "GET /v1/entry/results": PRACTISED });
  const standing = words.rankSoFar(String(rank?.rank), String(rank?.ranked));
  await expect(page.locator(".rank")).toHaveText(standing);
  await expect(page.locator(".standing .beside")).toContainText(
    words.rankedBy.first,
  );
  await expect(page.getByRole("status")).toContainText(standing);
  await expect(page.getByRole("heading", { level: 1 })).toBeFocused();
  await expect(
    page.getByText(opening((day) => attemptsLeft(2, day))).first(),
  ).toBeVisible();
  await expect(buttonOf(page, words.reviewWithSolutions)).toBeVisible();
});

/**
 * platform/score-reports#Report downloaded
 * platform/candidate-interface#Report printed
 */
test("the page of a score report shows the QR code of its signed statement, at the error correction level M, and prints on one sheet without its controls", async ({
  page,
}) => {
  await show(page, "score report");
  await expect(page.getByRole("img")).toHaveAttribute(
    "src",
    toSvgDataURL(
      generate(REPORT.qr_code, {
        minCorrectionLevel: correction.M,
        maxCorrectionLevel: correction.M,
      }),
      { on: "black", off: "white" },
    ),
  );
  const printed = await page.pdf({ preferCSSPageSize: true });
  expect(printed.toString("latin1").match(/\/Type \/Page\b/g)).toHaveLength(1);
  await page.emulateMedia({ media: "print" });
  await expect(page.getByRole("img")).toBeVisible();
  await expect(page.getByRole("button")).toHaveCount(0);
  await expect(page.getByRole("combobox")).toHaveCount(0);
});

test("a review whose player does not load leaves the result shown, saying so, and opens once it can", async ({
  page,
}) => {
  const scripts = "**/assets/*.js";
  await answerWith(page, {
    ...released([RESULT], { reviewable: true }),
    ...REVIEWED,
  });
  await page.goto(WITH_CODE);
  await expectPage(page, RESULT.examination_title);
  await page.route(scripts, (route) => route.abort());
  const review = buttonOf(page, ENGLISH.result.review);
  await review.click();
  await expect(page.locator(".provatia-notice")).toHaveText(
    ENGLISH.result.unavailable,
  );
  await expect(page.locator(".score")).toBeVisible();
  await page.unroute(scripts);
  await review.click();
  await expectPage(page, ENGLISH.review.title);
});
