import { test } from "@playwright/test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  answer,
  endPartOrTest,
  estimate,
  expectPlace,
  newPage,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { deliveryRuns } from "../steps/delivery.ts";
import { detailsRun } from "../steps/question-screen.ts";
import { reportRuns, resultLaterRun, scoresReadRun } from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";
import { practiceRuns, roomRuns } from "./tka.ts";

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

  await practiceRuns(runs, ani, "ABCD");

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

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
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
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report verified by code", "report looked up by number"],
  );
  await deliveryRuns(runs, administrator, id, ["report of the examination"]);
  runs.write();
});

test("the staff of TKA at SD/MI or SMP/MTs admit its candidates, release the start code, and see who waits, as the rules of its owner ask", async ({
  browser,
}) => {
  const runs = new Runs("tka-sd-smp");
  await roomRuns(runs, browser, {
    programme: "tka-sd-smp",
    test: "TKA SD/MI and SMP/MTs",
  });
  runs.write();
});
