/**
 * SKD, which SKD CPNS and Seleksi Kedinasan hold with the same questions, in
 * another order for each candidate: its options, its question screen, and its
 * scores.
 */
import { expect, type Page } from "@playwright/test";

import { answer, expectPlace, open, option } from "../../steps/simulation.ts";
import {
  answeredCountRun,
  answeredRuns,
  beforeEndRuns,
  expectOptions,
  keyShown,
  optionOf,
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
 * The label of the option that scores least in the question `key`: one that
 * is not correct in TWK and TIU, and the one of weight 1 in TKP.
 */
export function least(key: string): string {
  return optionOf(key, key.startsWith("TKP") ? 4 : 1);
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
    // Every second question of TIU shows a figure, wherever its candidate
    // meets it.
    let number = FIRST_TIU;
    do {
      await open(page, number, QUESTIONS);
      number += 1;
    } while (!/[02468]$/.test(await keyShown(page)));
    await expect(
      page.getByRole("img", {
        name: "Empat buah persegi, makin besar dari kiri ke kanan",
      }),
    ).toBeVisible();
    await open(page, 1, QUESTIONS);
  });
  const first = optionOf(await keyShown(page));
  await answer(page, first);
  await answeredCountRun(runs, page);
  await answeredRuns(runs, page, first);

  // The candidate moves across the sections, and changes an answer.
  await runs.run("any question in any order", async () => {
    await open(page, FIRST_TKP, QUESTIONS);
    const key = await keyShown(page);
    await answer(page, least(key));
    await open(page, 2, QUESTIONS);
    await answer(page, optionOf(await keyShown(page)));
    await open(page, FIRST_TKP, QUESTIONS);
    await expect(option(page, least(key))).toBeChecked();
    await answer(page, optionOf(key));
  });
  await beforeEndRuns(runs, page, QUESTIONS - 3);
}

/**
 * Candidates of SKD with 5 points each, for one right answer, who end with
 * `end`: that of TKP ranks before that of TIU, and TIU before TWK
 * (Peraturan Menteri PANRB Nomor 18 Tahun 2026, Pasal 28 ayat (6), and for
 * Seleksi Kedinasan Nomor 13 Tahun 2026, Pasal 13 ayat (7)).
 */
export function tiedInSkd(end: (page: Page) => Promise<void>) {
  return [FIRST_TKP, FIRST_TIU, 1].map((first) => ({
    take: async (page: Page) => {
      await open(page, first, QUESTIONS);
      await answer(page, optionOf(await keyShown(page)));
      await end(page);
    },
  }));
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
