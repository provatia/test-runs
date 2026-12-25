import { expect, type Page, test } from "@playwright/test";
import { checkAnswers } from "@provatia/player-testing/end-test";

import { enterCode, expectResult } from "../../steps/candidate.ts";
import { touch } from "../../steps/hands.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  answer,
  endControl,
  expectPlace,
  newPage,
  open,
  option,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { kindsOfPackage, take } from "../../steps/take.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import { admissionRuns } from "../steps/delivery.ts";
import { detailsRun, expectOptions } from "../steps/question-screen.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };
const CITRA = { name: "Citra Lestari", reference: `${MARK}-3` };
const DODI = { name: "Dodi Pratama", reference: `${MARK}-4` };

/** The number of questions of Reading. */
const READING = 20;

/**
 * Chooses the option `label` of the question shown and confirms it, the
 * candidate's final answer.
 */
async function answerFinally(page: Page, label: string): Promise<void> {
  await option(page, label).click();
  const confirm = page.getByRole("button", {
    name: `Confirm “Jawaban ${label}” as your final answer`,
  });
  await confirm.click();
  await expect(confirm).toHaveCount(0);
  await expect(option(page, label)).toBeChecked();
}

/** Expects a press on `B` to leave the final answer `A` of the question shown. */
async function expectFinal(page: Page): Promise<void> {
  await option(page, "B")
    .click({ timeout: 2_000 })
    .catch(() => undefined);
  await expect(option(page, "A")).toBeChecked();
  await expect(option(page, "B")).not.toBeChecked();
}

/**
 * Expects the question shown in a part without a list of its questions to
 * be question `number`, by its prompt, within `timeout` milliseconds.
 */
async function expectShown(
  page: Page,
  number: number,
  timeout = 5_000,
): Promise<void> {
  await expect(
    page.getByText(new RegExp(`^Soal nomor ${String(number)}: `)),
  ).toBeVisible({ timeout });
}

/**
 * Ends the test from its last question, held by its least time and closed
 * by its greatest, and expects the end page.
 */
async function endFromTheLast(page: Page): Promise<void> {
  const end = page.locator('provatia-answer-check [part="end-test"]');
  await page
    .locator("provatia-navigation")
    .locator('[part="next"], [part="check"], [part="end-test"]')
    .filter({ visible: true })
    .first()
    .click({ timeout: 5_000 });
  await expect(end).not.toHaveAttribute("aria-disabled", "true");
  await end.click();
  await expect(
    page.getByRole("heading", { level: 1, name: /^Done\./ }),
  ).toBeVisible();
}

