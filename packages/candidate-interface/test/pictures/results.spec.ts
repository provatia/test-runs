/** What a candidate reads and does with a result, at the end and after it. */
import { expect, type Page, test } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import { reach } from "@provatia/platform-testing/screen-check";
import { refusal } from "@provatia/platform-testing/stand-in";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { COMMENT_STRINGS } from "../../src/locales/comments.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage } from "../page.ts";
import {
  ADMITTED,
  admitted,
  answerWith,
  CHOICE,
  COMMENTED,
  COMPLETED,
  CUT_LABEL,
  endedBy,
  entered,
  OFFERED,
  PRACTISED,
  rankOf,
  released,
  REPORT,
  REPORT_DOCUMENT,
  RESULT,
  REVIEWED,
} from "./stand-in.ts";
import { opening, WITH_CODE } from "./states.ts";

/** The button `name` of `page`. */
const buttonOf = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true });

/**
 * platform/candidate-interface#Comment that holds markup
 * platform/candidate-interface#Comment before a correction
 * platform/candidate-interface#Comments of two markers on one question
 */
test("the comments of markers stand as they were typed under their question, and say when the score was corrected after them", async ({
  page,
}) => {
  await answerWith(page, released([COMMENTED]));
  await page.goto(WITH_CODE);
  const { commentsOn, correctedSince } = COMMENT_STRINGS.en;
  const of = (count: number, question: string) =>
    page.locator(".comments").filter({ hasText: commentsOn(count, question) });
  const [one, two] = [of(1, "3"), of(2, "4")];
  const written = one.locator("[lang]");
  await expect(written).toBeVisible();
  expect(await written.innerText()).toBe("Use <b>more</b> detail\nSee line 2.");
  await expect(one).not.toContainText("corrected");
  await expect(two.locator("[lang]")).toHaveText(
    COMMENTED.marker_comments?.[1]?.comments ?? [],
  );
  await expect(two).toContainText(correctedSince(2));
});

/** platform/candidate-interface#Engine that failed during a section */
test("beside the score of an examination that a failure cut short stands that it did, and whom to ask", async ({
  page,
}) => {
  await answerWith(page, released([{ ...RESULT, cut_short: true }]));
  await page.goto(WITH_CODE);
  await expect(page.locator(".score")).toContainText("412");
  await expect(page.getByText(ENGLISH.result.cutShort)).toBeVisible();
});

test("a screen reader hears the score and its maximum apart as the page with the result opens", async ({
  page,
}) => {
  await answerWith(page, released([RESULT]));
  await page.goto(WITH_CODE);
  await expect(page.locator(".score")).toBeVisible();
  // What Chromium gives of it: Playwright works out a description by itself.
  const session = await page.context().newCDPSession(page);
  const { nodes } = await session.send("Accessibility.getFullAXTree");
  const heading = nodes.find(({ role }) => role?.value === "heading");
  expect(heading?.description?.value).toContain("412 of 550");
});

