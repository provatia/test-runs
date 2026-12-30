import { enterCode, expectResult } from "../../steps/candidate.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  estimate,
  newPage,
  publishExamination,
} from "../../steps/simulation.ts";
import { deliveryRuns } from "../steps/delivery.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import { detailsRun } from "../steps/question-screen.ts";
import {
  printedReportsRun,
  reportRuns,
  resultLaterRun,
  scoresReadRun,
} from "../steps/results.ts";
import { test } from "../steps/runs.ts";
import { practiceRuns, takeParts } from "./tka.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

test("a candidate of TKA at SD/MI or SMP/MTs practises, takes the two subjects and their surveys, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
  runs,
}) => {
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
  await takeParts(ani, [
    [30, true],
    [5, false],
    [30, false],
    [5, false],
  ]);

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
  await printedReportsRun(runs, administrator, id, [ANI.name]);
  await deliveryRuns(runs, administrator, id, ["report of the examination"]);
});

takenByEachHand({ programme: "tka-sd-smp", test: "TKA SD/MI and SMP/MTs" });
