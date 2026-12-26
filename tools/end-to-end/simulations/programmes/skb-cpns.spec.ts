import { expect, type Page, test } from "@playwright/test";
import { checkAnswers } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, giveNeeded } from "../../steps/staff.ts";
import {
  admissionRuns,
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
  open,
  option,
  publishExamination,
  questionShown,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import {
  answeredRuns,
  beforeEndRuns,
  detailsRun,
  expectOptions,
  timeLeftRun,
} from "../steps/question-screen.ts";
import {
  openScoreBoard,
  rankRun,
  reportRuns,
  scoreBoardRun,
} from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/** The number of questions of SKB. */
const QUESTIONS = 100;

/**
 * The number of the question shown in the reference simulation: each
 * candidate meets the questions in an order of their own.
 */
async function shown(page: Page): Promise<number> {
  await expect.poll(() => questionShown(page)).toBeDefined();
  return Number(/\d+/.exec((await questionShown(page)) ?? "")?.[0]);
}

/** The label of the correct option of question `number`. */
function correct(number: number): string {
  return "ABCDE"[(number - 1) % 5] ?? "";
}

/** The label of an option that is not correct in question `number`. */
function wrong(number: number): string {
  return "ABCDE"[number % 5] ?? "";
}

/**
 * Answers each question on `page` from the first, with the option `chosen`
 * gives the question's number, and ends the test.
 */
async function takeTest(
  page: Page,
  chosen: (number: number) => string,
): Promise<void> {
  await open(page, 1, QUESTIONS);
  for (let place = 1; place <= QUESTIONS; place += 1) {
    await expectPlace(page, place, QUESTIONS);
    await answer(page, chosen(await shown(page)));
    if (place < QUESTIONS) {
      await page.locator('[part="next"]').click();
    }
  }
  // The part after SKB is presented to nobody whose entry does not name
  // it, so the page before the end offers the end of the part.
  await checkAnswers(page);
  await endControl(page).click();
  await expectPage(page, "Done. All your answers are saved.");
}

test("a candidate of SKB CPNS enters, meets its 100 questions in an order of their own, ends, and is ranked with their SKD score, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("skb-cpns");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "skb-cpns",
    test: "SKB CPNS",
    candidates: [ANI, BUDI],
    mark: MARK,
    endWaits: true,
    atCompletion: true,
    rank: { outcomes: rankOutcomes("skb-cpns"), isRead: false },
    scoreBoard: true,
    scoreReports: true,
  });
  // The SKD scores of the two, which the final score weighs.
  await giveNeeded(administrator, id, ANI, { scores: { "Nilai SKD": "440" } });
  await giveNeeded(administrator, id, BUDI, { scores: { "Nilai SKD": "550" } });

  // Ani enters, admitted by her code, and starts the attempt.
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await noQuestionBeforeStart(runs, ani);
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);

  // The question screen.
  await expectPlace(ani, 1, QUESTIONS);
  await timeLeftRun(runs, ani);
  await runs.run("five options", async () => {
    await expectOptions(ani, "ABCDE");
  });
  const first = correct(await shown(ani));
  await answer(ani, first);
  await answeredRuns(runs, ani, first);

  // The candidate moves to the last question and back, and changes an
  // answer.
  await runs.run("any question in any order", async () => {
    await open(ani, QUESTIONS, QUESTIONS);
    await answer(ani, "B");
    await open(ani, 2, QUESTIONS);
    await answer(ani, "B");
    await open(ani, QUESTIONS, QUESTIONS);
    await expect(option(ani, "B")).toBeChecked();
    await answer(ani, "C");
  });

  // Before the end, with questions not answered.
  await beforeEndRuns(runs, ani, QUESTIONS - 3);

  // Ani answers every question rightly, for 500, and Budi none: with their
  // SKD scores of 440 and 550, their final scores are 92 and 40.
  await takeTest(ani, correct);
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*500\s+of 500\s*$/);
  });
  // Meanwhile anyone with the address reads the board.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await budi.getByRole("button", { name: "Start" }).click();
  const board = await openScoreBoard(browser, id);
  await takeTest(budi, wrong);

  // The results.
  await closeExamination(administrator, id, true);
  await rankRun(runs, administrator, id, 2);
  await scoreBoardRun(runs, board, {
    releasedAtOpening: 1,
    columns: [
      ["Total", 500],
      ["Nilai akhir", 100],
    ],
    rows: [
      ["500", "92"],
      ["0", "40"],
    ],
    candidates: [ANI, BUDI],
  });
  await expectResult(ani, codeOf(ANI), "500 of 500");
  await runs.run("final score read", async () => {
    await expect(ani.locator(".values dt")).toHaveText(["Nilai akhir"]);
    await expect(ani.locator(".values dd")).toHaveText([/^92\s+of 100$/]);
  });
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded", "report verified by code"],
  );
  await deliveryRuns(runs, administrator, id, ["report of the examination"]);
  runs.write();
});

test("the staff of SKB CPNS admit its candidates, release the start code, and see who waits, as the rules of its owner ask", async ({
  browser,
}) => {
  const runs = new Runs("skb-cpns");
  const simulation = { programme: "skb-cpns", test: "SKB CPNS" };
  await admissionRuns(runs, browser, simulation);
  await startCodeRun(runs, browser, simulation);
  await identityRuns(runs, browser, simulation, [
    "photo beside the waiting entry",
  ]);
  runs.write();
});
