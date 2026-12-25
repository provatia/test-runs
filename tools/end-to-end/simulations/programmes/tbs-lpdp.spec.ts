import { expect, type Locator, type Page, test } from "@playwright/test";
import { changeThrough } from "@provatia/platform-testing/staff-screens";
import { checkAnswers } from "@provatia/player-testing/end-test";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import {
  answer,
  endControl,
  estimate,
  expectPlace,
  newPage,
  open,
  option,
  place,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { admissionRuns, startCodeRun } from "../steps/delivery.ts";
import {
  answeredRuns,
  detailsRun,
  expectOptions,
  timeLeftRun,
} from "../steps/question-screen.ts";
import { reportRuns, scoresReadRun, shownScores } from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };

/** The number of the last question of each subtest. */
const [VERBAL, KUANTITATIF, MASALAH] = [23, 48, 60] as const;

/** Ani's scores: the first question of two subtests answered rightly. */
const SCORES = [
  [estimate("Penalaran Verbal"), "1 of 23"],
  [estimate("Penalaran Kuantitatif"), "0 of 25"],
  [estimate("Pemecahan Masalah"), "1 of 12"],
] as const;

/**
 * Presses `control` every few seconds while a least time holds the candidate
 * at the screen that shows `held`, until they are past it.
 */
async function waitOut(held: Locator, control: Locator): Promise<void> {
  await expect(held).toBeVisible();
  await expect(async () => {
    if (await held.isVisible()) {
      await control.click();
    }
    await expect(held).toBeHidden({ timeout: 5_000 });
  }).toPass({ timeout: 120_000, intervals: [5_000] });
}

/** Ends the subtest shown on `page` once its least time has passed. */
async function endSubtest(page: Page): Promise<void> {
  await checkAnswers(page);
  await waitOut(
    page.locator('provatia-answer-check [part="check"]'),
    endControl(page),
  );
}

test("a candidate of TBS LPDP takes the three subtests in turn, each held for its least time and begun from its instructions, is paused by an invigilator, ends, and reads the score of each subtest, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("tbs-lpdp");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "tbs-lpdp",
    test: "TBS LPDP",
    candidates: [ANI],
    mark: MARK,
    offersSupports: true,
    atCompletion: true,
    scoreReports: true,
  });

  const ani = await newPage(browser);
  const back = ani.getByRole("button", { name: "Back to the questions" });
  const timeLeft = ani.getByRole("button", { name: /^Time left: / });
  await enterCode(ani, codeOf(ANI));
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);

  // Penalaran Verbal. Its first minute has not passed.
  await expectPlace(ani, 1, VERBAL);
  await checkAnswers(ani);
  await runs.run("least time of a subtest", async () => {
    await endControl(ani).click();
    await expect(
      ani.getByText(
        /^You can go to the next part in (1 minute|\d+ seconds?), not before\./,
      ),
    ).toBeVisible();
  });
  await back.click();
  await timeLeftRun(runs, ani);
  await runs.run("five options", async () => {
    await expectOptions(ani, "ABCDE");
  });
  await answer(ani, "A");
  await answeredRuns(runs, ani, "A");
  await runs.run("text size for every candidate", async () => {
    const prompt = ani.getByText(/^Soal nomor 1\b/);
    const size = () =>
      prompt.evaluate((shown) => parseFloat(getComputedStyle(shown).fontSize));
    const before = await size();
    await ani.getByRole("button", { name: "Display", exact: true }).click();
    await ani.getByRole("radio", { name: "150%" }).check();
    await expect.poll(size).toBe(1.5 * before);
    await ani.getByRole("radio", { name: "100%" }).check();
    await expect.poll(size).toBe(before);
    await ani.keyboard.press("Escape");
  });
  await open(ani, 2, VERBAL);
  await runs.run("flag a question", async () => {
    await ani
      .getByRole("checkbox", { name: "Flag" })
      .or(ani.getByRole("button", { name: "Flag" }))
      .click();
    await place(ani).click();
    await expect(
      ani.getByRole("button", { name: /^Question 2, .*\bflagged\b/ }),
    ).toBeVisible();
    await ani.keyboard.press("Escape");
  });
  await open(ani, 3, VERBAL);
  await checkAnswers(ani);
  await runs.run("confirmation before end of a subtest", async () => {
    await expect(ani.getByText(/^22 questions not answered\b/)).toBeVisible();
    await expect(endControl(ani)).toBeVisible();
    await expect(back).toBeVisible();
  });
  await runs.run("flagged questions before the end", async () => {
    await expect(
      ani.getByRole("heading", {
        name: "22 questions not answered, 1 flagged",
      }),
    ).toBeVisible();
    await ani
      .getByRole("button", { name: /^Open Question 2\b.*flagged/ })
      .click();
    await expectPlace(ani, 2, VERBAL);
  });

  // The invigilator pauses the attempt, and lets it go on where it stood.
  await runs.run("paused by an invigilator", async () => {
    const words = EXAMINATIONS.invigilation;
    await administrator.goto(`/examinations/${id}/invigilation`);
    await administrator
      .getByRole("list", { name: words.everyone })
      .getByRole("link", { name: ANI.name })
      .click();
    await administrator
      .getByRole("button", { name: words.pause, exact: true })
      .click();
    const paused = ani.getByText(/^Paused\./);
    await expect(paused).toBeVisible();
    // Resume takes no press for half a second after it took the place of
    // Pause, as that would be the second of a double click.
    await expect(async () => {
      await administrator
        .getByRole("button", { name: words.resume, exact: true })
        .click();
      await expect(paused).toBeHidden({ timeout: 5_000 });
    }).toPass();
    await expectPlace(ani, 2, VERBAL);
    await answer(ani, "C");
    await open(ani, 1, VERBAL);
    await expect(option(ani, "A")).toBeChecked();
  });
  await endSubtest(ani);

  // The instructions stay for a minute, and the time of Penalaran
  // Kuantitatif runs only from then on.
  const instructions = ani.getByText(/^Petunjuk bagian berikutnya\./);
  const next = ani.locator('provatia-navigation [part="next"]');
  await expect(instructions).toBeVisible();
  await runs.run("instructions before the next subtest", async () => {
    await expect(
      ani.locator('provatia-player [part="item"]'),
    ).toHaveAccessibleName("Petunjuk");
    await expect(timeLeft).toHaveCount(0);
    await next.click();
    await expect(
      ani.getByText(/^You can go on in (1 minute|\d+ seconds?), not before\.$/),
    ).toBeVisible();
  });
  await waitOut(instructions, next);
  await expectPlace(ani, VERBAL + 1, KUANTITATIF);
  await expect(timeLeft).toHaveAccessibleName(
    /^Time left: Penalaran Kuantitatif (40:00|39:\d\d)$/,
  );
  await answer(ani, "B");
  await endSubtest(ani);
  await waitOut(instructions, next);

  await expectPlace(ani, KUANTITATIF + 1, MASALAH);
  await answer(ani, "A");
  await endSubtest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect
      .poll(() => shownScores(ani))
      .toEqual(SCORES.map((score) => score.join(" ")));
  });
  await scoresReadRun(
    runs,
    "subtest scores read",
    { page: ani, code: codeOf(ANI) },
    SCORES,
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded"],
  );
  runs.write();
});

