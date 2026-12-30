import { expect } from "@playwright/test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import {
  closeExamination,
  giveNeeded,
  releaseOthers,
} from "../../steps/staff.ts";
import {
  answer,
  endPart,
  endPartOrTest,
  estimate,
  expectPlace,
  newPage,
  place,
  publishExamination,
  question,
  through,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  reportRuns,
  resultLaterRun,
  terminatedRuns,
} from "../steps/results.ts";
import {
  checkDevices,
  deviceCheckRun,
  expectOptions,
  flagRun,
  hiddenTimeRun,
  playsOnceRun,
  silenceRun,
  timeLeftRun,
  wordCountRun,
  writingBoxRun,
} from "../steps/question-screen.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

test("a candidate of TOEIC Listening and Reading hears each recording once, goes on once the time of a question is over, and hides the time, and one of Speaking and Writing checks their microphone and meets the preparation and the writing box, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const simulation = { programme: "toeic", test: "TOEIC" };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    ...simulation,
    candidates: [ANI, BUDI],
    mark: MARK,
    deviceCheck: "sound_and_microphone",
    scoreReports: true,
  });
  await giveNeeded(administrator, id, ANI, { parts: ["Listening", "Reading"] });
  await giveNeeded(administrator, id, BUDI, {
    parts: [
      "Speaking",
      "Writing, questions 1 to 5",
      "Writing, questions 6 to 8",
    ],
  });

  // Ani: Listening, whose first recording plays once by itself.
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await checkDevices(ani);
  await ani.getByRole("button", { name: "Start" }).click();
  // player/shell#Question of a linear part
  await expectPlace(ani, 1, 100);
  await playsOnceRun(runs, ani);
  await runs.run("four options and a picture", async () => {
    await expectOptions(ani, "ABCD");
    await expect(
      ani.getByRole("img", {
        name: "Empat buah persegi, makin besar dari kiri ke kanan",
      }),
    ).toBeVisible();
  });
  // The first question, answered rightly: 1 point, which gives 10.
  await answer(ani, "A");
  await runs.run("next question by itself", async () => {
    // It closes 26 seconds after it opened.
    await expect(question(ani, 2)).toBeVisible({ timeout: 30_000 });
  });
  await through(ani, question(ani, 101));

  // Reading: the time, the list, and the flag.
  await timeLeftRun(runs, ani);
  await hiddenTimeRun(runs, ani);
  await answer(ani, "A");
  await runs.run("list marks answered", async () => {
    await place(ani).click();
    await expect(
      ani.getByRole("button", { name: /^Question \d+, answered\b/ }).first(),
    ).toBeVisible();
    await expect(
      ani
        .getByRole("button", { name: /^Question \d+, not answered\b/ })
        .first(),
    ).toBeVisible();
    await ani.keyboard.press("Escape");
  });
  await flagRun(runs, ani, 101);
  // Speaking and Writing follow for nobody who did not choose them, so the
  // page before the end offers the end of the part.
  await endPartOrTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");

  // Budi: Speaking, past the tasks with long preparation, to one of 3
  // seconds of preparation after its question of 13, and 15 of response.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await deviceCheckRun(runs, budi);
  await budi.getByRole("button", { name: "Start" }).click();
  await through(budi, question(budi, 5));
  await runs.run("preparation then response", async () => {
    const phase = (name: string) =>
      budi.locator(`provatia-recording-interaction [data-phase="${name}"]`);
    await expect(phase("listening")).toBeVisible();
    await expect(phase("preparing")).toContainText("3 seconds", {
      timeout: 20_000,
    });
    await expect(phase("recording")).toContainText("15 seconds", {
      timeout: 20_000,
    });
    await expect(phase("recorded")).toBeVisible({ timeout: 30_000 });
  });
  // The schedule stands 45 seconds before the first question on it sounds.
  await through(budi, question(budi, 8));
  await silenceRun(runs, budi, 45);
  await through(budi, question(budi, 12));

  // Writing: the box counts the words, and offers its own editing.
  await wordCountRun(runs, budi);
  await writingBoxRun(runs, budi);
  await endPart(budi);
  await through(budi, question(budi, 19));
  // The last question offers the end in place of Next.
  await budi.locator('provatia-navigation [part="check"]').click();
  const end = budi.locator('provatia-answer-check [part="end-test"]');
  await expect(end).not.toHaveAttribute("aria-disabled", "true");
  await end.click();
  // A recording still on its way when the test ends is not kept, which
  // the end page says.
  await expect(budi.getByRole("heading", { level: 1 })).toHaveText(/^Done\./);

  await closeExamination(administrator, id, true);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), "20 of 990");
  });
  // Listening and Reading, which Ani took, each with its score, and no
  // row of Speaking or Writing, which she did not.
  await runs.run("section scores read", async () => {
    const rows = ani.locator(".values > div");
    for (const part of ["Listening", "Reading"].map(estimate)) {
      await expect(
        rows
          .filter({ has: ani.getByText(part, { exact: true }) })
          .locator("dd"),
      ).toHaveText(/^\s*10\s+of 495\s*$/);
    }
    await expect(ani.locator(".values dt")).toHaveText(
      ["Listening", "Reading"].map(estimate),
    );
  });
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded", "report verified by code"],
  );
  await terminatedRuns(runs, browser, { ...simulation, parts: ["Reading"] });
});

takenByEachHand({
  programme: "toeic",
  test: "TOEIC",
  entries: [
    { needed: { parts: ["Listening", "Reading"] } },
    {
      needed: {
        parts: [
          "Speaking",
          "Writing, questions 1 to 5",
          "Writing, questions 6 to 8",
        ],
      },
    },
  ],
});
