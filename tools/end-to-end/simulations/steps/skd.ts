/**
 * SKD, which SKD CPNS and Seleksi Kedinasan hold with the same questions:
 * its options, its question screen, and its scores.
 */
import { expect, type Page } from "@playwright/test";

import { answer, expectPlace, open, option } from "../../steps/simulation.ts";
import {
  answeredRuns,
  beforeEndRuns,
  expectOptions,
  timeLeftRun,
} from "./question-screen.ts";
import type { Runs } from "./runs.ts";

/** The number of questions, and of the first of each section after TWK. */
export const QUESTIONS = 110;
export const FIRST_TIU = 31;
export const FIRST_TKP = 66;

/** The scores the score board shows, and the most of each. */
export const COLUMNS = [
  ["Total", 550],
  ["Tes Wawasan Kebangsaan", 150],
  ["Tes Intelegensia Umum", 175],
  ["Tes Karakteristik Pribadi", 225],
] as const;

/**
 * The label of the option that scores most in question `number`: `A` in the
 * first of a section, `B` in the second, and so on round, as the reference
 * simulations are written.
 */
export function best(number: number): string {
  const first =
    number >= FIRST_TKP ? FIRST_TKP : number >= FIRST_TIU ? FIRST_TIU : 1;
  return "ABCDE"[(number - first) % 5] ?? "";
}

/**
 * The label of the option that scores least in question `number`: one that
 * is not correct in TWK and TIU, and the one of weight 1 in TKP.
 */
export function least(number: number): string {
  const shift = number >= FIRST_TKP ? 4 : 1;
  return "ABCDE"[("ABCDE".indexOf(best(number)) + shift) % 5] ?? "";
}

/**
 * The runs on the question screen of an attempt just started on `page`,
 * which answer three questions with their best options and end at the
 * questions.
 */
export async function questionRuns(runs: Runs, page: Page): Promise<void> {
  await expectPlace(page, 1, QUESTIONS);
  await timeLeftRun(runs, page);
  await runs.run("five options and a figure", async () => {
    await expectOptions(page, "ABCDE");
    await open(page, FIRST_TIU + 1, QUESTIONS);
    await expect(
      page.getByRole("img", {
        name: "Empat persegi, makin besar dari kiri ke kanan",
      }),
    ).toBeVisible();
    await open(page, 1, QUESTIONS);
  });
  await answer(page, best(1));
  await answeredRuns(runs, page, best(1));

  // The candidate moves across the sections, and changes an answer.
  await runs.run("any question in any order", async () => {
    await open(page, FIRST_TKP, QUESTIONS);
    await answer(page, "B");
    await open(page, 2, QUESTIONS);
    await answer(page, best(2));
    await open(page, FIRST_TKP, QUESTIONS);
    await expect(option(page, "B")).toBeChecked();
    await answer(page, best(FIRST_TKP));
  });
  await beforeEndRuns(runs, page, QUESTIONS - 3);
}

/** Answers each question on `page` from the first, with the option `chosen` gives it. */
export async function answerEach(
  page: Page,
  chosen: (number: number) => string,
): Promise<void> {
  await open(page, 1, QUESTIONS);
  for (let number = 1; number <= QUESTIONS; number += 1) {
    await expectPlace(page, number, QUESTIONS);
    await answer(page, chosen(number));
    if (number < QUESTIONS) {
      await page.locator('[part="next"]').click();
    }
  }
}

/** Expects the result on `page` to state the most of each section. */
export async function expectFullSections(page: Page): Promise<void> {
  await expect(page.locator(".values dt")).toHaveText([
    "Tes Wawasan Kebangsaan",
    "Tes Intelegensia Umum",
    "Tes Karakteristik Pribadi",
  ]);
  await expect(page.locator(".values dd")).toHaveText([
    /^150\s+of 150$/,
    /^175\s+of 175$/,
    /^225\s+of 225$/,
  ]);
}
