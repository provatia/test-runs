import { expect, type Page } from "@playwright/test";
import { checkAnswers, endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination } from "../../steps/staff.ts";
import {
  answer,
  endControl,
  expectPlace,
  newPage,
  open as openQuestion,
  option,
  publishExamination,
} from "../../steps/simulation.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import { deliveryRuns, noQuestionBeforeStart } from "../steps/delivery.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  answerEach,
  answeredCountRun,
  answeredRuns,
  beforeEndRuns,
  detailsRun,
  expectOptions,
  keyShown,
  optionOf,
  timeLeftRun,
} from "../steps/question-screen.ts";
import {
  openScoreBoard,
  rankRun,
  reportRuns,
  scoreBoardRun,
} from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

/** The number of questions of the first part, and of the first of Manajerial. */
const QUESTIONS = 135;
const FIRST_MANAJERIAL = 91;

/** The questions that Ani answers with their best options. */
const BEST = ["TEKNIS-01", "TEKNIS-02", "MANAJERIAL-01", "WAWANCARA-01"];

/**
 * The label of the best option of the question `key`, or of the one `after`
 * places from it: of five in Teknis, and in the others of four, which weigh 4
 * to 1.
 */
function optionAfter(key: string, after = 0): string {
  return optionOf(key, after, key.startsWith("TEKNIS") ? "ABCDE" : "ABCD");
}

/** The label with which Ani answers the question `key` in the end. */
function chosen(key: string): string {
  return optionAfter(key, BEST.includes(key) ? 0 : 3);
}

/** Opens question `number` of the first part from the list of questions. */
async function open(page: Page, number: number): Promise<void> {
  await openQuestion(page, number, QUESTIONS);
}

test("a candidate of PPPK enters, answers the first part and the interview, ends, and reads the result, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "pppk",
    test: "PPPK",
    candidates: [ANI],
    mark: MARK,
    endWaits: true,
    atCompletion: true,
    rank: { outcomes: rankOutcomes("pppk"), isRead: false },
    scoreBoard: true,
    scoreReports: true,
  });

  // Ani enters, admitted by her code, and starts the attempt.
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await noQuestionBeforeStart(runs, ani);
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);

  // The question screen of the first part.
  await expectPlace(ani, 1, QUESTIONS);
  await timeLeftRun(runs, ani);
  await runs.run("five and four options", async () => {
    await expect(ani.getByRole("radio")).toHaveCount(5);
    await open(ani, FIRST_MANAJERIAL);
    await expectOptions(ani, "ABCD");
    await open(ani, 1);
  });
  await answer(ani, "A");
  await answeredCountRun(runs, ani);
  await answeredRuns(runs, ani, "A");

  // The candidate moves across the sections, and changes an answer.
  await runs.run("any question in any order", async () => {
    await open(ani, FIRST_MANAJERIAL);
    await answer(ani, "B");
    await open(ani, 2);
    await answer(ani, "B");
    await open(ani, FIRST_MANAJERIAL);
    await expect(option(ani, "B")).toBeChecked();
    await answer(ani, "A");
  });

  // Before the end of the part, with questions not answered.
  await beforeEndRuns(runs, ani, QUESTIONS - 3);

  // Ani answers every question of the first part, as its end waits for every
  // answer: Teknis 10, Manajerial 28, and Sosial Kultural 20.
  await answerEach(ani, QUESTIONS, chosen);
  await checkAnswers(ani);
  await endControl(ani).click();

  // The interview, for 13.
  for (let number = 1; number <= 10; number += 1) {
    await expectPlace(ani, QUESTIONS + number, QUESTIONS + 10);
    await answer(ani, chosen(await keyShown(ani)));
    if (number < 10) {
      await ani.locator('[part="next"]').click();
    }
  }
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*71\s+of 670\s*$/);
  });

  // The board, which anyone with its address reads.
  const board = await openScoreBoard(browser, id);

  // The results.
  await closeExamination(administrator, id, true);
  await rankRun(runs, administrator, id, 1);
  await scoreBoardRun(runs, board, {
    releasedAtOpening: 1,
    columns: [
      ["Total", 670],
      ["Kompetensi Teknis", 450],
      ["Kompetensi Manajerial dan Sosial Kultural", 180],
      ["Wawancara", 40],
    ],
    rows: [["71", "10", "48", "13"]],
    candidates: [ANI],
  });
  await expectResult(ani, codeOf(ANI), "71 of 670");
  await runs.run("section scores read", async () => {
    await expect(ani.locator(".values dt")).toHaveText([
      "Kompetensi Teknis",
      "Kompetensi Manajerial dan Sosial Kultural",
      "Wawancara",
    ]);
    await expect(ani.locator(".values dd")).toHaveText([
      /^10\s+of 450$/,
      /^48\s+of 180$/,
      /^13\s+of 40$/,
    ]);
  });
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded", "report verified by code"],
  );
  await deliveryRuns(runs, administrator, id, ["report of the examination"]);
});

takenByEachHand({ programme: "pppk", test: "PPPK" });