/** platform/candidate-interface#CAT engine that failed to the end */
test("an attempt that a failure ended says so and whom to ask, and not that its time is up", async ({
  page,
}) => {
  await answerWith(page, { ...admitted(), ...endedBy("section_cut_short") });
  await page.goto(WITH_CODE);
  await buttonOf(page, ENGLISH.start.start).click();
  await expectPage(page, ENGLISH.end.allSaved(ENGLISH.end.cutShort));
  await expect(page.getByText(ENGLISH.end.askWhatFollows)).toBeVisible();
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
  const rank = rankOf();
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

test("a candidate who may cancel a result reads until when they can choose, and that it is kept if they do not", async ({
  page,
}) => {
  await page.clock.setFixedTime("2027-01-11T03:00:00Z");
  await answerWith(page, OFFERED);
  await page.goto(WITH_CODE);
  await expect(
    page.getByText(
      ENGLISH.choice.until("Monday, January 11, 2027 at 17:00 WIB"),
    ),
  ).toBeVisible();
});

/** platform/candidate-interface#Hour that passes on an open page */
test("the hour until which a candidate can choose, or a rank may change, leaves the open page as it passes, and the sentence stays", async ({
  page,
}) => {
  await page.clock.install({ time: "2027-01-11T09:59:00Z" });
  await answerWith(page, OFFERED);
  await page.goto(WITH_CODE);
  const closes = "Monday, January 11, 2027 at 17:00 WIB";
  await expect(page.getByText(ENGLISH.choice.until(closes))).toBeVisible();
  await page.clock.runFor(61_000);
  await expect(page.getByText(ENGLISH.choice.until())).toBeVisible();

  await page.evaluate(() => sessionStorage.clear());
  await page.clock.setSystemTime("2027-03-31T16:58:00Z");
  await answerWith(page, {
    ...released([RESULT]),
    "GET /v1/entry/results": PRACTISED,
  });
  await page.goto(WITH_CODE);
  const rank = page.locator(".standing");
  await expect(rank).toContainText(/until the examination closes, .+ WIB\./);
  await page.clock.runFor(61_000);
  await expect(rank).toContainText(ENGLISH.result.rankOpenUntil());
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

/** platform/candidate-interface#Cancel confirmed as a rescoring begins */
test("a candidate who cancels a result as its examination is rescored reads that the scores are computed again, and then the new score with both controls, without a press", async ({
  page,
}) => {
  const words = ENGLISH.choice;
  const total = { identifier: "SCORE", maximum: 550 };
  const offer = (result: Partial<typeof RESULT>) =>
    answerWith(page, {
      ...OFFERED,
      "GET /v1/entry": COMPLETED,
      "GET /v1/entry/choice": { ...RESULT, ...result },
      [CHOICE]: refusal(409, "rescoring_in_progress"),
    });
  await page.clock.install();
  await offer({});
  await page.goto(WITH_CODE);
  await buttonOf(page, words.cancel).click();
  await offer({ status: "awaiting_rescoring", outcomes: [total] });
  await buttonOf(page, words.confirm).click();
  await expect(page.locator(".provatia-notice")).toHaveText(
    ENGLISH.result.computedAgain,
  );
  await expect(page.locator(".score")).toHaveCount(0);
  await expect(buttonOf(page, words.keep)).toHaveCount(0);
  await expect(buttonOf(page, words.cancel)).toHaveCount(0);

  await offer({ outcomes: [{ ...total, value: { base: { float: 417 } } }] });
  await page.clock.runFor(4_000);
  await expect(page.locator(".score")).toContainText("417");
  await expect(page.locator(".provatia-notice")).toHaveText(words.scoredAgain);
  await expect(buttonOf(page, words.keep)).toBeVisible();
  await expect(buttonOf(page, words.cancel)).toBeVisible();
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

/** platform/candidate-interface#Rank read before the last mark */
test("after the close a rank is the one so far until every result is there, and says for how many it waits and nothing of a cut", async ({
  page,
}) => {
  const words = ENGLISH.result;
  await answerWith(
    page,
    released([RESULT], {
      cut_label: CUT_LABEL,
      rank: rankOf({ rank: 1, ranked: 28, final: false, to_rank: 1 }),
    }),
  );
  await page.goto(WITH_CODE);
  await expect(page.locator(".rank")).toHaveText(words.rankSoFar("1", "28"));
  await expect(
    page.getByText(
      "1 result is still to come, so it may change. The same code shows the final rank later.",
    ),
  ).toBeVisible();
  await expect(page.getByText(CUT_LABEL)).toHaveCount(0);
});

/** platform/candidate-interface#Place changed by the mark of another */
test("a final rank that a correction of another's mark changed says when", async ({
  page,
}) => {
  const words = ENGLISH.result;
  await answerWith(
    page,
    released([RESULT], {
      rank: rankOf({
        rank: 3,
        ranked: 29,
        changed_at: "2027-01-05T03:00:00Z",
      }),
    }),
  );
  await page.goto(WITH_CODE);
  await expect(page.locator(".rank")).toHaveText(words.rank("3", "29"));
  await expect(
    page.getByText(/^Your place among those ranked changed on .*Jan.* 5/),
  ).toBeVisible();
});

/** platform/candidate-interface#Cancelled result whose score a rescoring corrected */
test("a cancelled result offered again says until when it may be kept", async ({
  page,
}) => {
  await answerWith(page, {
    ...OFFERED,
    "POST /v1/entry": entered({ ...COMPLETED, result_choice: "reopened" }),
  });
  await page.goto(WITH_CODE);
  await expect(
    page.getByText(/until your score changes again\.$/),
  ).toBeVisible();
});

/** platform/candidate-interface#Cut that a correction moved */
test("where there is a cut, what changed is the rank or whether the cut takes it", async ({
  page,
}) => {
  await answerWith(
    page,
    released([RESULT], {
      cut_label: CUT_LABEL,
      rank: rankOf({
        cut: { entries_within: 1, within: false, eligible: true },
        changed_at: "2027-01-05T03:00:00Z",
      }),
    }),
  );
  await page.goto(WITH_CODE);
  await expect(
    page.getByText(
      /^Your rank, or whether you are within the cut, changed on .*Jan.* 5/,
    ),
  ).toBeVisible();
  await expect(page.getByText(ENGLISH.result.cutUnmet)).toHaveCount(0);
});

/** platform/candidate-interface#First who did not pass */
test("whoever is outside the cut at any rank reads why", async ({ page }) => {
  await answerWith(
    page,
    released([RESULT], {
      cut_label: CUT_LABEL,
      rank: rankOf({
        rank: 1,
        cut: { entries_within: 15, within: false, eligible: false },
      }),
    }),
  );
  await page.goto(WITH_CODE);
  await expect(page.getByText(ENGLISH.result.outsideCut)).toBeVisible();
  await expect(page.getByText(ENGLISH.result.cutUnmet)).toBeVisible();
});

/** platform/candidate-interface#Passed in an examination ended for misconduct */
test("that the examination was ended stands before its scores", async ({
  page,
}) => {
  await answerWith(page, released([{ ...RESULT, terminated: true }]));
  await page.goto(WITH_CODE);
  await expect(page.locator(".score")).toBeVisible();
  const told = (await page.locator("#result").innerText()).trim();
  expect(told.startsWith(ENGLISH.end.terminated)).toBe(true);
});

/** platform/score-reports#Report not downloaded */
test("a score report pressed twice is asked for once, one that does not come is said to be so above its button, beside the result, and the next press downloads it", async ({
  page,
}) => {
  const answers = released([{ ...RESULT, report_number: REPORT.number }]);
  const answer = Promise.withResolvers<undefined>();
  let asked = 0;
  await answerWith(page, {
    ...answers,
    [REPORT_DOCUMENT]: refusal(503, "temporarily_unavailable"),
  });
  await page.route("**/document", async (route) => {
    asked += 1;
    await answer.promise;
    await route.fallback();
  });
  await page.goto(WITH_CODE);
  const download = buttonOf(page, ENGLISH.result.report);
  const awaited = page.getByRole("status").filter({ hasText: ENGLISH.reading });
  await reach(page, download);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await expect(awaited).toHaveCount(1);
  expect(asked).toBe(1);

  answer.resolve(undefined);
  const notice = page.locator(".provatia-notice");
  await expect(notice).toHaveText(ENGLISH.result.reportFailed);
  await expect(awaited).toHaveCount(0);
  await expect(page.locator(".score")).toBeVisible();
  await expect(download).toBeFocused();

  // platform/score-reports#Name in letters that no font has
  await answerWith(page, {
    ...answers,
    [REPORT_DOCUMENT]: refusal(409, "report_not_printable"),
  });
  await page.keyboard.press("Enter");
  await expect(notice).toHaveText(ENGLISH.result.reportUnprintable);

  await answerWith(page, { ...answers, [REPORT_DOCUMENT]: {} });
  const downloading = page.waitForEvent("download");
  await page.keyboard.press("Enter");
  expect((await downloading).suggestedFilename()).toBe(
    `${ENGLISH.result.reportFile(REPORT.number)}.pdf`,
  );
  await expect(notice).toHaveCount(0);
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

for (const [when, refused, said] of [
  // platform/candidate-interface#Service suspended
  [
    "while the organisation is suspended",
    refusal(403, "organization_suspended"),
    ENGLISH.serviceSuspended.explanation,
  ],
  // platform/score-reports#Report withdrawn while the page is open
  [
    "once it is withdrawn",
    refusal(404, "not_found"),
    ENGLISH.result.reportWithdrawn,
  ],
] as const) {
  test(`a score report refused ${when} says so, and what to do`, async ({
    page,
  }) => {
    await answerWith(page, {
      ...released([{ ...RESULT, report_number: REPORT.number }]),
      [REPORT_DOCUMENT]: refused,
    });
    await page.goto(WITH_CODE);
    await buttonOf(page, ENGLISH.result.report).click();
    await expect(page.locator(".provatia-notice")).toHaveText(said);
  });
}

/** platform/safe-exam-browser#Result read in a school's own Safe Exam Browser */
test("a result read in a school's own Safe Exam Browser, of an examination that does not require it, offers no link that leaves the browser", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.assign(globalThis, { SafeExamBrowser: { security: {} } });
  });
  await answerWith(
    page,
    released([{ ...RESULT, report_number: REPORT.number }]),
  );
  await page.goto(WITH_CODE);
  await expect(page.getByText(ENGLISH.result.reportElsewhere)).toBeVisible();
  await expect(
    page.getByRole("link", { name: ENGLISH.end.quitSafeExamBrowser }),
  ).toHaveCount(0);
});
