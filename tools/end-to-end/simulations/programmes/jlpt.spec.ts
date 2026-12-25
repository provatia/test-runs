import { expect, test } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  answer,
  endPart,
  estimate,
  newPage,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { expectOptions } from "../steps/question-screen.ts";
import { scoresReadRun, type ShownScore } from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

test("a candidate of JLPT N5 reads kanji with their readings, takes the three parts, and reads the scaled scores, whether they passed, and the share of each area once released, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("jlpt");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "jlpt",
    test: "JLPT",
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
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  const scoresAtEnd = await ani.locator(".score").count();

  await closeExamination(administrator, id);
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    expect(scoresAtEnd, "scores shown on the end page").toBe(0);
    await expectResult(ani, codeOf(ANI), "0 of 180");
  });
  // One right answer of Vocabulary's 21, and none of the other areas.
  const area = (name: string) =>
    estimate(`${name}, correct responses (A from 67%, B from 34%)`);
  const scores: readonly ShownScore[] = [
    [estimate("Total"), "0 of 180"],
    [estimate("Lulus N5, A1 CEFR (passed N5, CEFR A1)"), "No"],
    [estimate("Language Knowledge (Vocabulary/Grammar)・Reading"), "0 of 120"],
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
  runs.write();
});
