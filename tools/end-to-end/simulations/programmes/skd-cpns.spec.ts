import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination } from "../../steps/staff.ts";
import { newPage, place, publishExamination } from "../../steps/simulation.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import {
  cutRun,
  deliveryRuns,
  noQuestionBeforeStart,
  tieRun,
} from "../steps/delivery.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import { answerEach, detailsRun, optionOf } from "../steps/question-screen.ts";
import {
  openScoreBoard,
  rankRun,
  reportRuns,
  scoreBoardRun,
} from "../steps/results.ts";
import { roomRuns } from "../steps/room.ts";
import { test } from "../steps/runs.ts";
import {
  COLUMNS,
  expectFullSections,
  FIRST_TIU,
  FIRST_TKP,
  least,
  questionRuns,
  QUESTIONS,
  tiedInSkd,
} from "../steps/skd.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/**
 * The label of the cut of SKD: three times the places of a position, of
 * those who meet the thresholds, pass to SKB.
 */
const CUT_LABEL =
  "3 × kebutuhan Jabatan, Peraturan Menteri PANRB Nomor 18 Tahun 2026, Pasal 28 ayat (5)";

/**
 * Reads each answer of the kernel to `page` about an attempt from now on;
 * the function returned resolves, once each read so far has ended, to the
 * paths of those that hold a correct response or an explanation.
 */
function kernelAnswersSolving(page: Page): () => Promise<string[]> {
  const reads: Promise<string | undefined>[] = [];
  page.on("response", (response) => {
    const { pathname } = new URL(response.url());
    if (pathname.startsWith("/v1/attempts/")) {
      reads.push(
        response.text().then(
          (body) =>
            /Pembahasan|correct_responses|qti-correct-response/.test(body)
              ? pathname
              : undefined,
          // A body the browser has dropped, as one of a request it
          // cancelled, holds nothing the candidate read.
          () => undefined,
        ),
      );
    }
  });
  return async () =>
    (await Promise.all(reads)).filter((path) => path !== undefined);
}

