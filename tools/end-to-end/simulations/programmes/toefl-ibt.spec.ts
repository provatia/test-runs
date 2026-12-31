import { expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import { markEachQuestion, signInStaff } from "../../steps/staff.ts";
import {
  answer,
  endPart,
  estimate,
  expectPlace,
  expectSaved,
  newPage,
  open,
  publishExamination,
  question,
  through,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  checkDevices,
  detailsRun,
  deviceCheckRun,
  hiddenTimeRun,
  playsOnceRun,
  timeLeftRun,
  volumeRun,
  wordCountRun,
  writingBoxRun,
} from "../steps/question-screen.ts";
import {
  reportRuns,
  scoresReadRun,
  type ShownScore,
  shownScores,
} from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

test("a candidate of TOEFL iBT checks their microphone, takes Reading and Listening in two stages, writes, speaks, and reads each score once it stands, and another cancels their result, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, codeOf } = await publishExamination(browser, {
    programme: "toefl-ibt",
    test: "TOEFL iBT",
    candidates: [ANI, BUDI],
    mark: MARK,
    deviceCheck: "sound_and_microphone",
    atCompletion: true,
    mayCancel: true,
    scoreReports: true,
  });
  const [firstMarker, secondMarker] = await signInStaff(
    administrator,
    ["marker", "marker"] as const,
    () => newPage(browser),
    MARK,
  );

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await deviceCheckRun(runs, ani);
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);

  // Reading's first module: 15 questions that do not count, and then 20 that
  // do. Each begins with a paragraph of ten words to complete, whose gaps
  // show a dash for a missing letter, and goes on with questions of four
  // options; with 10 points of 20 it leads to the lower module.
  // programmes/coverage#Words to complete
  await expectPlace(ani, [1, 10], 35);
  await timeLeftRun(runs, ani);
  await hiddenTimeRun(runs, ani);
  await open(ani, [16, 25], 35);
  await runs.run("kinds of question", async () => {
    const gaps = ani.getByRole("textbox");
    await expect(gaps).toHaveCount(10);
    const color = ani.getByRole("textbox", { name: "Answer 1 of 10" });
    // The player describes the field by the elements themselves, which leaves
    // empty the attribute that `toHaveAccessibleDescription` reads.
    await expect
      .poll(() =>
        color.evaluate((field) =>
          field.ariaDescribedByElements?.map(({ textContent }) => textContent),
        ),
      )
      .toEqual(["2 characters"]);
    // The letters that "co", "a", "h", and the words after them lack.
    const missing = "ol ir ot nd rds fe o ple rk em".split(" ");
    for (const [index, letters] of missing.entries()) {
      await gaps.nth(index).fill(letters);
    }
    await expectSaved(ani);
    await open(ani, 26, 35);
    await expect(ani.getByRole("radio")).toHaveCount(4);
  });
  await endPart(ani);
  await expectPlace(ani, [36, 45], 50);
  await endPart(ani);
  // The upper module is counted nowhere, so no number tells the route:
  // Listening goes on from the 50 questions of the two modules taken.
  await expectPlace(ani, 51, 82);

  // Listening's first module, whose first recording starts by itself and
  // offers no second play once it has ended. The answer does not count, and
  // yet leaves no section without one.
  await playsOnceRun(runs, ani);
  await volumeRun(runs, ani);
  await answer(ani, "A");
  await endPart(ani);
  await expectPlace(ani, 83, 97);
  await endPart(ani);

  // Writing: ten sentences built of words, an email, and the discussion.
  await expectPlace(ani, 98, 109);
  await through(ani, question(ani, 109));
  await expectPlace(ani, 109, 109);
  await wordCountRun(runs, ani);
  await writingBoxRun(runs, ani);
  await endPart(ani);

  // Speaking: the browser's fake microphone, which the configuration grants,
  // records the first answer of 12 seconds with no preparation, and the
  // recording is saved.
  // platform/candidate-interface#Recording interaction
  await runs.run("spoken answer recorded", async () => {
    await expect(ani.getByText("Your answer is recorded.")).toBeVisible({
      timeout: 30_000,
    });
    await expectSaved(ani);
  });
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  // Writing and Speaking wait for a marker, and so do the overall band and
  // what it gives.
  const bands = (
    overall: string,
    comparable: string,
    level: string,
    writing: string,
    speaking: string,
  ): readonly ShownScore[] => [
    [estimate("Overall"), overall],
    [estimate("Overall, 0–120"), comparable],
    [estimate("CEFR"), level],
    [estimate("Reading"), "2.5 on a scale from 1 to 6"],
    [estimate("Listening"), "1 on a scale from 1 to 6"],
    [estimate("Writing"), writing],
    [estimate("Speaking"), speaking],
  ];
  await runs.run("score at end", async () => {
    await expect
      .poll(() => shownScores(ani))
      .toContain(`${estimate("Reading")} 2.5 on a scale from 1 to 6`);
  });
  const awaited = "Awaiting a mark";
  await runs.run("section scores at end", async () => {
    await expect
      .poll(() => shownScores(ani))
      .toEqual(
        bands(awaited, awaited, awaited, awaited, awaited).map((score) =>
          score.join(" "),
        ),
      );
    await expect(
      ani.getByText(/^\s*Some answers are still to be marked/),
    ).toBeVisible();
  });
  await ani.getByRole("button", { name: "Keep the result" }).click();
  await expect(
    ani.getByText("You kept this result.", { exact: true }),
  ).toBeVisible();

  // The two markers give band 4 to the email, the post, and the sentence
  // repeated: Writing's 8 points of 20 are band 3, Speaking's 4 of 55 are
  // band 1.5, and with Reading's 10 points of 35, band 2.5, and Listening's
  // none, band 1, the mean is 2, which is A2 and compares to 28 of 120.
  const title = `TOEFL iBT, ${MARK}`;
  const tasks = [138, 139, 140].map((number) => `Soal nomor ${String(number)}`);
  await markEachQuestion(firstMarker, title, tasks, 4);
  await markEachQuestion(secondMarker, title, tasks, 4);
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    bands(
      "2 on a scale from 1 to 6",
      "28 of 120",
      "A2",
      "3 on a scale from 1 to 6",
      "1.5 on a scale from 1 to 6",
    ),
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded"],
  );

  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await checkDevices(budi);
  await budi.getByRole("button", { name: "Start" }).click();
  for (const part of [
    "Reading, module 1",
    "Reading, lower module",
    "Listening, module 1",
    "Listening, lower module",
    "Writing",
  ]) {
    await test.step(part, () => endPart(budi));
  }
  await endTest(budi);
  await expectPage(budi, "Done. All your answers are saved.");
  await runs.run("cancel at end", async () => {
    await budi.getByRole("button", { name: "Cancel the result" }).click();
    const confirmation = budi.getByRole("alertdialog", {
      name: "Cancel this result?",
    });
    await confirmation
      .getByRole("button", { name: "Yes, cancel the result" })
      .click();
    await expect(
      budi.getByText("You cancelled this result. It will not be released.", {
        exact: true,
      }),
    ).toBeVisible();
    await expect(budi.locator(".total")).toHaveCount(0);
  });
});

takenByEachHand({ programme: "toefl-ibt", test: "TOEFL iBT" });
