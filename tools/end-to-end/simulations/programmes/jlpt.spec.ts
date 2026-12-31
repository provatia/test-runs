import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  answer,
  endPart,
  estimate,
  newPage,
  publishExamination,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  expectOptions,
  playsOnRun,
  sharedPlaysOnceRun,
} from "../steps/question-screen.ts";
import {
  resultLaterRun,
  scoresReadRun,
  type ShownScore,
} from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

/** programmes/coverage#One level of several */
test("a candidate of JLPT N5 reads kanji with their readings, takes the three parts, hears the recording of Listening play on through its questions, and reads the scaled scores, whether they passed, and the share of each area once released, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "jlpt",
    test: "JLPT N5",
    candidates: [ANI],
    mark: MARK,
    scoreReports: true,
  });

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await ani.getByRole("button", { name: "Start" }).click();
  await runs.run("four options", async () => {
    await expectOptions(ani, "ABCD");
  });
  await runs.run("japanese in its font", async () => {
    await expect(ani.locator('provatia-item p[lang="ja"]')).toHaveCSS(
      "font-family",
      /Hiragino|Noto Sans (CJK )?JP|Yu Gothic|Meiryo/,
    );
  });
  await answer(ani, "A");
  await endPart(ani);
  // Grammar・Reading writes its kanji with their readings.
  await runs.run("reading over kanji", async () => {
    await expect(ani.locator('provatia-item p[lang="ja"] ruby')).toHaveText(
      "茶ちゃ",
    );
    await expect(
      ani.locator('provatia-item p[lang="ja"] ruby rt'),
    ).toBeVisible();
  });
  await endPart(ani);
  // Listening, from question 44 of 67.
  await playsOnRun(runs, ani, 45, 67);
  await sharedPlaysOnceRun(runs, ani);
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), "3 of 180");
  });
  // One right answer of the 43 of Language Knowledge・Reading, Vocabulary's,
  // which gives 3 of its 120 points.
  const area = (name: string) =>
    estimate(`${name}, correct responses (A from 67%, B from 34%)`);
  const scores: readonly ShownScore[] = [
    [estimate("Total"), "3 of 180"],
    [estimate("Lulus N5, A1 CEFR (passed N5, CEFR A1)"), "No"],
    [estimate("Language Knowledge (Vocabulary/Grammar)・Reading"), "3 of 120"],
    [estimate("Listening"), "0 of 60"],
    [area("Vocabulary"), "C"],
    [area("Grammar"), "C"],
    [area("Reading"), "C"],
  ];
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    scores,
  );
});

takenByEachHand({ programme: "jlpt", test: "JLPT N5" });