/** platform/score-board#Board of SKD CPNS */
test("a candidate of SKD CPNS enters, moves through its 110 questions, ends, and reads the result, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "skd-cpns",
    test: "SKD CPNS",
    candidates: [ANI, BUDI],
    mark: MARK,
    endWaits: true,
    atCompletion: true,
    solutions: "at_close",
    rank: {
      outcomes: rankOutcomes("skd-cpns"),
      isRead: true,
      cut: { places: 1, multiple: 3, label: CUT_LABEL, eligible: "PASS" },
    },
    scoreBoard: true,
    scoreReports: true,
  });

  // Ani enters, admitted by her code, and starts the attempt; every answer
  // of the kernel to her browser is read for a solution.
  const ani = await newPage(browser);
  const solving = kernelAnswersSolving(ani);
  await enterCode(ani, codeOf(ANI));
  await runs.run("start without invigilator", async () => {
    await expect(
      ani.getByRole("button", { name: "Start" }).or(place(ani)),
    ).toBeVisible();
  });
  await noQuestionBeforeStart(runs, ani);
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);

  // The question screen.
  await questionRuns(runs, ani);

  // Ani answers every question with its best option, for 550.
  const keys = await answerEach(ani, QUESTIONS, optionOf);
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*550\s+of 550\s*$/);
  });

  // While the examination is open, her review gives her answers alone.
  const correct = ani.getByText("Your answer, correct", { exact: true });
  await ani.getByRole("button", { name: "See my answers" }).click();
  await expect(
    ani.getByRole("heading", { name: `Question ${String(QUESTIONS)}` }),
  ).toBeVisible();
  const solvedBeforeClose = [await correct.count(), await solving()];

  // Budi answers one question of TWK rightly, and every other with the
  // option that scores least, as the end waits for every answer: 5, and 1
  // for each of the 45 of TKP, for 50. Meanwhile anyone with the address
  // reads the board.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await budi.getByRole("button", { name: "Start" }).click();
  const board = await openScoreBoard(browser, id);
  await answerEach(budi, QUESTIONS, (key) =>
    key === "TWK-01" ? optionOf(key) : least(key),
  );
  await endTest(budi);
  await expectPage(budi, "Done. All your answers are saved.");

  // The results.
  await closeExamination(administrator, id, true);
  // Ani's row alone while Budi answered, and his once released.
  await scoreBoardRun(runs, board, {
    releasedAtOpening: 1,
    columns: COLUMNS,
    rows: [
      ["550", "150", "175", "225"],
      ["50", "5", "0", "45"],
    ],
    candidates: [ANI, BUDI],
  });
  await rankRun(runs, administrator, id, 2);
  await expectResult(ani, codeOf(ANI), "550 of 550");
  await expectResult(budi, codeOf(BUDI), "50 of 550");
  await runs.run("score at end is the result", async () => {
    await expect(ani.locator(".total")).toContainText("550");
  });
  await runs.run("section scores read", async () => {
    await expect(ani.locator(".total")).toContainText("Total");
    await expectFullSections(ani);
  });
  await runs.run("rank read by candidate", async () => {
    await expect(ani.getByText("Rank 1 of 2", { exact: true })).toBeVisible();
  });
  await runs.run("cut read by candidate", async () => {
    await expect(ani.getByText("You are within the cut")).toContainText(
      CUT_LABEL,
    );
    await expect(
      ani.getByText(
        "The cut marks the ranks that this rule of the testing programme passes to its next stage. It is no decision of the programme's owner.",
      ),
    ).toBeVisible();
    // Budi, below a threshold, is outside it, whatever his rank.
    await expect(budi.getByText("You are outside the cut")).toBeVisible();
  });
  await ani
    .getByRole("button", { name: "See the answers and explanations" })
    .click();
  await runs.run("correct answer of each question", async () => {
    expect(solvedBeforeClose).toEqual([0, []]);
    await expect(correct).toHaveCount(QUESTIONS);
    expect(await solving()).not.toEqual([]);
    for (const number of [1, FIRST_TIU, FIRST_TKP, QUESTIONS]) {
      const best = ani
        .getByRole("article", { name: `Question ${String(number)}` })
        .getByRole("radio")
        .nth("ABCDE".indexOf(optionOf(keys[number - 1] ?? "")));
      await expect(best).toBeChecked();
      await expect(best).toHaveAccessibleName(/Your answer, correct$/);
    }
  });
  await runs.run("explanation of each question", async () => {
    expect(solvedBeforeClose).toEqual([0, []]);
    await expect(
      ani.getByRole("heading", { name: "Explanation", exact: true }),
    ).toHaveCount(QUESTIONS);
    await expect(
      ani.getByText("Pembahasan soal ini.", { exact: true }),
    ).toHaveCount(QUESTIONS);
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

test("the staff of a room see who waits, admit, refuse, release the start code, and move a candidate, as the rules of the owners ask", async ({
  browser,
  runs,
}) => {
  await roomRuns(runs, browser);
});

test("three times the places of SKD CPNS pass its cut, and every entry tied at it, as the rules of its owner ask", async ({
  browser,
  runs,
}) => {
  await cutRun(runs, browser, {
    programme: "skd-cpns",
    test: "SKD CPNS",
    label: CUT_LABEL,
    end: endTest,
  });
});

/** programmes/coverage#Three equal totals */
test("three candidates of SKD CPNS with equal totals rank by TKP, then TIU, then TWK, as the regulation says", async ({
  browser,
  runs,
}) => {
  await tieRun(runs, browser, {
    programme: "skd-cpns",
    test: "SKD CPNS",
    score: "5 of 550",
    tied: tiedInSkd(endTest),
  });
});

takenByEachHand({ programme: "skd-cpns", test: "SKD CPNS" });
