/**
 * Each page of the candidate interface in each of its states, on a wide and
 * a narrow screen and in each variant, compared with its committed
 * screenshot.
 */
import { expect, type Page, test } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import { type Answers, refusal } from "@provatia/platform-testing/stand-in";
import { VARIANTS } from "@provatia/tokens";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";

import { COMMENT_STRINGS } from "../../src/locales/comments.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { PRODUCT } from "../../src/page/title.ts";
import {
  ADMITTED,
  answerWith,
  AWAITING_MARK,
  board,
  COMMENTED,
  endedBy,
  entered,
  LOOKED_UP,
  ON_BOARD,
  read,
  REFUSED,
  REPORT,
  RESULT,
  REVIEWED,
  WAITING,
} from "./stand-in.ts";

/** The widths of a laptop and of the smallest screen the pages serve. */
const WIDTHS = [1280, 320];

/** Where what a page says begins, below the choice of its language. */
const PAGE_TOP = 100;

/** The address with an access code, as a QR code opens it. */
const WITH_CODE = "/candidate/#7K3M9QX2T4HW";

/** How a page is reached, beyond opening its address. */
interface Shown {
  readonly at?: string;
  readonly answers?: Answers;
  /** What the candidate does there, until the page is in its state. */
  readonly then?: (page: Page) => Promise<void>;
}

/** Presses the button `name` of `page`. */
const press = (name: string) => async (page: Page) => {
  await page.getByRole("button", { name, exact: true }).click();
};

/** Waits for `text` on `page`. */
const see = (text: string) => async (page: Page) => {
  await expect(page.getByText(text).first()).toBeVisible();
};

/** Takes each of `steps` on `page`. */
const each =
  (...steps: readonly ((page: Page) => Promise<void>)[]) =>
  async (page: Page) => {
    for (const step of steps) {
      await step(page);
    }
  };

/** The answers of an entry whose results are `results`. */
const released = (...results: Parameters<typeof read>): Answers => ({
  "POST /v1/entry": entered({
    ...WAITING,
    state: "completed",
    examination_state: "closed",
    results_readable: true,
    ...(results[1]?.rank === undefined ? {} : ON_BOARD),
  }),
  "GET /v1/entry/results": read(...results),
});

/** The answers of an attempt whose result its candidate may cancel. */
const OFFERED: Answers = {
  "POST /v1/entry": entered({
    ...WAITING,
    state: "completed",
    candidates_may_cancel: true,
    result_choice: "open",
  }),
  "GET /v1/entry/choice": RESULT,
  [`POST /v1/entry/attempts/${RESULT.attempt}/choice`]: {
    choice: "cancelled",
  },
};

/** The answers of an admitted entry `more` differs in. */
const admitted = (more: Partial<typeof ADMITTED> = {}): Answers => ({
  "POST /v1/entry": entered({ ...ADMITTED, ...more }),
});

/** When the screenshots are taken: the day before the examination. */
const DAY_BEFORE = "2027-01-10T02:00:00Z";

