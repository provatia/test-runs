import { expect, type Page, test } from "@playwright/test";
import { checkAnswers, endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination } from "../../steps/staff.ts";
import {
  admissionRuns,
  cutRun,
  deliveryRuns,
  identityRuns,
  noQuestionBeforeStart,
  startCodeRun,
} from "../steps/delivery.ts";
import {
  answer,
  endControl,
  expectPlace,
  newPage,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import { answerEach, detailsRun, optionOf } from "../steps/question-screen.ts";
import {
  openScoreBoard,
  rankRun,
  reportRuns,
  scoreBoardRun,
} from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";
import {
  COLUMNS,
  expectFullSections,
  least,
  questionRuns,
  QUESTIONS,
} from "../steps/skd.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/** The label of the cut of SKD, which passes three times the places. */
const CUT_LABEL =
  "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13";

/** The number of questions of Seleksi Lanjutan, after SKD. */
const FURTHER = 30;

/**
 * Answers each question of SKD on `page` from the first, with the option
 * `chosen` gives it, ends SKD, and answers each of Seleksi Lanjutan with
 * `A`, and ends the test.
 */
async function takeTest(
  page: Page,
  chosen: (key: string) => string,
): Promise<void> {
  await answerEach(page, QUESTIONS, chosen);
  await checkAnswers(page);
  await endControl(page).click();
  for (let index = 1; index <= FURTHER; index += 1) {
    await expectPlace(page, QUESTIONS + index, QUESTIONS + FURTHER);
    await answer(page, "A");
    if (index < FURTHER) {
      await page.locator('[part="next"]').click();
    }
  }
  await endTest(page);
  await expectPage(page, "Done. All your answers are saved.");
}

test("a candidate of Seleksi Kedinasan takes SKD and Seleksi Lanjutan of PKN STAN, ends, and reads the result, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("seleksi-kedinasan");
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
  runs.write();
});

test("the staff of Seleksi Kedinasan admit its candidates, release the start code, and see who waits, as the rules of its owner ask", async ({
  browser,
}) => {
  const runs = new Runs("seleksi-kedinasan");
  const simulation = {
    programme: "seleksi-kedinasan",
    test: "Seleksi Kedinasan",
  };
  await admissionRuns(runs, browser, simulation);
  await startCodeRun(runs, browser, simulation);
  await identityRuns(runs, browser, simulation, [
    "photo beside the waiting entry",
  ]);
  runs.write();
});

test("three times the places of Seleksi Kedinasan pass its cut, and every entry tied at it, as the rules of its owner ask", async ({
  browser,
}) => {
  const runs = new Runs("seleksi-kedinasan");
  await cutRun(runs, browser, {
    programme: "seleksi-kedinasan",
    test: "Seleksi Kedinasan",
    label: CUT_LABEL,
    end: async (page) => {
      await checkAnswers(page);
      await endControl(page).click();
      await expectPlace(page, QUESTIONS + 1, QUESTIONS + FURTHER);
      await endTest(page);
    },
  });
  runs.write();
});
