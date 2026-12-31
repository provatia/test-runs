/**
 * The journey of a candidate of IELTS on computer, which IELTS Academic,
 * IELTS General Training, and IELTS for UKVI share: the check of the sound,
 * Listening, Reading, and Writing in one attempt, marked by two markers, and
 * the result once released.
 */
import { type Browser, expect } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import {
  closeExamination,
  giveNeeded,
  markEachQuestion,
  releaseOthers,
  signInStaff,
} from "../../steps/staff.ts";
import {
  answer,
  endPart,
  endPartOrTest,
  estimate,
  expectPlace,
  expectSaved,
  newPage,
  open,
  option,
  place,
  publishExamination,
} from "../../steps/simulation.ts";
import {
  reportRuns,
  resultLaterRun,
  scoresReadRun,
  type ShownScore,
} from "../steps/results.ts";
import {
  deviceCheckRun,
  playsOnRun,
  sharedPlaysOnceRun,
  timeLeftRun,
  volumeRun,
  wordCountRun,
} from "../steps/question-screen.ts";
import type { Runs } from "../steps/runs.ts";

/** The number of the last question of Listening. */
const LISTENING = 40;

/** The number of the last question of Reading. */
const READING = 80;

/** The number of the last question of Writing. */
const WRITING = 82;

/** A test of IELTS on computer, as its reference simulation holds it. */
export interface IeltsTest {
  /** The directory of its reference simulation. */
  readonly programme: string;
  readonly test: string;
  /**
   * The number that the text of the last question of the Writing taken states:
   * its place among the papers of both forms, where the test offers two.
   */
  readonly lastTask: number;
  /** The parts the candidate chooses, where the test offers two forms. */
  readonly chosen?: readonly string[];
  /** What is read after the overall band. */
  readonly scores: readonly ShownScore[];
}

/**
 * Takes a test of IELTS as a candidate, from the entry to the result, as
 * the journey sheet of its programme says.
 */