/** Each page in each state, by the name of its screenshots. */
const PAGES: Readonly<Record<string, Shown>> = {
  entry: { at: "/candidate/" },
  "entry, the code not known": {
    answers: { "POST /v1/entry": refusal(404, "unknown_access_code") },
    then: see(ENGLISH.entry.unknownCode),
  },
  "entry, too early": {
    answers: {
      "POST /v1/entry": refusal(409, "examination_not_open", {
        opens_at: "2027-01-11T01:00:00Z",
      }),
    },
    then: see(ENGLISH.entry.retry),
  },
  "entry, in Safe Exam Browser alone": {
    answers: {
      "POST /v1/entry": refusal(403, "safe_exam_browser_required", {
        configuration: "https://school.example/examination.seb",
      }),
    },
    then: see(ENGLISH.entry.openSafeExamBrowser),
  },
  waiting: { answers: { "POST /v1/entry": entered(WAITING) } },
  "waiting, not let in": {
    answers: { "POST /v1/entry": entered(WAITING), "GET /v1/entry": REFUSED },
    then: see(ENGLISH.refused.title),
  },
  start: { answers: admitted() },
  "start, with a score board and an earlier result": {
    answers: {
      ...admitted({ ...ON_BOARD, results_readable: true }),
      "GET /v1/entry/results": read([RESULT], { reviewable: true }),
    },
  },
  "start, the start code wrong": {
    answers: {
      ...admitted({ start_code: true }),
      "POST /v1/entry/attempts": refusal(409, "start_code_wrong"),
    },
    then: each(
      async (page) => {
        await page.getByLabel(ENGLISH.start.startCode).fill("4F7K");
      },
      press(ENGLISH.start.start),
      see(ENGLISH.start.startCodeWrong),
    ),
  },
  "start, suspended": {
    answers: {
      ...admitted(),
      "POST /v1/entry/attempts": refusal(409, "examination_suspended"),
    },
    then: each(press(ENGLISH.start.start), see(ENGLISH.start.suspended)),
  },
  "start, the device to check": {
    answers: admitted({ device_check: "sound" }),
  },
  "start, the sound played": {
    answers: admitted({ device_check: "sound" }),
    then: each(
      press(ENGLISH.deviceCheck.play),
      see(ENGLISH.deviceCheck.soundQuestion),
    ),
  },
  "start, the device check failed": {
    answers: admitted({ device_check: "sound" }),
    then: each(
      press(ENGLISH.deviceCheck.play),
      press(ENGLISH.deviceCheck.notHeard),
    ),
  },
  "start, the device check passed": {
    answers: admitted({ device_check: "sound" }),
    then: each(
      press(ENGLISH.deviceCheck.play),
      press(ENGLISH.deviceCheck.heard),
    ),
  },
  end: {
    answers: { ...admitted(), ...endedBy("ended") },
    then: each(
      press(ENGLISH.start.start),
      see(ENGLISH.end.allSaved(ENGLISH.end.ended)),
    ),
  },
  "end, terminated": {
    answers: { ...admitted(), ...endedBy("terminated") },
    then: each(press(ENGLISH.start.start), see(ENGLISH.end.askWhy)),
  },
  "end, the result to keep or cancel": { answers: OFFERED },
  "end, the cancel to confirm": {
    answers: OFFERED,
    then: press(ENGLISH.choice.cancel),
  },
  "end, the result cancelled": {
    answers: OFFERED,
    then: each(
      press(ENGLISH.choice.cancel),
      press(ENGLISH.choice.confirm),
      see(ENGLISH.choice.cancelled),
    ),
  },
  "result, of one outcome, a mark awaited": {
    answers: released([AWAITING_MARK]),
  },
  "result, with a rank, a review, and a score report": {
    answers: released([{ ...RESULT, report_number: REPORT.number }], {
      reviewable: true,
      cut_label: "3 times the 40 places",
      rank: {
        rank: 2,
        ranked: 119,
        attempt: RESULT.attempt,
        cut: { entries_within: 120, within: true },
      },
    }),
  },
  "result, of the first of three attempts at a practice test": {
    answers: released([RESULT], {
      reviewable: true,
      solutions_readable: true,
      attempts_left: 2,
      ranked_attempt: "first",
      rank: { rank: 3, ranked: 812, attempt: RESULT.attempt },
      rank_given_at: "2027-03-31T16:59:00Z",
    }),
  },
  "result, with the comments of its markers": {
    answers: released([COMMENTED]),
  },
  "result, of two attempts": {
    answers: released([
      { ...RESULT, report_absence: "terminated" },
      { ...RESULT, report_absence: "pending" },
    ]),
  },
  review: {
    answers: { ...released([RESULT], { reviewable: true }), ...REVIEWED },
    then: each(press(ENGLISH.result.review), see("Which planet")),
  },
  "score report": {
    answers: {
      ...released([{ ...RESULT, report_number: REPORT.number }]),
      [`GET /v1/entry/reports/${REPORT.number}`]: REPORT,
    },
    then: each(
      press(ENGLISH.result.report),
      see(REPORT_STRINGS.en.verifiedOnPage),
    ),
  },
  closed: {
    answers: {
      "POST /v1/entry": entered({
        ...WAITING,
        state: "absent",
        examination_state: "closed",
      }),
    },
  },
  "score board": {
    at: "/candidate/board.html#exm_1",
    answers: {
      "GET /v1/score-boards/exm_1": board(4, { awaiting_marking: 1, pages: 3 }),
    },
  },
  "score board, closed and empty": {
    at: "/candidate/board.html#exm_1",
    answers: { "GET /v1/score-boards/exm_1": board(0, { closed: true }) },
  },
  "score board, off": {
    at: "/candidate/board.html#exm_1",
    answers: { "GET /v1/score-boards/exm_1": refusal(404, "not_found") },
  },
  lookup: { at: "/reports/" },
  "lookup, a report issued": {
    at: `/reports/${REPORT.number}`,
    answers: { [`GET /v1/reports/${REPORT.number}`]: LOOKED_UP },
    then: see(REPORT_STRINGS.en.lookUp.isIssued),
  },
  "lookup, no report": {
    at: `/reports/${REPORT.number}`,
    answers: {
      [`GET /v1/reports/${REPORT.number}`]: refusal(404, "not_found"),
    },
    then: see(REPORT_STRINGS.en.lookUp.unknown),
  },
};

