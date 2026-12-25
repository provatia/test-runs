import { expect, test } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import { markEachQuestion, signInStaff } from "../../steps/staff.ts";
import {
  endPart,
  estimate,
  expectPlace,
  expectSaved,
  newPage,
  open,
  publishExamination,
  through,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { admissionRuns, identityRuns } from "../steps/delivery.ts";
import {
  playsOnceRun,
  timeLeftRun,
  writingBoxRun,
} from "../steps/question-screen.ts";
import {
  reportRuns,
  scoresReadRun,
  type ShownScore,
  shownScores,
} from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

test("a candidate of TOEFL iBT takes Reading and Listening in two stages, writes, speaks, and reads each score once it stands, and another cancels their result, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("toefl-ibt");
  const simulation = { programme: "toefl-ibt", test: "TOEFL iBT" };
  const { administrator, codeOf } = await publishExamination(browser, {
    ...simulation,
    candidates: [ANI, BUDI],
    mark: MARK,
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
  await ani.getByRole("button", { name: "Start" }).click();

  // Reading's first module: a paragraph with ten words to complete, each
  // gap showing a dash for a missing letter, and then ten questions of four
  // options; with 1 point of 20 it leads to the lower module.
  // programmes/coverage#Words to complete
  await expectPlace(ani, [1, 10], 20);
  await timeLeftRun(runs, ani);
  await runs.run("kinds of question", async () => {
    const gaps = ani.getByRole("textbox");
    await expect(gaps).toHaveCount(10);
    const color = ani.getByRole("textbox", {
      name: "co, kata 1 dari 10, kurang 2 huruf",
    });
    await expect(color).toHaveAttribute("placeholder", "--");
    await color.fill("ol");
    await expectSaved(ani);
    await open(ani, 11, 20);
    await expect(ani.getByRole("radio")).toHaveCount(4);
  });
  await endPart(ani);
  await expectPlace(ani, [21, 30], 35);
  await endPart(ani);
  // The upper module is counted nowhere, so no number tells the route:
  // Listening goes on from the 35 questions of the two modules taken.
  await expectPlace(ani, 36, 55);

  // Listening's first module, whose recording of 10 seconds starts by
  // itself and offers no second play once it has ended.
  await runs.run("volume", async () => {
    await expect(ani.getByRole("slider", { name: /^Volume/ })).toBeVisible();
  });
  await playsOnceRun(runs, ani);
  await endPart(ani);
  await expectPlace(ani, 56, 70);
  await endPart(ani);

  // Writing: ten sentences built of words, an email, and the discussion.
  // The prompts number them through the package, the upper modules included.
  await expectPlace(ani, 71, 82);
  await expect(ani.getByText(/^Soal nomor 101:/)).toBeVisible();
  await through(ani, ani.getByRole("textbox", { name: /^Soal nomor 112:/ }));
  await expectPlace(ani, 82, 82);
  await runs.run("word count", async () => {
    await ani.getByRole("textbox").fill("Mars has  two moons");
    await expect(ani.getByText(/\b4 words\b/).first()).toBeVisible();
  });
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
  runs.write();
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  // Writing and Speaking wait for a marker, and so does the overall band.
  const bands = (
    overall: string,
    writing: string,
    speaking: string,
  ): readonly ShownScore[] => [
    [estimate("Overall"), overall],
    [estimate("Reading"), "1 of 6"],
    [estimate("Listening"), "1 of 6"],
    [estimate("Writing"), writing],
    [estimate("Speaking"), speaking],
  ];
  await runs.run("score at end", async () => {
    await expect
      .poll(() => shownScores(ani))
      .toContain(`${estimate("Reading")} 1 of 6`);
  });
  const awaited = "Awaiting a mark";
  await runs.run("section scores at end", async () => {
    await expect
      .poll(() => shownScores(ani))
      .toEqual(
        bands(awaited, awaited, awaited).map((score) => score.join(" ")),
      );
    await expect(
      ani.getByText(/^\s*Some answers are still to be marked/),
    ).toBeVisible();
  });
  await ani.getByRole("button", { name: "Keep the result" }).click();
  await expect(ani.getByText("You kept this result.")).toBeVisible();

  // The two markers give band 4 to the email, the post, and the sentence
  // repeated: Writing's 8 points of 20 are band 3, Speaking's 4 of 55 are
  // band 1.5, and the mean of 1, 1, 3, and 1.5 is 1.625, band 1.5.
  const title = `TOEFL iBT, ${MARK}`;
  const tasks = [111, 112, 113].map((number) => `Soal nomor ${String(number)}`);
  await markEachQuestion(firstMarker, title, tasks, 4);
  await markEachQuestion(secondMarker, title, tasks, 4);
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    bands("1.5 of 6", "3 of 6", "1.5 of 6"),
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded"],
  );

  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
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
      .getByRole("button", { name: "Cancel the result for good" })
      .click();
    await expect(
      budi.getByText("You cancelled this result. It will never be released."),
    ).toBeVisible();
    await expect(budi.locator(".total")).toHaveCount(0);
  });
  await admissionRuns(runs, browser, simulation);
  await identityRuns(runs, browser, simulation, [
    "photo beside the waiting entry",
  ]);
  runs.write();
});