test("a candidate of TBS LPDP is refused at the check, and starts with the token the invigilator gives, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("tbs-lpdp");
  const simulation = { programme: "tbs-lpdp", test: "TBS LPDP" };
  await admissionRuns(runs, browser, simulation);
  await startCodeRun(runs, browser, simulation);
  runs.write();
});

/**
 * No candidate waits here for the end of a subtest, 20 minutes at the least:
 * the examination is made to end a while after the start, and the player
 * counts the time until then as it counts that of a subtest.
 */
test("a candidate of TBS LPDP who hid the time is warned with a minute left, and sees each second of it", async ({
  browser,
}) => {
  const runs = new Runs("tbs-lpdp");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "tbs-lpdp",
    test: "TBS LPDP",
    candidates: [BUDI],
    mark: crypto.randomUUID().slice(0, 8),
    warningMinutes: 1,
  });
  const budi = await newPage(browser);
  await enterCode(budi, codeOf(BUDI));
  await budi.getByRole("button", { name: "Start" }).click();
  await budi.getByRole("button", { name: /^Time left: / }).click();
  const hidden = budi.getByRole("button", { name: "Show the time" });
  await expect(hidden).toBeVisible();
  const end = new Date(Date.now() + 90_000).toISOString();
  const moved = await changeThrough(
    administrator.request,
    new URL(administrator.url()).origin,
    `/v1/examinations/${id}`,
    { closes_at: end, ends_at: end },
  );
  expect(moved.status(), await moved.text()).toBe(200);
  await runs.run("last minute counted", async () => {
    await expect(hidden).toBeVisible();
    const time = budi.getByRole("button", { name: /^Time left: (01:00|00:)/ });
    await expect(time).toBeVisible({ timeout: 90_000 });
    await expect(time.locator("mark")).toBeVisible();
    await expect(budi.getByText(/^1 minute left\./)).toBeVisible();
    // Each change of the time, until its last second.
    const shown = await time.evaluate(
      (button) =>
        new Promise<string[]>((resolve) => {
          const times: string[] = [];
          new MutationObserver(() => {
            times.push(button.textContent.trim());
            if (times.at(-1) === "00:01") {
              resolve(times);
            }
          }).observe(button, { attributeFilter: ["aria-label"] });
        }),
    );
    expect(shown.slice(-10)).toEqual(
      Array.from(
        { length: 10 },
        (_, index) => `00:${String(10 - index).padStart(2, "0")}`,
      ),
    );
  });
  runs.write();
});
