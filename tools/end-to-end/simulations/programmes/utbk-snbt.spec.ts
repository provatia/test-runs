import { type Page } from "@playwright/test";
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
} from "../../steps/simulation.ts";
import { deliveryRuns } from "../steps/delivery.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  reportRuns,
  resultLaterRun,
  scoresReadRun,
  terminatedRuns,
} from "../steps/results.ts";
import {
  answerStatements,
  expectOptions,
  screenReaderRun,
} from "../steps/question-screen.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };
const CITRA = { name: "Citra Lestari", reference: `${MARK}-3` };

/**
 * The subtests after the practice, in order: the numbers of their questions,
 * and the points of Ani, Budi, and Citra. `A` answers the first question of
 * each rightly, and `D` the fourth.
 */
const SUBTESTS: readonly {
  readonly first: number;
  readonly last: number;
  readonly points: readonly [number, number, number];
}[] = [
  { first: 4, last: 33, points: [1, 0, 0] },
  { first: 34, last: 53, points: [0, 0, 0] },
  { first: 54, last: 73, points: [1, 1, 0] },
  { first: 74, last: 93, points: [0, 1, 0] },
  { first: 94, last: 123, points: [2, 1, 0] },
  { first: 124, last: 143, points: [0, 1, 1] },
  { first: 144, last: 163, points: [0, 1, 2] },
];

/** How a result and its report show `score`, which rests on all three. */
function amongThree(score: string): string {
  return `${score} among 3 candidates`;
}

/**
 * The candidate of `page`, whose points stand at `place` of each subtest's,
 * ends the practice and each subtest, before its time.
 */
async function takeSubtests(page: Page, place: 0 | 1 | 2): Promise<void> {
  await endPart(page);
  for (const [index, { first, last, points }] of SUBTESTS.entries()) {
    if (points[place] > 0) {
      await answer(page, "A");
    }
    if (points[place] > 1) {
      await open(page, first + 3, last);
      await answer(page, "D");
    }
    await (index < SUBTESTS.length - 1 ? endPart(page) : endTest(page));
  }
  await expectPage(page, "Done. All your answers are saved.");
}

test("a candidate of UTBK SNBT practises, takes the seven subtests in order, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
  runs,
}) => {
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
  await takeSubtests(ani, 0);
  for (const [candidate, place] of [
    [BUDI, 1],
    [CITRA, 2],
  ] as const) {
    const page = await newPage(browser);
    await enterCode(page, codeOf(candidate));
    await page.getByRole("button", { name: "Start" }).click();
    await takeSubtests(page, place);
  }

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOnceScored(administrator, id, 3);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), amongThree("641.42"));
  });
  // A score of each subtest, and none of the whole test: where Ani alone has
  // a point it is 1.41 deviations above the mean of 1/3 of the three, where
  // Budi has one too 0.71, and where nobody has any at the mean.
  await scoresReadRun(
    runs,
    "subtest scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [estimate("Penalaran Umum"), amongThree("641.42")],
      [estimate("Pengetahuan dan Pemahaman Umum"), amongThree("500")],
      [estimate("Pemahaman Bacaan dan Menulis"), amongThree("570.71")],
      [estimate("Pengetahuan Kuantitatif"), amongThree("429.29")],
      [estimate("Literasi Ilmu Pengetahuan"), amongThree("622.47")],
      [estimate("Literasi Bahasa Inggris"), amongThree("358.58")],
      [estimate("Penalaran Matematika"), amongThree("377.53")],
    ],
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded"],
  );
  await deliveryRuns(runs, administrator, id, [
    "items shared with another examination",
  ]);
  await terminatedRuns(runs, browser, {
    programme: "utbk-snbt",
    test: "UTBK SNBT",
    rank: ["SCORE"],
  });
});

takenByEachHand({ programme: "utbk-snbt", test: "UTBK SNBT" });
