import { expect } from "@playwright/test";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import { giveNeeded } from "../../steps/staff.ts";
import {
  answer,
  endPart,
  endPartOrTest,
  estimate,
  expectPlace,
  newPage,
  publishExamination,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  checkDevices,
  deviceCheckRun,
  expectOptions,
  skipToTheEnd,
  timeLeftRun,
  volumeRun,
  wordCountRun,
} from "../steps/question-screen.ts";
import { reportRuns, scoresReadRun } from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

test("a candidate of UKBI Adaptif of Paket 1 meets one more testlet after the first of each section, chooses the correction of a sentence, reads at the end the score, which has no predikat, and that of each section, and downloads the report, and one of Paket 3 writes in Menulis and prepares, records, and hears an answer of Berbicara, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "ukbi-adaptif",
    test: "UKBI Adaptif",
    candidates: [ANI, BUDI],
    mark: MARK,
    deviceCheck: "sound_and_microphone",
    atCompletion: true,
    scoreReports: true,
  });
  await giveNeeded(administrator, id, BUDI, {
    parts: ["Menulis", "Berbicara"],
  });

  // Ani, of Paket 1, answers the first question alone: the first testlet of
  // each section leads to the additional one and past the other three. With 1
  // right answer of 40, 0 of 25, and 0 of 40 the sections are 215, 200, and
  // 200, and their mean is 205.
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await deviceCheckRun(runs, ani);
  await ani.getByRole("button", { name: "Start" }).click();
  await runs.run("four options and a recording", async () => {
    await expectOptions(ani, "ABCD");
    await expect(ani.locator("provatia-item audio")).toHaveCount(1);
  });
  await volumeRun(runs, ani);
  await runs.run("recording plays once", async () => {
    // A recording that five questions share starts by itself and counts no
    // plays: once ended, it offers nothing that starts it again.
    await skipToTheEnd(ani);
    const recording = ani.locator("provatia-item audio");
    const ended = () =>
      recording.evaluate((audio: HTMLAudioElement) => audio.ended);
    await expect.poll(ended).toBe(true);
    await expect(recording).not.toHaveAttribute("controls");
    await expect(ani.getByRole("button", { name: "Play" })).toHaveCount(0);
    await ani.keyboard.press("Space");
    expect(await ended(), "still ended after the space bar").toBe(true);
  });
  await timeLeftRun(runs, ani);
  await expectPlace(ani, 1, 10);
  await answer(ani, "A");
  await endPart(ani);
  await expectPlace(ani, 11, 15);
  await endPart(ani);
  await expectPlace(ani, 16, 25);
  await runs.run("four options of a correction", () =>
    expectOptions(ani, "ABCD"),
  );
  for (const [first, count] of [
    [26, 30],
    [31, 40],
    [41, 45],
  ] as const) {
    await endPart(ani);
    await expectPlace(ani, first, count);
  }
  // Menulis and Berbicara follow for nobody whose entry does not name
  // them, so the page before the end offers the end of the part.
  await endPartOrTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(
      /^\s*205\s+on a scale from 200 to 800\s*$/,
    );
  });

  // Budi, of Paket 3, goes through the same six testlets to Menulis and to
  // Berbicara, whose first task counts down its 7 minutes of preparation,
  // which they end.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await checkDevices(budi);
  await budi.getByRole("button", { name: "Start" }).click();
  for (let testlet = 0; testlet < 6; testlet += 1) {
    await endPart(budi);
  }
  await expectPlace(budi, 46, 47);
  await wordCountRun(runs, budi);
  await endPart(budi);
  await expectPlace(budi, 48, 49);
  await runs.run("preparation counted down", async () => {
    await expect(
      budi.locator('provatia-recording-interaction [data-phase="preparing"]'),
    ).toContainText("420 seconds", { timeout: 30_000 });
    await expect(
      budi.locator('provatia-recording-interaction [role="timer"]'),
    ).toContainText("Preparation left");
  });
  await runs.run("recording begun early and heard", async () => {
    await budi.getByRole("button", { name: "Start recording now" }).click();
    const recording = budi.locator(
      'provatia-recording-interaction [data-phase="recording"]',
    );
    await expect(recording).toContainText("180 seconds");
    // A recorder stopped as it starts hands nothing over.
    await expect(
      budi.locator('provatia-recording-interaction [role="timer"]'),
    ).toContainText("2:58");
    await budi.getByRole("button", { name: "Stop recording" }).click();
    await expect(budi.getByText("Your answer is recorded.")).toBeVisible();
    await budi.getByRole("button", { name: "Play your recording" }).click();
    await expect(
      budi.getByRole("button", { name: "Stop playing" }),
    ).toBeVisible();
    await expect(
      budi.getByRole("button", { name: "Play your recording" }),
    ).toBeVisible();
  });

  // Ani's 205 is below 251, from which on a score has a predikat, and the
  // sections of the other packages gave Ani no score.
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [estimate("Skor"), "205 on a scale from 200 to 800"],
      [estimate("Seksi I Mendengarkan"), "215 on a scale from 200 to 800"],
      [estimate("Seksi II Merespons Kaidah"), "200 on a scale from 200 to 800"],
      [estimate("Seksi III Membaca"), "200 on a scale from 200 to 800"],
    ],
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded"],
  );
  await runs.run("ability at completion", async () => {
    // The ability from the 45 questions of the six testlets that Ani was
    // given, whose difficulties go from -2 to 2, with the first alone
    // answered, and rightly: θ is -3.0330, and 500 + 75 θ is 272.525. The
    // testlets that Ani did not meet count for nothing.
    await administrator.goto(`/examinations/${id}/results`);
    await administrator.getByRole("link", { name: ANI.name }).click();
    await expect(
      administrator
        .getByRole("list", { name: EXAMINATIONS.results.otherScores })
        .getByRole("listitem")
        .filter({ hasText: "SCORE_COHORT" }),
    ).toHaveText(/272\.53 on a scale from 200 to 800$/);
  });
});

takenByEachHand({
  programme: "ukbi-adaptif",
  test: "UKBI Adaptif",
  entries: [{}, { needed: { parts: ["Menulis", "Berbicara"] } }],
});
