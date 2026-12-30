import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  answer,
  endPart,
  estimate,
  newPage,
  open,
  publishExamination,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import { expectOptions, playsOnceRun } from "../steps/question-screen.ts";
import { resultLaterRun, terminatedRuns } from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

test("a candidate of TOEFL ITP hears each recording of Listening once, takes the three sections in order, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const simulation = { programme: "toefl-itp", test: "TOEFL ITP" };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    ...simulation,
    candidates: [ANI],
    mark: MARK,
  });

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await ani.getByRole("button", { name: "Start" }).click();

  await playsOnceRun(runs, ani);
  await runs.run("four options", async () => {
    await expectOptions(ani, "ABCD");
  });
  // One right answer in Listening and in Reading, which is 31 on the scale,
  // and nine in Structure, which are 32: the total is 94 × 10 / 3.
  await answer(ani, "A");
  await endPart(ani);
  await answer(ani, "A");
  for (const [index, label] of Array.from("BCDABCDA").entries()) {
    await open(ani, 52 + index, 90);
    await answer(ani, label);
  }
  await endPart(ani);
  await answer(ani, "A");
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), "313 of 677");
  });
  await runs.run("section scores read", async () => {
    await expect(ani.locator(".values dt")).toHaveText(
      [
        "Listening Comprehension",
        "Structure and Written Expression",
        "Reading Comprehension",
      ].map(estimate),
    );
  });
  await terminatedRuns(runs, browser, simulation);
});

takenByEachHand({ programme: "toefl-itp", test: "TOEFL ITP" });
