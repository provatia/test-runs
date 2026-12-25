import { expect, type Page } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import type { CandidatesRead } from "@provatia/platform-client";
import { editedPackage } from "@provatia/platform-testing/packages";
import { endTest } from "@provatia/player-testing/end-test";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { CHOICE_LABELS } from "../../src/locales/languages.ts";
import {
  CANDIDATE_NAME,
  close,
  closeAndRelease,
  completion,
  enterCode,
  expectPage,
  LABELS,
  ORGANIZATION,
  pressStart,
  publishedExamination,
  type PublishedExamination,
  sectionScores,
  startAttempt,
  test,
} from "./support.ts";

/** The heading once a candidate has ended and every answer is saved. */
const DONE = ENGLISH.end.allSaved(ENGLISH.end.ended);

/**
 * An examination whose candidates read `candidatesRead`, in which the
 * candidate of `page` has answered the first item rightly and ended; of the
 * examination package unless `archive` is given.
 */
async function examinationTaken(
  page: Page,
  candidatesRead: CandidatesRead,
  archive?: Uint8Array<ArrayBuffer>,
): Promise<PublishedExamination> {
  const examination = await publishedExamination(
    candidatesRead,
    archive === undefined ? {} : { archive },
  );
  await startAttempt(page, examination);
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await endTest(page);
  await expectPage(page, DONE);
  return examination;
}

/** The control that opens the review of an attempt on `page`. */
function reviewOf(page: Page) {
  return page.getByRole("button", { name: ENGLISH.result.review });
}

/** platform/candidate-interface#Result with a review of responses */
test("a released result shows its score of the maximum, and opens each item with the candidate's response in the player's review", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "score_and_responses");
  await closeAndRelease(examination);
  await enterCode(page, examination.accessCode);

  await expectPage(page, examination.title);
  // platform/candidate-interface#Name of the organisation
  await expect(page.getByText(ORGANIZATION)).toBeVisible();
  await expect(page).toHaveTitle(new RegExp(` – ${ORGANIZATION}$`));
  // platform/candidate-interface#Title in a language not stated
  await expect(page.getByRole("heading", { level: 1 })).toHaveAttribute(
    "lang",
    "",
  );
  await expect(page.getByText(CANDIDATE_NAME)).toBeVisible();
  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);
  await expect(page.getByText("Completed on")).toBeVisible();

  await reviewOf(page).click();
  await expectPage(page, ENGLISH.review.title);
  const review = page.locator("provatia-review");
  await expect(review).toBeVisible();
  const answer = review.getByRole("radio", { name: "Two" });
  await expect(answer).toBeChecked();
  await expect(
    review.getByText("How many moons does Mars have?"),
  ).toBeVisible();

  await page.getByRole("button", { name: ENGLISH.review.toResult }).click();
  await expectPage(page, examination.title);
  await expect(page.locator("provatia-player")).toHaveCount(0);
  // The review opens as often as the candidate asks.
  await reviewOf(page).click();
  await expect(answer).toBeChecked();
  // The next person at the computer is asked for an access code.
  await page.reload();
  await expectPage(page, ENGLISH.entry.title);
});

/** platform/candidate-interface#Answers of the first attempt before the second */
test("a candidate with attempts left opens the answers of the first from the start page, comes back to it, and starts the second", async ({
  page,
}) => {
  const examination = await publishedExamination("score_and_responses", {
    admittedBy: "automatic",
    attemptLimit: 2,
    resultsReleased: "at_completion",
  });
  await enterCode(page, examination.accessCode);
  await pressStart(page);
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await endTest(page);
  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);

  await enterCode(page, examination.accessCode);
  await expectPage(page, ENGLISH.start.heading(CANDIDATE_NAME));
  const start = page.getByRole("button", { name: ENGLISH.start.start });
  await expect(start).toBeVisible();
  await reviewOf(page).click();
  await expectPage(page, ENGLISH.review.title);
  await expect(
    page.locator("provatia-review").getByRole("radio", { name: "Two" }),
  ).toBeChecked();
  const back = page.getByRole("button", { name: ENGLISH.review.toResult });
  await back.click();
  await expectPage(page, ENGLISH.start.heading(CANDIDATE_NAME));

  await start.click();
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(page.getByRole("radio", { name: "Two" })).not.toBeChecked();
});

