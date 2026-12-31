import { expect, type Page } from "@playwright/test";
import { checkAnswers } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, giveNeeded } from "../../steps/staff.ts";
import {
  deliveryRuns,
  entriesOf,
  noQuestionBeforeStart,
  tieRun,
} from "../steps/delivery.ts";
import {
  answer,
  endControl,
  endPartOrTest,
  estimate,
  expectPlace,
  newPage,
  open,
  option,
  publishExamination,
} from "../../steps/simulation.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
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
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/** The number of questions of SKB. */
const QUESTIONS = 100;

/** What a candidate reads the final score of both stages by. */
const FINAL_SCORE = estimate("Nilai akhir");

/**
 * Answers each question on `page` from the first, with the option that
 * `chosen` gives its key, and ends the test.
 */
async function takeTest(
  page: Page,
  chosen: (key: string) => string,
): Promise<void> {
  await answerEach(page, QUESTIONS, chosen);
  // The part after SKB is presented to nobody whose entry does not name
  // it, so the page before the end offers the end of the part.
  await checkAnswers(page);
  await endControl(page).click();
  await expectPage(page, "Done. All your answers are saved.");
}

/**
 * Gives no entry of the examination `id` an interview, which a result would
 * await: none takes the psychological test, with which it comes.
 */
async function giveNoInterview(administrator: Page, id: string): Promise<void> {
  for (const entry of await entriesOf(administrator, id)) {
    const given = await administrator.request.put(
      `/v1/examinations/${id}/entries/${entry.id}/outcomes/WAWANCARA`,
      {
        headers: {
          Origin: new URL(administrator.url()).origin,
          "If-Match": "*",
        },
        data: { value: null },
      },
    );
    expect(given.status(), await given.text()).toBe(200);
  }
}

test("a candidate of SKB CPNS enters, meets its 100 questions in an order of their own, ends, and is ranked with their SKD score, as the journey sheet says", async ({
  browser,
  runs,
}) => {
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
  await giveNoInterview(administrator, id);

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
  const first = optionOf(await keyShown(ani));
  await answer(ani, first);
  await answeredCountRun(runs, ani);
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
  await takeTest(ani, optionOf);
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*500\s+of 500\s*$/);
  });
  // Meanwhile anyone with the address reads the board.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await budi.getByRole("button", { name: "Start" }).click();
  const board = await openScoreBoard(browser, id);
  await takeTest(budi, (key) => optionOf(key, 1));

  // The results.
  await closeExamination(administrator, id, true);
  await rankRun(runs, administrator, id, 2);
  await scoreBoardRun(runs, board, {
    releasedAtOpening: 1,
    columns: [
      ["Total", 500],
      [FINAL_SCORE, 100],
    ],
    rows: [
      ["500", "92"],
      ["0", "40"],
    ],
    candidates: [ANI, BUDI],
  });
  await expectResult(ani, codeOf(ANI), "500 of 500");
  await runs.run("final score read", async () => {
    await expect(ani.locator(".values dt")).toHaveText([FINAL_SCORE]);
    await expect(ani.locator(".values dd")).toHaveText([/^92\s+of 100$/]);
  });
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded", "report verified by code"],
  );
  await deliveryRuns(runs, administrator, id, ["report of the examination"]);
});

test("of two candidates of SKB CPNS with equal final scores the one with the higher SKD ranks first, as the regulation says", async ({
  browser,
  runs,
}) => {
  /** Answers `count` questions rightly, for 5 points each, and ends the test. */
  const takes = (count: number) => async (page: Page) => {
    for (let number = 1; number <= count; number += 1) {
      await open(page, number, QUESTIONS);
      await answer(page, optionOf(await keyShown(page)));
    }
    await endPartOrTest(page);
  };
  // 40% of 473 of 550, and 40% of 440 with 60% of 20 of 500, are 34.4 each.
  await tieRun(runs, browser, {
    programme: "skb-cpns",
    test: "SKB CPNS",
    score: "34.4 of 100",
    tied: [
      { needed: { scores: { "Nilai SKD": "473" } }, take: takes(0) },
      { needed: { scores: { "Nilai SKD": "440" } }, take: takes(4) },
    ],
    prepare: giveNoInterview,
  });
});

takenByEachHand({
  programme: "skb-cpns",
  test: "SKB CPNS",
  entries: [{ needed: { scores: { "Nilai SKD": "440" } } }],
});
