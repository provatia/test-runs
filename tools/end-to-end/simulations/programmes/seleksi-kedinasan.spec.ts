import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination } from "../../steps/staff.ts";
import {
  cutRun,
  deliveryRuns,
  noQuestionBeforeStart,
  tieRun,
} from "../steps/delivery.ts";
import {
  answer,
  endPart,
  expectPlace,
  newPage,
  publishExamination,
} from "../../steps/simulation.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import { answerEach, detailsRun, optionOf } from "../steps/question-screen.ts";
import {
  openScoreBoard,
  rankRun,
  reportRuns,
  scoreBoardRun,
} from "../steps/results.ts";
import { test } from "../steps/runs.ts";
import {
  COLUMNS,
  expectFullSections,
  least,
  questionRuns,
  QUESTIONS,
  tiedInSkd,
} from "../steps/skd.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/** The label of the cut of SKD, which passes three times the places. */
const CUT_LABEL =
  "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13";

/** The number of the last question of TPA and TBI, which follow SKD, and of the psychological test. */
const [TPA_TBI, PSYCHOLOGY] = [QUESTIONS + 25, QUESTIONS + 35] as const;

/** Goes on from the break on `page` to the psychological test. */
async function endBreak(page: Page): Promise<void> {
  await expect(
    page.getByText(/^Waktu bagian berikutnya berjalan/),
  ).toBeVisible();
  await page.locator('provatia-navigation [part="next"]').click();
}

/** Answers with `A` each question of the part on `page`, from `first` to `last`. */
async function answerPart(
  page: Page,
  first: number,
  last: number,
): Promise<void> {
  for (let number = first; number <= last; number += 1) {
    await expectPlace(page, number, last);
    await answer(page, "A");
    if (number < last) {
      await page.locator('[part="next"]').click();
    }
  }
}

/** Ends SKD on `page`, and each part after it without an answer. */
async function endEachPart(page: Page): Promise<void> {
  await endPart(page);
  await expectPlace(page, QUESTIONS + 1, TPA_TBI);
  await endPart(page);
  await endBreak(page);
  await expectPlace(page, TPA_TBI + 1, PSYCHOLOGY);
  await endTest(page);
}

/**
 * Answers each question of SKD on `page` from the first, with the option
 * `chosen` gives it, and each of TPA and TBI and of the psychological test,
 * and ends the test.
 */
async function takeTest(
  page: Page,
  chosen: (key: string) => string,
): Promise<void> {
  await answerEach(page, QUESTIONS, chosen);
  await endPart(page);
  await answerPart(page, QUESTIONS + 1, TPA_TBI);
  await endPart(page);
  await endBreak(page);
  await answerPart(page, TPA_TBI + 1, PSYCHOLOGY);
  await endTest(page);
  await expectPage(page, "Done. All your answers are saved.");
}

test("a candidate of Seleksi Kedinasan takes SKD and the two sittings of Seleksi Lanjutan of PKN STAN, ends, and reads the result, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "seleksi-kedinasan",
    test: "Seleksi Kedinasan",
    candidates: [ANI, BUDI],
    mark: MARK,
    endWaits: true,
    atCompletion: true,
    rank: {
      outcomes: rankOutcomes("seleksi-kedinasan"),
      isRead: false,
      // Three times the places pass SKD, of those who meet its thresholds.
      cut: {
        places: 1,
        multiple: 3,
        label: CUT_LABEL,
        eligible: "PASS",
      },
    },
    scoreBoard: true,
    scoreReports: true,
  });

  // Ani enters, admitted by her code, and starts the attempt.
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await noQuestionBeforeStart(runs, ani);
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);

  // The question screen of SKD.
  await questionRuns(runs, ani);

  // Ani answers every question of SKD with its best option, for 550.
  await takeTest(ani, optionOf);
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*550\s+of 550\s*$/);
  });

  // Budi answers one question of TWK rightly, and every other with the
  // option that scores least: 5, and 1 for each of the 45 of TKP, for 50.
  // Meanwhile anyone with the address reads the board.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await budi.getByRole("button", { name: "Start" }).click();
  const board = await openScoreBoard(browser, id);
  await takeTest(budi, (key) =>
    key === "TWK-01" ? optionOf(key) : least(key),
  );

  // The results.
  await closeExamination(administrator, id, true);
  await rankRun(runs, administrator, id, 2);
  await scoreBoardRun(runs, board, {
    releasedAtOpening: 1,
    columns: COLUMNS,
    rows: [
      ["550", "150", "175", "225"],
      ["50", "5", "0", "45"],
    ],
    candidates: [ANI, BUDI],
  });
  await expectResult(ani, codeOf(ANI), "550 of 550");
  await runs.run("score at end is the result", async () => {
    await expect(ani.locator(".total")).toContainText("550");
  });
  await runs.run("section scores read", async () => {
    await expectFullSections(ani);
  });
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded", "report verified by code"],
  );
  await deliveryRuns(runs, administrator, id, [
    "report of the examination",
    "cut of the rank",
  ]);
});

test("three times the places of Seleksi Kedinasan pass its cut, and every entry tied at it, as the rules of its owner ask", async ({
  browser,
  runs,
}) => {
  await cutRun(runs, browser, {
    programme: "seleksi-kedinasan",
    test: "Seleksi Kedinasan",
    label: CUT_LABEL,
    end: endEachPart,
  });
});

test("three candidates of Seleksi Kedinasan with equal totals of SKD rank by TKP, then TIU, then TWK, as the regulation says", async ({
  browser,
  runs,
}) => {
  await tieRun(runs, browser, {
    programme: "seleksi-kedinasan",
    test: "Seleksi Kedinasan",
    score: "5 of 550",
    tied: tiedInSkd(endEachPart),
  });
});

takenByEachHand({ programme: "seleksi-kedinasan", test: "Seleksi Kedinasan" });
