/**
 * The journey of a candidate of IELTS on computer, which IELTS Academic,
 * IELTS General Training, and IELTS for UKVI share: Listening, Reading,
 * and Writing in one attempt, marked by two markers, and the result once
 * released.
 */
import { type Browser, expect, type Page } from "@playwright/test";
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
import { admissionRuns, identityRuns } from "../steps/delivery.ts";
import { reportRuns, resultLaterRun, scoresReadRun } from "../steps/results.ts";
import { timeLeftRun } from "../steps/question-screen.ts";
import { Runs } from "../steps/runs.ts";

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
}

/** The recording shared by the question shown, and whether it plays. */
async function playing(page: Page): Promise<{ at: number; paused: boolean }> {
  return page
    .locator("audio")
    .first()
    .evaluate((audio: HTMLAudioElement) => ({
      at: audio.currentTime,
      paused: audio.paused,
    }));
}

/**
 * Takes a test of IELTS as a candidate, from the entry to the result, as
 * the journey sheet of its programme says.
 */
export async function takeIelts(
  browser: Browser,
  { programme, test, lastTask, chosen }: IeltsTest,
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const ani = { name: "Ani Wulandari", reference: `${mark}-1` };
  const runs = new Runs(programme);
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test,
    candidates: [ani],
    mark,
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
  await candidate.getByRole("button", { name: "Start" }).click();

  // Listening. The recording of 10 seconds starts by itself, plays on at
  // the next question, whose question takes the focus, and, once ended,
  // offers nothing that plays it again.
  // player/rendering#Recording that plays on
  await expectPlace(candidate, [1, 10], LISTENING);
  await runs.run("recording plays on", async () => {
    await expect
      .poll(async () => (await playing(candidate)).at)
      .toBeGreaterThan(1);
    const before = await playing(candidate);
    await open(candidate, 11, LISTENING);
    const after = await playing(candidate);
    expect(after.paused, "the recording paused").toBe(false);
    expect(after.at, "the recording's time").toBeGreaterThanOrEqual(before.at);
    await expect(
      candidate.locator('provatia-player [part="item"]'),
    ).toBeFocused();
  });
  await timeLeftRun(runs, candidate);
  await runs.run("kinds of question", async () => {
    // Notes with ten gaps, an option of three, two statements of five, and
    // a plan whose places are matched with a list.
    await open(candidate, [1, 10], LISTENING);
    await expect(candidate.getByRole("textbox")).toHaveCount(10);
    await candidate
      .getByRole("textbox", { name: "Soal nomor 1", exact: true })
      .fill("8");
    await expectSaved(candidate);
    await open(candidate, 11, LISTENING);
    await expect(candidate.getByRole("radio")).toHaveCount(3);
    await answer(candidate, "A");
    await open(candidate, [15, 16], LISTENING);
    for (const label of "AC") {
      await candidate
        .getByRole("checkbox", { name: `Pernyataan ${label}` })
        .click();
    }
    await expect(
      candidate.getByRole("checkbox", { checked: true }),
    ).toHaveCount(2);
    await expectSaved(candidate);
    await open(candidate, [17, 20], LISTENING);
    await expect(
      candidate.getByRole("radiogroup", { name: /^Butir/ }),
    ).toHaveCount(4);
  });
  await runs.run("recording plays once", async () => {
    const recording = candidate.locator("audio").first();
    await expect
      .poll(() => recording.evaluate((audio: HTMLAudioElement) => audio.ended))
      .toBe(true);
    await expect(recording).not.toHaveAttribute("controls");
    await candidate.keyboard.press("Space");
    expect(
      await playing(candidate),
      "the recording after its end",
    ).toMatchObject({ paused: true });
  });
  await open(candidate, 13, LISTENING);
  await runs.run("volume", async () => {
    await expect(
      candidate.getByRole("slider", { name: /^Volume/ }),
    ).toBeVisible();
  });
  await runs.run("flag a question", async () => {
    const flag = candidate
      .getByRole("checkbox", { name: "Flag" })
      .or(candidate.getByRole("button", { name: "Flag" }));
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
        name: "Questions 1 to 10, 1 of 10 answered",
      }),
    ).toBeVisible();
    await expect(
      candidate.getByRole("button", { name: "Question 13, not answered" }),
    ).toBeVisible();
    await candidate.keyboard.press("Escape");
  });
  // The note stays while the candidate moves to another question and back.
  await runs.run("highlight and note", async () => {
    await candidate.getByText(/^Soal nomor 13\b/).click({ clickCount: 3 });
    await candidate
      .getByRole("button", { name: "Highlight", exact: true })
      .click();
    await candidate.getByRole("button", { name: "Notes", exact: true }).click();
    await candidate
      .getByRole("button", { name: /^Highlight “Soal nomor 13/ })
      .click();
    await candidate
      .getByRole("textbox", { name: "Note" })
      .fill("Dengar tahunnya");
    await candidate.keyboard.press("Escape");
    await open(candidate, 14, LISTENING);
    await open(candidate, 13, LISTENING);
    await candidate
      .getByRole("button", {
        name: /^Highlight “Soal nomor 13.*”, with a note$/,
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
  await runs.run("word count", async () => {
    await candidate.getByRole("textbox").fill("Mars has  two moons");
    await expect(candidate.getByText(/\b4 words\b/).first()).toBeVisible();
  });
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
  await resultLaterRun(runs, candidate);
  runs.write();

  // Two markers give each task band 6: Writing (6 + 2 × 6) / 3 is 6, and
  // with Listening's 3 points, band 1, and Reading's 1, band 0.5, the
  // mean is (1 + 0.5 + 6) / 3, 2.5. The marking screen names the
  // questions of a test that draws them, or has chosen parts, by title.
  const tasks = [lastTask - 1, lastTask].map(
    (number) => `Soal nomor ${String(number)}`,
  );
  const title = `${test}, ${mark}`;
  await markEachQuestion(firstMarker, title, tasks, 6);
  await markEachQuestion(secondMarker, title, tasks, 6);
  await closeExamination(administrator, id);
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    await expectResult(candidate, codeOf(ani), "2.5 of 9");
  });
  await scoresReadRun(
    runs,
    "all scores read",
    { page: candidate, code: codeOf(ani) },
    [
      [
        estimate("Rata-rata tanpa Speaking (mean without Speaking)"),
        "2.5 of 9",
      ],
      [estimate("Listening"), "1 of 9"],
      [estimate("Reading"), "0.5 of 9"],
      [estimate("Writing"), "6 of 9"],
    ],
  );
  await reportRuns(
    runs,
    browser,
    { page: candidate, code: codeOf(ani), candidate: ani.name },
    ["report looked up by number"],
  );
  await admissionRuns(runs, browser, { programme, test });
  await identityRuns(runs, browser, { programme, test }, [
    "photo beside the waiting entry",
  ]);
  runs.write();
}
