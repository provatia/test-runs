/**
 * The runs that TKA and TKA SD/SMP share: one regulation of the ministry
 * states the practice, the login, and the staff of a room for both.
 */
import { type Browser, expect, type Page } from "@playwright/test";

import { expectPage } from "../../steps/candidate.ts";
import {
  answer,
  endPartOrTest,
  expectPlace,
  expectSaved,
  open,
} from "../../steps/simulation.ts";
import {
  admissionRuns,
  identityRuns,
  roomStaffRuns,
  startCodeRun,
} from "../steps/delivery.ts";
import {
  answerStatements,
  expectOptions,
  screenReaderRun,
} from "../steps/question-screen.ts";
import type { Runs } from "../steps/runs.ts";

/**
 * The runs "named for a screen reader" and "three kinds of question": the
 * practice that `page` stands in asks one question of each kind, the first
 * with the options `labels`. Ends the practice.
 */
export async function practiceRuns(
  runs: Runs,
  page: Page,
  labels: string,
): Promise<void> {
  await expectPlace(page, 1, 3);
  await screenReaderRun(runs, page, labels.length);
  await runs.run("three kinds of question", async () => {
    await expectOptions(page, labels);
    await answer(page, "A");
    await open(page, 2, 3);
    for (const label of "BC") {
      await page.getByRole("checkbox", { name: `Pernyataan ${label}` }).click();
    }
    await expect(page.getByRole("checkbox", { checked: true })).toHaveCount(2);
    await expectSaved(page);
    await open(page, 3, 3);
    await answerStatements(page, ["Salah", "Benar", "Salah"]);
    await expectSaved(page);
  });
  await endPartOrTest(page);
}

/**
 * Takes the candidate on `page` from the practice through `parts`, each with
 * its number of questions, numbered on from those before it, and whether they
 * answer its first with `A`, to the end of the test.
 */
export async function takeParts(
  page: Page,
  parts: readonly (readonly [questions: number, isAnswered: boolean])[],
): Promise<void> {
  // The three questions of the practice come before.
  let before = 3;
  for (const [count, isAnswered] of parts) {
    await expectPlace(page, before + 1, before + count);
    before += count;
    if (isAnswered) {
      await answer(page, "A");
    }
    await endPartOrTest(page);
  }
  await expectPage(page, "Done. All your answers are saved.");
}

/**
 * The runs of the login and the staff of a room, on examinations of the
 * reference simulation `simulation`.
 */
export async function roomRuns(
  runs: Runs,
  browser: Browser,
  simulation: { readonly programme: string; readonly test: string },
): Promise<void> {
  await admissionRuns(runs, browser, simulation);
  await startCodeRun(runs, browser, simulation);
  await roomStaffRuns(runs, browser, simulation);
  await identityRuns(runs, browser, simulation, [
    "slip with photo and room",
    "photo beside the waiting entry",
  ]);
}
