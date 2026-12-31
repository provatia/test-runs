import { expect } from "@playwright/test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import {
  closeExamination,
  giveNeeded,
  listMarking,
  markListed,
  releaseOthers,
  signInStaff,
} from "../../steps/staff.ts";
import {
  answer,
  endPart,
  endPartOrTest,
  estimate,
  expectPlace,
  newPage,
  open,
  place,
  publishExamination,
  question,
  through,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  reportRuns,
  resultLaterRun,
  scoresReadRun,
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

test("a candidate of TOEIC Listening and Reading hears each recording once, goes on once the time of a question is over, and hides the time, and one of Speaking and Writing checks their microphone and meets the preparation and the writing box, and each reads the scores of the parts they took, as the journey sheet says", async ({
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
  const markers = await signInStaff(
    administrator,
    ["marker", "marker"] as const,
    () => newPage(browser),
    MARK,
  );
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
  // Three right answers give 15.
  await open(ani, 102, 200);
  await answer(ani, "B");
  await open(ani, 103, 200);
  await answer(ani, "C");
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
  await endPart(budi);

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

  // Two markers give a 3 to each question that Budi was shown: the first
  // eight of Speaking, the first of Writing, and its last three. A text read
  // aloud has two marks.
  const named = (numbers: readonly number[]) =>
    numbers.map((number) => `Soal nomor ${String(200 + number)}`);
  for (const marker of markers) {
    await listMarking(marker, `TOEIC, ${MARK}`, 12);
    await markListed(marker, named([1, 2]), 3, 3);
    await markListed(marker, named([3, 4, 5, 6, 7, 8, 12, 17, 18, 19]), 3);
  }

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOthers(administrator, id, 2);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), "25 on a scale from 10 to 990");
  });
  // A score of each part taken, none of one not chosen, and no CEFR level of
  // a score below the least.
  await scoresReadRun(
    runs,
    "section scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [estimate("Total"), "25 on a scale from 10 to 990"],
      [estimate("Listening"), "10 on a scale from 5 to 495"],
      [estimate("Reading"), "15 on a scale from 5 to 495"],
    ],
  );
  // 7 of the 24 marks of Speaking, and 15.6 of the 26 of Writing.
  await scoresReadRun(
    runs,
    "speaking and writing scores read",
    { page: budi, code: codeOf(BUDI) },
    [
      [estimate("Speaking"), "50 of 200"],
      [estimate("Speaking, CEFR"), "A1"],
      [estimate("Writing"), "130 of 200"],
      [estimate("Writing, CEFR"), "B1"],
    ],
  );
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
