import { expect, type Page, test } from "@playwright/test";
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
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import {
  admissionRuns,
  deliveryRuns,
  identityRuns,
  noQuestionBeforeStart,
  startCodeRun,
} from "../steps/delivery.ts";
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

/**
 * The number of questions of the first part, and of the first of
 * Manajerial, whose options weigh 4 to 1 from `A` in its first question.
 */
const QUESTIONS = 135;
const FIRST_MANAJERIAL = 91;
const FIRST_SOSIAL_KULTURAL = 116;

/**
 * The label of the option that scores least in question `number` of the
 * first part: one that is not correct in Teknis, whose correct option is `A`
 * in its first question, `B` in the second, and so on round; and the one of
 * weight 1 in the others, whose options weigh 4 to 1 from `A` in their first.
 */
function least(number: number): string {
  if (number < FIRST_MANAJERIAL) {
    return "ABCDE"[number % 5] ?? "";
  }
  const first =
    number >= FIRST_SOSIAL_KULTURAL ? FIRST_SOSIAL_KULTURAL : FIRST_MANAJERIAL;
  return "ABCD"[(number - first + 3) % 4] ?? "";
}

/** Opens question `number` of the first part from the list of questions. */
async function open(page: Page, number: number): Promise<void> {
  await openQuestion(page, number, QUESTIONS);
}

test("a candidate of PPPK enters, answers the first part and the interview, ends, and reads the result, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("pppk");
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
  await answeredRuns(runs, ani, "A");

  // The candidate moves across the sections, and changes an answer: Teknis
  // 10, and Manajerial 4.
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

  // Ani answers every other question of the first part with the option that
  // scores least, as the part's end waits for every answer: Teknis 10,
  // Manajerial 28, and Sosial Kultural 20.
  await open(ani, 1);
  for (let number = 1; number <= QUESTIONS; number += 1) {
    await expectPlace(ani, number, QUESTIONS);
    if (![1, 2, FIRST_MANAJERIAL].includes(number)) {
      await answer(ani, least(number));
    }
    if (number < QUESTIONS) {
      await ani.locator('[part="next"]').click();
    }
  }
  await checkAnswers(ani);
  await endControl(ani).click();

  // The interview, of which Ani answers the first question with the option
  // that weighs 4 and the others with the one that weighs 1, for 13.
  await answer(ani, "A");
  for (let index = 1; index < 10; index += 1) {
    await ani.locator('[part="next"]').click();
    await expectPlace(ani, QUESTIONS + 1 + index, QUESTIONS + 10);
    await answer(ani, "ABCD"[(index + 3) % 4] ?? "");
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
  runs.write();
});

test("the staff of PPPK admit its candidates, release the start code, and see who waits, as the rules of its owner ask", async ({
  browser,
}) => {
  const runs = new Runs("pppk");
  const simulation = { programme: "pppk", test: "PPPK" };
  await admissionRuns(runs, browser, simulation);
  await startCodeRun(runs, browser, simulation);
  await identityRuns(runs, browser, simulation, [
    "photo beside the waiting entry",
  ]);
  runs.write();
});
