import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";
import type { CandidatesRead } from "@provatia/platform-client";
import { editedPackage } from "@provatia/platform-testing/packages";
import { scrollsHorizontally } from "@provatia/platform-testing/screen-check";

import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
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

/** The English strings of the pages. */
const { strings: STRINGS } = ENGLISH;

/** The heading once a candidate has ended and every answer is saved. */
const DONE = STRINGS.end.allSaved(STRINGS.end.ended);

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
  return page.getByRole("button", { name: STRINGS.result.review });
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
  await expectPage(page, STRINGS.review.title);
  const review = page.locator("provatia-review");
  await expect(review).toBeVisible();
  const answer = review.getByRole("radio", { name: "Two" });
  await expect(answer).toBeChecked();
  await expect(
    review.getByText("How many moons does Mars have?"),
  ).toBeVisible();

  await page.getByRole("button", { name: STRINGS.review.toResult }).click();
  await expectPage(page, examination.title);
  await expect(page.locator("provatia-player")).toHaveCount(0);
  // The review opens as often as the candidate asks.
  await reviewOf(page).click();
  await expect(answer).toBeChecked();
  // The next person at the computer is asked for an access code.
  await page.reload();
  await expectPage(page, STRINGS.entry.title);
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
  await expectPage(page, STRINGS.start.heading(CANDIDATE_NAME));
  const start = page.getByRole("button", { name: STRINGS.start.start });
  await expect(start).toBeVisible();
  await reviewOf(page).click();
  await expectPage(page, STRINGS.review.title);
  await expect(
    page.locator("provatia-review").getByRole("radio", { name: "Two" }),
  ).toBeChecked();
  const back = page.getByRole("button", { name: STRINGS.review.toResult });
  await back.click();
  await expectPage(page, STRINGS.start.heading(CANDIDATE_NAME));

  await start.click();
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(page.getByRole("radio", { name: "Two" })).not.toBeChecked();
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
 * platform/results#Cut read by a candidate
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
  await expect(page.getByText(STRINGS.result.rank("1", "1"))).toBeVisible();
  const cut = page.getByText(STRINGS.result.withinCut);
  await expect(cut).toBeVisible();
  await expect(cut.locator("span")).toHaveText(CUT_LABEL);
  await expect(cut.locator("span")).toHaveAttribute("lang", "");
  await expect(page.getByText(STRINGS.result.cutRule)).toBeVisible();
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
  expect(await scrollsHorizontally(page)).toBe(false);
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

  await expectPage(page, STRINGS.closed.title);
  await expect(page.getByText(STRINGS.closed.notReleased)).toBeVisible();
  await expect(page.locator(".score")).toHaveCount(0);
  await expect(reviewOf(page)).toHaveCount(0);

  await page
    .getByRole("combobox", { name: STRINGS.language })
    .selectOption("id");
  await expectPage(page, INDONESIAN.strings.closed.title);
  await page.getByRole("button", { name: INDONESIAN.strings.toEntry }).click();
  await expectPage(page, INDONESIAN.strings.entry.title);
});

/** platform/candidate-interface#Examination whose candidates read nothing */
test("a released examination whose candidates read nothing says that it is closed, and shows no score and no review", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "nothing");
  await closeAndRelease(examination);
  await enterCode(page, examination.accessCode);

  await expectPage(page, STRINGS.closed.title);
  await expect(page.getByText(STRINGS.closed.notShown)).toBeVisible();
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
    STRINGS.result.unavailable,
  );
  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);
  await page.unroute("**/v1/entry/attempts/**");
  await reviewOf(page).click();
  await expectPage(page, STRINGS.review.title);
});

test("a review whose player does not load leaves the result shown, and opens once it can", async ({
  page,
}) => {
  const examination = await examinationTaken(page, "score_and_responses");
  await closeAndRelease(examination);
  await page.goto("about:blank");
  await enterCode(page, examination.accessCode);
  await page.route("**/assets/*.js", (route) => route.abort());
  await reviewOf(page).click();
  await expect(page.locator(".provatia-notice")).toHaveText(
    STRINGS.result.unavailable,
  );
  await page.unroute("**/assets/*.js");
  await reviewOf(page).click();
  await expectPage(page, STRINGS.review.title);
});