/**
 * platform/candidate-interface#Comment that holds markup
 * platform/candidate-interface#Comment before a correction
 */
test("a marker's comment stands as it was typed under its question, and says when the score was corrected after it", async ({
  page,
}) => {
  await answerWith(
    page,
    PAGES["result, with the comments of its markers"]?.answers ?? {},
  );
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

/**
 * platform/candidate-interface#Phone too old for the page
 * platform/candidate-interface#Words that do not load
 */
test("a page whose words do not load, or whose script does not run, says after 5 seconds to load it again and which browsers it needs", async ({
  page,
}) => {
  await answerWith(page, {});
  const said = page.getByText("Safari 16.4");
  for (const [missing, ...pages] of [
    ["**/english-*.js", "/candidate/"],
    ["**/*.js", "/candidate/board.html", "/reports/", "/candidate/"],
  ] as const) {
    await page.route(missing, (route) => route.abort());
    for (const at of pages) {
      await page.goto(at);
      await expect(said).toHaveCount(2);
      for (const [seconds, isShown] of [
        [4.9, false],
        [5, true],
      ] as const) {
        await page.evaluate((passed) => {
          for (const animation of document.getAnimations()) {
            animation.pause();
            animation.currentTime = passed * 1000;
          }
        }, seconds);
        await expect(said.first()).toBeVisible({ visible: isShown });
        await expect(said.last()).toBeVisible({ visible: isShown });
      }
    }
  }
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 720 });
    expect(await layoutFailures(page)).toEqual([]);
    await expect(page).toHaveScreenshot(`unopened--${String(width)}.png`);
  }
});

/** platform/candidate-interface#Score with enlarged text */
test("the digits of a score stay on one line 320 pixels wide with text at 200%", async ({
  page,
}) => {
  await answerWith(
    page,
    PAGES["result, with a rank, a review, and a score report"]?.answers ?? {},
  );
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
  const cancel = page.getByRole("button", {
    name: ENGLISH.choice.cancel,
    exact: true,
  });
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

for (const [name, { at = WITH_CODE, answers = {}, then }] of Object.entries(
  PAGES,
)) {
  test(name, async ({ page }) => {
    await page.clock.setFixedTime(DAY_BEFORE);
    await answerWith(page, answers);
    await page.goto(at);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    const isAccepted = at === WITH_CODE && !name.startsWith("entry");
    if (isAccepted) {
      await expect(page.getByLabel(ENGLISH.entry.accessCode)).toHaveCount(0);
    }
    await then?.(page);
    // platform/candidate-interface#Name of the organisation
    await expect(page).toHaveTitle(
      new RegExp(` – ${isAccepted ? WAITING.organization_name : PRODUCT}$`),
    );
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 720 });
      // platform/candidate-interface "Accessibility of the candidate pages"
      expect(await layoutFailures(page)).toEqual([]);
      // platform/candidate-interface#One beginning
      if (name !== "review") {
        const [first] = await page.locator("main > :first-child").all();
        expect((await first?.boundingBox())?.y).toBe(PAGE_TOP);
      }
      for (const variant of VARIANTS) {
        await page.evaluate((shown) => {
          document.documentElement.dataset["provatiaVariant"] = shown;
        }, variant);
        await expect(page).toHaveScreenshot(
          `${name.replace(/\W+/g, "-")}--${String(width)}-${variant}.png`,
          { fullPage: true },
        );
      }
    }
  });
}