export async function takeIelts(
  runs: Runs,
  browser: Browser,
  { programme, test, lastTask, chosen, scores }: IeltsTest,
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const ani = { name: "Ani Wulandari", reference: `${mark}-1` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates: [ani],
    mark,
    deviceCheck: "sound",
    warningMinutes: 1,
    offersSupports: true,
    scoreReports: true,
  });
  const [firstMarker, secondMarker] = await signInStaff(
    administrator,
    ["marker", "marker"] as const,
    () => newPage(browser),
    mark,
  );
  await runs.run("time warning setting", async () => {
    await administrator.goto(`/examinations/${id}/settings`);
    await expect(
      administrator.getByText(/warned when 1 minute is left/),
    ).toBeVisible();
  });
  if (chosen !== undefined) {
    await giveNeeded(administrator, id, ani, { parts: chosen });
  }

  const candidate = await newPage(browser);
  await enterCode(candidate, codeOf(ani));
  await deviceCheckRun(runs, candidate, false);
  await candidate.getByRole("button", { name: "Start" }).click();

  // Listening, with one recording of 30 minutes.
  await expectPlace(candidate, [1, 7], LISTENING);
  await playsOnRun(runs, candidate, 11, LISTENING);
  await timeLeftRun(runs, candidate);
  await runs.run("kinds of question", async () => {
    // Notes with seven gaps, three questions with one each, an option of
    // three, two statements of five, and a map to whose places the entries
    // of a list are moved. One answer of each right, but for the questions.
    await open(candidate, [8, 10], LISTENING);
    await expect(candidate.getByRole("textbox")).toHaveCount(3);
    await open(candidate, [1, 7], LISTENING);
    await expect(candidate.getByRole("textbox")).toHaveCount(7);
    await candidate
      .getByRole("textbox", { name: "Answer 1 of 7", exact: true })
      .fill("8");
    await expectSaved(candidate);
    await open(candidate, 11, LISTENING);
    await expect(candidate.getByRole("radio")).toHaveCount(3);
    await answer(candidate, "A");
    await open(candidate, [14, 15], LISTENING);
    for (const label of "BC") {
      await candidate
        .getByRole("checkbox", { name: `Pernyataan ${label}` })
        .click();
    }
    await expect(
      candidate.getByRole("checkbox", { checked: true }),
    ).toHaveCount(2);
    await expectSaved(candidate);
    await open(candidate, [16, 20], LISTENING);
    const map = candidate.locator("provatia-gap-match-interaction");
    const list = map.getByRole("group", { name: "Choices" });
    await expect(list.getByRole("button")).toHaveCount(6);
    // A gap is a control in the text, not a button element as the entries are.
    const places = map.locator('[role="button"]');
    await expect(places).toHaveCount(5);
    await list.getByRole("button", { name: "Jawaban F" }).click();
    await places.first().click();
    await expect(places.first()).toHaveText("Jawaban F");
    await expectSaved(candidate);
  });
  await sharedPlaysOnceRun(runs, candidate);
  await open(candidate, 13, LISTENING);
  await volumeRun(runs, candidate);
  await runs.run("flag a question", async () => {
    const flag = candidate.getByRole("button", { name: "Flag" });
    const flagged = candidate.getByRole("button", {
      name: /^Question 13, .*\bflagged\b/,
    });
    await flag.click();
    await place(candidate).click();
    await expect(flagged).toBeVisible();
    await candidate.keyboard.press("Escape");
    await flag.click();
    await place(candidate).click();
    await expect(flagged).toHaveCount(0);
    await candidate.keyboard.press("Escape");
  });
  await runs.run("list marks answered", async () => {
    await place(candidate).click();
    await expect(
      candidate.getByRole("button", {
        name: "Questions 1 to 7, 1 of 7 answered",
      }),
    ).toBeVisible();
    await expect(
      candidate.getByRole("button", { name: "Question 13, not answered" }),
    ).toBeVisible();
    await candidate.keyboard.press("Escape");
  });
  // The note stays while the candidate moves to another question and back.
  await runs.run("highlight and note", async () => {
    await candidate.getByText("Pilih satu jawaban.").click({ clickCount: 3 });
    await candidate
      .getByRole("button", { name: "Highlight", exact: true })
      .click();
    await candidate.getByRole("button", { name: "Notes", exact: true }).click();
    await candidate
      .getByRole("button", { name: /^Highlight “Pilih satu jawaban/ })
      .click();
    await candidate
      .getByRole("textbox", { name: "Note" })
      .fill("Dengar tahunnya");
    await candidate.keyboard.press("Escape");
    await open(candidate, 12, LISTENING);
    await open(candidate, 13, LISTENING);
    await candidate
      .getByRole("button", {
        name: /^Highlight “Pilih satu jawaban.*”, with a note$/,
      })
      .click();
    await expect(candidate.getByRole("textbox", { name: "Note" })).toHaveValue(
      "Dengar tahunnya",
    );
    await candidate.keyboard.press("Escape");
  });
  await runs.run("contrast for every candidate", async () => {
    await candidate
      .getByRole("button", { name: "Display", exact: true })
      .click();
    await expect(
      candidate.getByRole("radio", { name: "High contrast" }),
    ).toBeVisible();
    await candidate.keyboard.press("Escape");
  });
  await endPart(candidate);

  // Reading, its first question answered rightly.
  await expectPlace(candidate, LISTENING + 1, READING);
  await expect(option(candidate, "C")).toBeVisible();
  await answer(candidate, "A");
  await endPart(candidate);

  // Writing, the two tasks, numbered on from the Reading taken alone.
  await expectPlace(candidate, WRITING - 1, WRITING);
  await wordCountRun(runs, candidate);
  await candidate.getByRole("textbox").fill("Grafik itu menunjukkan dua hal.");
  await expectSaved(candidate);
  await open(candidate, WRITING, WRITING);
  await candidate.getByRole("textbox").fill("Saya setuju dengan pendapat itu.");
  await expectSaved(candidate);
  if (chosen === undefined) {
    await endTest(candidate);
  } else {
    // The Writing of the form not chosen follows for nobody, so the page
    // before the end offers the end of the part.
    await endPartOrTest(candidate);
  }
  await expectPage(candidate, "Done. All your answers are saved.");

  // Two markers give each task band 9 for each of the four criteria. With
  // Listening's four right answers, band 2, and Reading's one, the mean is 4.
  // The marking screen names the questions of a test that draws them, or has
  // chosen parts, by title.
  const tasks = [lastTask - 1, lastTask].map(
    (number) => `Soal nomor ${String(number)}`,
  );
  const title = `${test}, ${mark}`;
  await markEachQuestion(firstMarker, title, tasks, 9, 9, 9, 9);
  await markEachQuestion(secondMarker, title, tasks, 9, 9, 9, 9);
  await closeExamination(administrator, id);
  await resultLaterRun(runs, candidate, codeOf(ani));
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    await expectResult(candidate, codeOf(ani), "4 of 9");
  });
  await scoresReadRun(
    runs,
    "all scores read",
    { page: candidate, code: codeOf(ani) },
    [
      ["Rata-rata tanpa Speaking (mean without Speaking)", "4 of 9"] as const,
      ...scores,
    ].map(([label, value]) => [estimate(label), value]),
  );
  await reportRuns(
    runs,
    browser,
    { page: candidate, code: codeOf(ani), candidate: ani.name },
    ["report looked up by number"],
  );
}
