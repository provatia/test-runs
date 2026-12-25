import { expect, type Locator, type Page, test } from "@playwright/test";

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
  through,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { admissionRuns, identityRuns } from "../steps/delivery.ts";
import {
  reportRuns,
  resultLaterRun,
  terminatedRuns,
} from "../steps/results.ts";
import {
  expectOptions,
  playsOnceRun,
  timeLeftRun,
  writingBoxRun,
} from "../steps/question-screen.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/** The prompt of choice question `number`. */
function choice(page: Page, number: number): Locator {
  return page.getByText(new RegExp(`^Soal nomor ${String(number)}: pilih `));
}

/** The prompt of written question `number`. */
function written(page: Page, number: number): Locator {
  return page.getByText(`Soal nomor ${String(number)}: tulis jawaban Anda.`);
}

test("a candidate of TOEIC Listening and Reading hears each recording once and hides the time, and one of Speaking and Writing meets the preparation and the writing box, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("toeic");
  const simulation = { programme: "toeic", test: "TOEIC" };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    ...simulation,
    candidates: [ANI, BUDI],
    mark: MARK,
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
  await ani.getByRole("button", { name: "Start" }).click();
  // player/shell#Question of a linear part
  await expectPlace(ani, 1, 100);
  await playsOnceRun(runs, ani);
  await runs.run("four options and a picture", async () => {
    await expectOptions(ani, "ABCD");
    await expect(
      ani.getByRole("img", {
        name: "Empat persegi, makin besar dari kiri ke kanan",
      }),
    ).toBeVisible();
  });
  // The first question, answered rightly: 1 point, which gives 10.
  await answer(ani, "A");
  await through(ani, choice(ani, 101));

  // Reading: the time, the list, and the flag.
  await timeLeftRun(runs, ani);
  await runs.run("time hidden and shown", async () => {
    await ani.getByRole("button", { name: /^Time left: / }).click();
    await ani.getByRole("button", { name: "Show the time" }).click();
    await expect(
      ani.getByRole("button", { name: /^Time left: / }),
    ).toBeVisible();
  });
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
  await runs.run("flag a question", async () => {
    const flag = ani
      .getByRole("checkbox", { name: "Flag" })
      .or(ani.getByRole("button", { name: "Flag" }));
    await flag.click();
    await place(ani).click();
    await expect(
      ani.getByRole("button", { name: /\bflagged\b/ }).first(),
    ).toBeVisible();
    await ani.keyboard.press("Escape");
  });
  // Speaking and Writing follow for nobody who did not choose them, so the
  // page before the end offers the end of the part.
  await endPartOrTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await resultLaterRun(runs, ani);

  // Budi: Speaking, past the tasks with long preparation, to one of 3
  // seconds of preparation after its question of 10, and 15 of response.
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await budi.getByRole("button", { name: "Start" }).click();
  await through(budi, budi.getByText(/^Soal nomor 205:/));
  await runs.run("preparation then response", async () => {
    const phase = (name: string) =>
      budi.locator(`provatia-recording-interaction [data-phase="${name}"]`);
    // The question lasts 10 seconds.
    await expect(phase("listening")).toBeVisible();
    await expect(phase("preparing")).toContainText("3 seconds", {
      timeout: 20_000,
    });
    await expect(phase("recording")).toContainText("15 seconds", {
      timeout: 20_000,
    });
    await expect(phase("recorded")).toBeVisible({ timeout: 30_000 });
  });
  await through(budi, written(budi, 212));

  // Writing: the box counts the words, and offers its own editing.
  await runs.run("word count", async () => {
    await budi.getByRole("textbox").fill("Mars has  two moons");
    await expect(budi.getByText(/\b4 words\b/).first()).toBeVisible();
  });
  await writingBoxRun(runs, budi);
  await endPart(budi);
  await through(budi, written(budi, 219));
  // The last question offers the end in place of Next.
  await budi.locator('provatia-navigation [part="check"]').click();
  const end = budi.locator('provatia-answer-check [part="end-test"]');
  await expect(end).not.toHaveAttribute("aria-disabled", "true");
  await end.click();
  // A recording still on its way when the test ends is not kept, which
  // the end page says.
  await expect(budi.getByRole("heading", { level: 1 })).toHaveText(/^Done\./);

  await closeExamination(administrator, id, true);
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
  await admissionRuns(runs, browser, simulation);
  await identityRuns(runs, browser, simulation, [
    "photo beside the waiting entry",
  ]);
  await terminatedRuns(runs, browser, { ...simulation, parts: ["Reading"] });
  runs.write();
});
