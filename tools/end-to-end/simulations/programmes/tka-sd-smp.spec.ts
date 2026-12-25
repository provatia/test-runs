import { expect, test } from "@playwright/test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  answer,
  endPartOrTest,
  estimate,
  expectPlace,
  expectSaved,
  newPage,
  open,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { startCodeRun } from "../steps/delivery.ts";
import {
  answerStatements,
  detailsRun,
  expectOptions,
} from "../steps/question-screen.ts";
import { scoresReadRun } from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

test("a candidate of TKA at SD/MI or SMP/MTs practises, takes the two subjects and their surveys, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("tka-sd-smp");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "tka-sd-smp",
    test: "TKA SD/MI and SMP/MTs",
    candidates: [ANI],
    mark: MARK,
    scoreReports: true,
  });

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await detailsRun(runs, ani, [ANI.name]);

  // The practice asks one question of each kind.
  await expectPlace(ani, 1, 3);
  await runs.run("three kinds of question", async () => {
    await expectOptions(ani, "ABCD");
    await answer(ani, "A");
    await open(ani, 2, 3);
    for (const label of "BC") {
      await ani.getByRole("checkbox", { name: `Pernyataan ${label}` }).click();
    }
    await expect(ani.getByRole("checkbox", { checked: true })).toHaveCount(2);
    await expectSaved(ani);
    await open(ani, 3, 3);
    await answerStatements(ani, ["Benar", "Salah", "Benar"]);
    await expectSaved(ani);
  });
  await endPartOrTest(ani);

  // Matematika, 1 point, its survey, Bahasa Indonesia, and its survey,
  // each numbered on from the questions before it.
  let before = 3;
  for (const [count, answers] of [
    [30, true],
    [5, false],
    [30, false],
    [5, false],
  ] as const) {
    await expectPlace(ani, before + 1, before + count);
    before += count;
    if (answers) {
      await answer(ani, "A");
    }
    await endPartOrTest(ani);
  }
  await expectPage(ani, "Done. All your answers are saved.");
  const scoresAtEnd = await ani.locator(".score").count();

  await closeExamination(administrator, id);
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    expect(scoresAtEnd, "scores shown on the end page").toBe(0);
    await expectResult(ani, codeOf(ANI), "3.33 of 100");
  });
  // A score of each subject from 0 to 100, and none of the whole test: 1
  // point of Matematika's 30 is 3.33. Neither reaches the 95 of Istimewa.
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [estimate("Matematika dan Numerasi"), "3.33 of 100"],
      [estimate("Bahasa Indonesia dan Literasi Membaca"), "0 of 100"],
    ],
  );
  runs.write();
});

test("a candidate of TKA at SD/MI or SMP/MTs starts with the code released for the examination", async ({
  browser,
}) => {
  const runs = new Runs("tka-sd-smp");
  await startCodeRun(runs, browser, {
    programme: "tka-sd-smp",
    test: "TKA SD/MI and SMP/MTs",
  });
  runs.write();
});
