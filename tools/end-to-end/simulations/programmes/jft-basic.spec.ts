import { expect } from "@playwright/test";
import { checkAnswers, endTest } from "@provatia/player-testing/end-test";

import { enterCode, expectPage } from "../../steps/candidate.ts";
import {
  answer,
  endPart,
  estimate,
  givePnp,
  KEYWORDS_IN_INDONESIAN,
  newPage,
  open,
  place,
  publishExamination,
  question,
  through,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  detailsRun,
  deviceCheckRun,
  expectOptions,
  flagRun,
  skipToTheEnd,
  timeLeftRun,
} from "../steps/question-screen.ts";
import { scoresReadRun } from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

test("a candidate of JFT-Basic checks the sound, reads the directions in the candidate language, takes the four sections and the survey under one hour, plays a recording twice, and reads the score, the level, and the right answers of each section at the end, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, codeOf } = await publishExamination(browser, {
    programme: "jft-basic",
    test: "JFT-Basic",
    candidates: [ANI],
    mark: MARK,
    deviceCheck: "sound",
    atCompletion: true,
    scoreReports: true,
  });
  await givePnp(administrator, ANI.reference, KEYWORDS_IN_INDONESIAN);

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await deviceCheckRun(runs, ani, false);
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);
  await timeLeftRun(runs, ani);
  await runs.run("directions in the candidate language", async () => {
    await expect(ani.getByRole("note", { name: "Translations" })).toHaveText(
      "Pilih jawaban yang benar.",
    );
  });
  await runs.run("japanese in its font", async () => {
    // The first sentence with a word underlined.
    await open(ani, 7, 12);
    const sentence = ani.locator('provatia-item p[lang="ja"]').first();
    await expect(sentence).toContainText("これは わたしの");
    await expect(sentence).toHaveCSS(
      "font-family",
      /Hiragino|Noto Sans (CJK )?JP|Yu Gothic|Meiryo/,
    );
    await open(ani, 1, 12);
  });
  await runs.run("three options", async () => {
    await expectOptions(ani, "ABC");
  });
  // The first question, answered rightly: 1 of the 48, which gives 15.
  await answer(ani, "A");
  await runs.run("list marks answered", async () => {
    await place(ani).click();
    await expect(
      ani.getByRole("button", { name: "Question 1, answered" }),
    ).toBeVisible();
    await expect(
      ani.getByRole("button", { name: "Question 2, not answered" }),
    ).toBeVisible();
    await ani.keyboard.press("Escape");
  });
  await ani.locator('[part="next"]').click();
  // A flag pressed before the move ends would flag the first question.
  await expect(question(ani, 2)).toBeVisible();
  await flagRun(runs, ani, 2);
  await checkAnswers(ani);
  await runs.run("confirmation before end of section", async () => {
    await expect(ani.getByText("11 questions not answered")).toBeVisible();
    await expect(
      ani.locator('provatia-answer-check [part="end-test-part"]'),
    ).toBeVisible();
  });
  await ani.locator('provatia-answer-check [part="end-test-part"]').click();
  await endPart(ani);

  // Listening Comprehension: the candidate starts the recording and may
  // play it twice.
  await runs.run("recording played twice", async () => {
    const play = ani.getByRole("button", { name: "Play" });
    await play.click();
    await expect(ani.getByText(/Plays\s*1\s*\/\s*2/)).toBeVisible();
    await skipToTheEnd(ani);
    await expect(play).toBeEnabled();
    await play.click();
    await expect(ani.getByText(/Plays\s*2\s*\/\s*2/)).toBeVisible();
    await skipToTheEnd(ani);
    await expect(play).toHaveAttribute("aria-disabled", "true");
  });
  // Next on a question not answered asks first, here and on the next.
  const goOn = ani.locator('provatia-answer-check [part="go-on"]');
  await runs.run("move on confirmed when unanswered", async () => {
    for (const number of [25, 26]) {
      await expect(question(ani, number)).toBeVisible();
      await ani.locator('[part="next"]').click();
      await expect(
        ani.getByText("You have not answered this question"),
      ).toBeVisible();
      await goOn.click();
    }
  });
  // From the last question of Listening, Next goes on to Reading, which the
  // survey follows.
  await through(ani, question(ani, 37));
  await endPart(ani);
  await expect(question(ani, 49)).toBeVisible();
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(
      "15 on a scale from 10 to 250",
    );
  });
  // The first question of Script and Vocabulary alone was answered.
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [estimate("Total"), "15 on a scale from 10 to 250"],
      [estimate("Assessment result"), "＊"],
      [estimate("Script and Vocabulary, correct answers"), "1 of 12"],
      [estimate("Conversation and Expression, correct answers"), "0 of 12"],
      [estimate("Listening Comprehension, correct answers"), "0 of 12"],
      [estimate("Reading Comprehension, correct answers"), "0 of 12"],
    ],
  );
});

takenByEachHand({
  programme: "jft-basic",
  test: "JFT-Basic",
  entries: [{ pnp: KEYWORDS_IN_INDONESIAN }],
});
