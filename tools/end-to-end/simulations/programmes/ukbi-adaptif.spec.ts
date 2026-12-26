import { expect, test } from "@playwright/test";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import { giveNeeded } from "../../steps/staff.ts";
import {
  answer,
  endPart,
  endPartOrTest,
  expectPlace,
  newPage,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { admissionRuns, roomStaffRuns } from "../steps/delivery.ts";
import { expectOptions, timeLeftRun } from "../steps/question-screen.ts";
import { reportRuns, scoresReadRun } from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

test("a candidate of UKBI Adaptif of Paket 1 is led by the first testlets past the others, chooses the correction of a sentence, reads the score and its predikat at the end, and downloads the report, and one of Paket 3 meets the preparation of Berbicara, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("ukbi-adaptif");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "ukbi-adaptif",
    test: "UKBI Adaptif",
    candidates: [ANI, BUDI],
    mark: MARK,
    atCompletion: true,
    scoreReports: true,
  });
  await giveNeeded(administrator, id, BUDI, {
    parts: ["Menulis", "Berbicara"],
  });

  // Ani, of Paket 1, answers the first question alone: the first testlet of
  // Mendengarkan, of Merespons Kaidah, and of Membaca leads past the other
  // three of its section, which are not counted, and 1 point of the 105 is
  // 256 on the straight line from 251 to 800.
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await ani.getByRole("button", { name: "Start" }).click();
  await runs.run("four options and a recording", async () => {
    await expectOptions(ani, "ABCD");
    await expect(ani.locator("provatia-item audio")).toHaveCount(1);
  });
  await runs.run("recording plays once", async () => {
    // A recording that five questions share starts by itself and counts no
    // plays: once ended, it offers nothing that starts it again.
    const recording = ani.locator("provatia-item audio");
    const ended = () =>
      recording.evaluate((audio: HTMLAudioElement) => audio.ended);
    await expect.poll(ended, { timeout: 20_000 }).toBe(true);
    await expect(recording).not.toHaveAttribute("controls");
    await expect(ani.getByRole("button", { name: "Play" })).toHaveCount(0);
    await ani.keyboard.press("Space");
    expect(await ended(), "still ended after the space bar").toBe(true);
  });
  await timeLeftRun(runs, ani);
  await expectPlace(ani, 1, 10);
  await answer(ani, "A");
  await endPart(ani);
  await expectPlace(ani, 11, 17);
  await runs.run("four options of a correction", () =>
    expectOptions(ani, "ABCD"),
  );
  await endPart(ani);
  await expectPlace(ani, 18, 27);
  // Menulis and Berbicara follow for nobody whose entry does not name
  // them, so the page before the end offers the end of the part.
  await endPartOrTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*256\s+of 800\s*$/);
  });

  // Budi, of Paket 3, goes through to Berbicara, whose first task counts
  // down its 7 minutes of preparation before recording.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await budi.getByRole("button", { name: "Start" }).click();
  for (let part = 0; part < 4; part += 1) {
    await endPart(budi);
  }
  // After the 27 questions of the three first testlets and the 2 of Menulis.
  await expectPlace(budi, 30, 31);
  await runs.run("preparation counted down", async () => {
    await expect(
      budi.locator('provatia-recording-interaction [data-phase="preparing"]'),
    ).toContainText("420 seconds", { timeout: 30_000 });
    await expect(
      budi.locator('provatia-recording-interaction [role="timer"]'),
    ).toContainText("Preparation left");
  });

  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [
        "Perkiraan skor simulasi (simulation estimate of the score)",
        "256 of 800",
      ],
      [
        "Perkiraan predikat simulasi (simulation estimate of the level)",
        "VII Terbatas",
      ],
    ],
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded"],
  );
  await runs.run("ability at completion", async () => {
    // The ability from the 27 questions of the three testlets Ani was given,
    // whose difficulties go from -2 to 2, with the first alone answered, and
    // rightly: θ -2.6169, placed on 251 to 800. The testlets that hers led
    // past count for nothing.
    await administrator.goto(`/examinations/${id}/results`);
    await administrator.getByRole("link", { name: ANI.name }).click();
    await expect(
      administrator
        .getByRole("list", { name: EXAMINATIONS.results.otherScores })
        .getByRole("listitem")
        .filter({ hasText: "UKBI_COHORT" }),
    ).toHaveText(/345\.93 of 800$/);
  });

  const simulation = { programme: "ukbi-adaptif", test: "UKBI Adaptif" };
  await admissionRuns(runs, browser, simulation);
  await roomStaffRuns(runs, browser, simulation);
  runs.write();
});