/** platform/candidate-interface#Practice test read at its end */
test("a practice test read at its end shows the rank so far by the first attempt, the answers with their solutions, and the attempts left, which a second one leaves as it is", async ({
  page,
}) => {
  const examination = await publishedExamination(
    "score_responses_and_solutions",
    {
      archive: editedPackage("examination", [
        {
          path: "test.xml",
          from: '<qti-assessment-section identifier="S1"',
          to: '<qti-item-session-control show-solution="true"/><qti-assessment-section identifier="S1"',
        },
      ]),
      admittedBy: "automatic",
      attemptLimit: 3,
      resultsReleased: "at_completion",
      solutionsShown: "at_completion",
      rank: { outcomes: ["SCORE"], shown_to_candidates: true },
    },
  );
  await page.setViewportSize({ width: 390, height: 844 });
  const words = ENGLISH.result;
  for (const [scored, left] of [
    [0, 2],
    [1, 1],
  ] as const) {
    await enterCode(page, examination.accessCode);
    await pressStart(page);
    if (scored === 1) {
      await page.getByRole("radio", { name: "Two" }).click();
      await expect(page.getByText("Saved", { exact: true })).toBeVisible();
    }
    await endTest(page);

    await expect(page.locator(".rank")).toHaveText(words.rankSoFar("1", "1"), {
      timeout: 40_000,
    });
    await expect(page.locator(".score")).toHaveText(
      new RegExp(`^\\s*${String(scored)}\\s+of 12\\s*$`),
    );
    await expect(page.locator(".standing .beside")).toContainText(
      ATTEMPT_STRINGS.en.rankedBy.first,
    );
    const [attemptsLeft = ""] = ATTEMPT_STRINGS.en
      .attemptsLeft(left, "|")
      .split("|");
    await expect(page.getByRole("main").getByText(attemptsLeft)).toBeVisible();
  }
  expect(await layoutFailures(page)).toEqual([]);

  await page.getByRole("button", { name: words.reviewWithSolutions }).click();
  await expectPage(page, ENGLISH.review.title);
  await expect(
    page
      .locator("provatia-review")
      .getByRole("heading", { name: "Correct answer", exact: true })
      .first(),
  ).toBeVisible();
});

test("a result whose candidates read the score alone offers no review", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "score");
  await closeAndRelease(examination);
  await enterCode(page, examination.accessCode);

  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);
  await expect(reviewOf(page)).toHaveCount(0);
});

test("a result of a test without a score shows when it was completed, and no score", async ({
  page,
}) => {
  const mark = crypto.randomUUID();
  const archive = editedPackage("examination", [
    { path: "test.xml", from: "examination-mars", to: `mars-${mark}` },
    {
      path: "test.xml",
      from: /(qti-outcome-declaration|qti-set-outcome-value) identifier="SCORE"/g,
      to: '$1 identifier="TOTAL"',
    },
  ]);
  const examination = await examinationTaken(page, "score", archive);
  await closeAndRelease(examination);
  await enterCode(page, examination.accessCode);

  await expectPage(page, examination.title);
  await expect(page.getByText("Completed on")).toBeVisible();
  await expect(page.locator(".score")).toHaveCount(0);
});

/** The label of a cut, the rule of Seleksi Kedinasan it applies. */
const CUT_LABEL =
  "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13";

/**
 * platform/candidate-interface#Labels of the outcomes
 * platform/candidate-interface#Four outcomes on a small screen
 * platform/candidate-interface#Section scores and rank
 * platform/candidate-interface#Score of a part not taken
 * platform/ranks#Cut read by a candidate
 */
