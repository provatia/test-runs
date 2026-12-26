import { expect, type Page, test } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, releaseOnceScored } from "../../steps/staff.ts";
import {
  answer,
  endPart,
  estimate,
  expectSaved,
  newPage,
  open,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import {
  admissionRuns,
  deliveryRuns,
  identityRuns,
} from "../steps/delivery.ts";
import {
  reportRuns,
  resultLaterRun,
  terminatedRuns,
} from "../steps/results.ts";
import {
  answerStatements,
  expectOptions,
  screenReaderRun,
} from "../steps/question-screen.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };
const CITRA = { name: "Citra Lestari", reference: `${MARK}-3` };

/**
 * The subtests after the practice, in order: those whose first question,
 * of one option, Ani answers rightly with `A`, and the others.
 */
const SUBTESTS = [true, true, false, false, true, false, false] as const;

/**
 * The candidate of `page` enters `code`, and ends the practice and each
 * subtest without an answer.
 */
async function takeUnanswered(page: Page, code: string): Promise<void> {
  await enterCode(page, code);
  await page.getByRole("button", { name: "Start" }).click();
  // The practice and each subtest but the last end their part.
  let ended = 0;
  while (ended < SUBTESTS.length) {
    await endPart(page);
    ended += 1;
  }
  await endTest(page);
  await expectPage(page, "Done. All your answers are saved.");
}

test("a candidate of UTBK SNBT practises, takes the seven subtests in order, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("utbk-snbt");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "utbk-snbt",
    test: "UTBK SNBT",
    candidates: [ANI, BUDI, CITRA],
    mark: MARK,
    scoreReports: true,
  });

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await ani.getByRole("button", { name: "Start" }).click();

  // The practice asks one question of each kind.
  await screenReaderRun(runs, ani, 5);
  await runs.run("three kinds of question", async () => {
    await expectOptions(ani, "ABCDE");
    await answer(ani, "A");
    await open(ani, 2, 3);
    await answerStatements(ani, ["Salah", "Benar", "Salah"]);
    await expectSaved(ani);
    await open(ani, 3, 3);
    await ani.getByRole("textbox").fill("3");
    await expectSaved(ani);
  });
  await endPart(ani);

  // Each subtest, ended before its time.
  for (const [index, answers] of SUBTESTS.entries()) {
    if (answers) {
      await answer(ani, "A");
    }
    if (index < SUBTESTS.length - 1) {
      await endPart(ani);
    }
  }
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");

  // Budi and Citra answer nothing.
  await takeUnanswered(await newPage(browser), codeOf(BUDI));
  await takeUnanswered(await newPage(browser), codeOf(CITRA));

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOnceScored(administrator, id, 3);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), "641.42");
  });
  // A score of each subtest, and none of the whole test.
  await runs.run("subtest scores read", async () => {
    await expect(ani.locator(".total .label")).toHaveText(
      estimate("Penalaran Umum"),
    );
    await expect(ani.locator(".values dt")).toHaveText(
      [
        "Pengetahuan dan Pemahaman Umum",
        "Pemahaman Bacaan dan Menulis",
        "Pengetahuan Kuantitatif",
        "Literasi Ilmu Pengetahuan",
        "Literasi Bahasa Inggris",
        "Penalaran Matematika",
      ].map(estimate),
    );
  });
  // Of three candidates, one point where the others have none is 1.41
  // deviations above their mean of 1/3, and a subtest that nobody scored is
  // at the mean.
  await runs.run("standardised score", async () => {
    await expect(ani.locator(".total .score")).toHaveText("641.42");
    await expect(ani.locator(".values dd")).toHaveText([
      "641.42",
      "500",
      "500",
      "641.42",
      "500",
      "500",
    ]);
  });
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded"],
  );
  await deliveryRuns(runs, administrator, id, [
    "items shared with another examination",
  ]);
  await admissionRuns(runs, browser, {
    programme: "utbk-snbt",
    test: "UTBK SNBT",
  });
  await identityRuns(
    runs,
    browser,
    { programme: "utbk-snbt", test: "UTBK SNBT" },
    ["slip with photo and room"],
  );
  await terminatedRuns(runs, browser, {
    programme: "utbk-snbt",
    test: "UTBK SNBT",
    rank: ["SCORE"],
  });
  runs.write();
});