test("a candidate of EPS-TOPIK answers Reading, waits for each recording of Listening to play twice and move on, and the results are released later, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("eps-topik");
  const options = {
    programme: "eps-topik",
    test: "EPS-TOPIK",
  };

  // Budi, and Dodi alike, answers the first question of Reading and goes
  // through Listening, each question held while its recording plays, while
  // Ani takes hers.
  const second = await publishExamination(browser, {
    ...options,
    candidates: [BUDI, CITRA, DODI],
    mark: `${MARK}b`,
    rank: {
      outcomes: rankOutcomes("eps-topik"),
      isRead: false,
      // In the order of merit within the number selected.
      cut: { places: 1, multiple: 1, label: "Selecting number, HRD Korea" },
    },
  });
  const budi = await newPage(browser);
  // Citra takes the test on a tablet, by touch, as Budi goes through it.
  const citraTakesIt = runs.run("taken by touch on a tablet", async () => {
    const tablet = await (
      await browser.newContext({
        hasTouch: true,
        isMobile: true,
        viewport: { width: 810, height: 1080 },
      })
    ).newPage();
    const kinds = kindsOfPackage("eps-topik");
    const answered = await take(
      tablet,
      await touch(tablet),
      second.codeOf(CITRA),
      kinds,
    );
    expect([...answered].sort()).toEqual([...kinds].sort());
  });
  const takeAndEnd = async (page: Page, candidate: typeof BUDI) => {
    await enterCode(page, second.codeOf(candidate));
    await page.getByRole("button", { name: "Start" }).click();
    await answer(page, "A");
    await checkAnswers(page);
    await endControl(page).click();
    // Each question is held until its recording has played twice.
    for (let number = READING + 1; number <= 2 * READING; number += 1) {
      await expectShown(page, number);
      await answer(page, "A");
      await expect(page.getByRole("button", { name: "Play" })).toHaveAttribute(
        "aria-disabled",
        "true",
        { timeout: 30_000 },
      );
      if (number < 2 * READING) {
        await page.locator('provatia-navigation [part="next"]').click();
      }
    }
    // At once: the last question ends the test by itself when its time is up.
    await endFromTheLast(page);
  };
  const budiEnds = takeAndEnd(budi, BUDI);
  const dodi = await newPage(browser);
  const dodiEnds = takeAndEnd(dodi, DODI);

  // Ani's examination waits for every answer before an end.
  const first = await publishExamination(browser, {
    ...options,
    candidates: [ANI],
    mark: MARK,
    endWaits: true,
    finalWhenChosen: true,
  });
  const ani = await newPage(browser);
  await enterCode(ani, first.codeOf(ANI));
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);
  await expectPlace(ani, 1, READING);
  await runs.run("four options", async () => {
    await expectOptions(ani, "ABCD");
  });
  await runs.run("hangul in its font", async () => {
    // The first dialogue with a blank.
    await open(ani, 5, READING);
    const sentence = ani.locator('provatia-item p[lang="ko"]').first();
    await expect(sentence).toHaveText("가: 어디에 가요?");
    await expect(sentence).toHaveCSS(
      "font-family",
      /Apple SD Gothic Neo|Noto Sans (CJK )?KR|Malgun Gothic/,
    );
    await open(ani, 1, READING);
  });
  await answerFinally(ani, "A");
  await runs.run("answer final once chosen", () => expectFinal(ani));
  await checkAnswers(ani);
  await runs.run("end waits for every answer", async () => {
    await expect(endControl(ani)).toHaveCount(0);
  });
  await ani.getByRole("button", { name: "Back to the questions" }).click();
  for (let number = 2; number <= READING; number += 1) {
    await ani.locator('[part="next"]').click();
    await expectPlace(ani, number, READING);
    await answerFinally(ani, "A");
  }
  await checkAnswers(ani);
  await endControl(ani).click();

  // Listening: the recording plays twice by itself, also once Ani's answer
  // is final, the question is held while it plays, and the next opens by
  // itself.
  await expectShown(ani, READING + 1);
  await answerFinally(ani, "A");
  await runs.run("recording plays twice by itself", async () => {
    await expect(ani.getByText(/Plays\s*1\s*\/\s*2/)).toBeVisible();
    await expect(ani.getByText(/Plays\s*2\s*\/\s*2/)).toBeVisible({
      timeout: 20_000,
    });
  });
  await runs.run("listening answer final once chosen", () => expectFinal(ani));
  await runs.run("question held while it plays", async () => {
    await ani
      .locator('[part="next"]')
      .click({ timeout: 2_000 })
      .catch(() => undefined);
    await expect(
      ani.getByText(/^You can go on in \d+ seconds?, not before\.$/),
    ).toBeVisible();
    await expectShown(ani, READING + 1);
  });
  await runs.run("next question by itself", async () => {
    await expectShown(ani, READING + 2, 35_000);
  });

  await budiEnds;
  await dodiEnds;

  // Citra has taken the whole test on a tablet, by touch.
  await citraTakesIt;

  // Budi reads his result once released.
  await runs.run("result after release", async () => {
    expect(await budi.locator(".score").count(), "scores at the end").toBe(0);
    await closeExamination(second.administrator, second.id);
    // Budi's, Citra's, and Dodi's.
    await releaseOthers(second.administrator, second.id, 3);
    await expectResult(budi, second.codeOf(BUDI), "15 of 100");
  });
  // Budi and Dodi are equal, so both pass the one place, and Citra, who
  // answered less, does not.
  await second.administrator.goto(`/examinations/${second.id}/results`);
  await runs.run("rank of entries", async () => {
    await expect(second.administrator.getByText(/\brank 1 of 3\b/)).toHaveCount(
      2,
    );
    await expect(second.administrator.getByText(/\brank 3 of 3\b/)).toHaveCount(
      1,
    );
  });
  await runs.run("cut with a tie at it", async () => {
    await expect(
      second.administrator.getByText(
        /\brank 1 of 3, within the cut, which holds 2 entries/,
      ),
    ).toHaveCount(2);
    await expect(
      second.administrator.getByText(
        /\brank 3 of 3, outside the cut, which holds 2 entries/,
      ),
    ).toHaveCount(1);
  });
  await admissionRuns(runs, browser, {
    programme: "eps-topik",
    test: "EPS-TOPIK",
  });
  runs.write();
});