test("a released result shows the outcomes the test declares for candidates that hold a value, the first as its score, each under the label its author wrote, and the rank with its cut, on a screen 320 pixels wide", async ({
  page,
}) => {
  const examination = await publishedExamination("score", {
    archive: sectionScores(),
    rank: {
      outcomes: ["SCORE", "TKP"],
      shown_to_candidates: true,
      cut: { places: 1, multiple: 3, label: CUT_LABEL },
    },
  });
  await startAttempt(page, examination);
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await endTest(page);
  await expectPage(page, DONE);
  await closeAndRelease(examination);
  await page.setViewportSize({ width: 320, height: 640 });
  await enterCode(page, examination.accessCode);

  await expectPage(page, examination.title);
  await expect(page.locator(".total")).toHaveText(/^\s*Total\s+1\s+of 12\s*$/);
  await expect(page.locator(".values dt")).toHaveText(
    LABELS.slice(1).map(([, label]) => label),
  );
  await expect(page.locator(".values dd")).toHaveText([
    /^95\s+of 150$/,
    /^115\s+of 175$/,
    /^202\s+of 225$/,
  ]);
  for (const label of await page.locator(".total .label span, dt span").all()) {
    await expect(label).toHaveAttribute("lang", "");
  }
  await expect(page.getByText(ENGLISH.result.rank("1", "1"))).toBeVisible();
  const cut = page.getByText(ENGLISH.result.withinCut);
  await expect(cut).toBeVisible();
  await expect(cut.locator("span")).toHaveText(CUT_LABEL);
  await expect(cut.locator("span")).toHaveAttribute("lang", "");
  await expect(page.getByText(ENGLISH.result.cutRule)).toBeVisible();
  await expect(page.getByText("RAW")).toHaveCount(0);
  for (const row of await page.locator(".values > div").all()) {
    const label = await row.locator("dt").boundingBox();
    const value = await row.locator("dd").boundingBox();
    // Beside its value, or above it.
    expect(
      label !== null &&
        value !== null &&
        (label.y + label.height <= value.y + 1 ||
          Math.abs(label.y - value.y) < value.height),
    ).toBe(true);
  }
  expect(await layoutFailures(page)).toEqual([]);
});

/**
 * platform/candidate-interface#Result not released
 * platform/candidate-interface#Language chosen on a closed examination
 */
test("a closed examination whose results are not released says so in the language chosen, shows no score, and leads back to the entry page", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "score_and_responses");
  await completion(examination);
  await close(examination);
  await enterCode(page, examination.accessCode);

  await expectPage(page, ENGLISH.closed.title);
  await expect(page.getByText(ENGLISH.closed.notReleased)).toBeVisible();
  await expect(page.locator(".score")).toHaveCount(0);
  await expect(reviewOf(page)).toHaveCount(0);

  await page
    .getByRole("combobox", { name: CHOICE_LABELS.en })
    .selectOption("id");
  await expectPage(page, INDONESIAN.closed.title);
  await page.getByRole("button", { name: INDONESIAN.toEntry }).click();
  await expectPage(page, INDONESIAN.entry.title);
});

/** platform/candidate-interface#Examination whose candidates read nothing */
test("a released examination whose candidates read nothing says that it is closed, and shows no score and no review", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "nothing");
  await closeAndRelease(examination);
  await enterCode(page, examination.accessCode);

  await expectPage(page, ENGLISH.closed.title);
  await expect(page.getByText(ENGLISH.closed.notShown)).toBeVisible();
  await expect(page.locator(".score")).toHaveCount(0);
  await expect(reviewOf(page)).toHaveCount(0);
});

test("a review the assessment platform does not open leaves the result shown, and says so", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "score_and_responses");
  await closeAndRelease(examination);
  await enterCode(page, examination.accessCode);
  await page.route("**/v1/entry/attempts/**", (route) => route.abort());

  await reviewOf(page).click();

  await expect(page.locator(".provatia-notice")).toHaveText(
    ENGLISH.result.unavailable,
  );
  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);
  await page.unroute("**/v1/entry/attempts/**");
  await reviewOf(page).click();
  await expectPage(page, ENGLISH.review.title);
});

test("a review whose player does not load leaves the result shown, and opens once it can", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "score_and_responses");
  await closeAndRelease(examination);
  await page.goto("about:blank");
  await enterCode(page, examination.accessCode);
  // The result is drawn by a script of its own, which has loaded by then.
  await expect(reviewOf(page)).toBeVisible();
  await page.route("**/assets/*.js", (route) => route.abort());
  await reviewOf(page).click();
  await expect(page.locator(".provatia-notice")).toHaveText(
    ENGLISH.result.unavailable,
  );
  await page.unroute("**/assets/*.js");
  await reviewOf(page).click();
  await expectPage(page, ENGLISH.review.title);
});
