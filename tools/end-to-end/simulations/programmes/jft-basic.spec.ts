import { expect, test } from "@playwright/test";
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
  through,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import { expectOptions, timeLeftRun } from "../steps/question-screen.ts";
import { scoresReadRun } from "../steps/results.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

test("a candidate of JFT-Basic reads the directions in the candidate language, takes the four sections under one hour, plays a recording twice, and reads the score, the level, and the right answers of each section at the end, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("jft-basic");
  const { administrator, codeOf } = await publishExamination(browser, {
    programme: "jft-basic",
    test: "JFT-Basic",
    candidates: [ANI],
    mark: MARK,
    atCompletion: true,
    scoreReports: true,
  });
  await givePnp(administrator, ANI.reference, KEYWORDS_IN_INDONESIAN);

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await ani.getByRole("button", { name: "Start" }).click();
  await timeLeftRun(runs, ani);
  await runs.run("directions in the candidate language", async () => {
    await expect(ani.getByRole("note", { name: "Translations" })).toHaveText(
      "Soal nomor 1: pilih jawaban yang benar.",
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
  await runs.run("flag a question", async () => {
    await ani.locator('[part="next"]').click();
    // A flag pressed before the move ends would flag the first question.
    await expect(ani.getByRole("note", { name: "Translations" })).toHaveText(
      "Soal nomor 2: pilih jawaban yang benar.",
    );
    const flag = ani
      .getByRole("checkbox", { name: "Flag" })
      .or(ani.getByRole("button", { name: "Flag" }));
    await flag.click();
    await place(ani).click();
    await expect(
      ani.getByRole("button", { name: /^Question 2, .*\bflagged\b/ }),
    ).toBeVisible();
    await ani.keyboard.press("Escape");
  });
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
    await expect(play).toBeEnabled({ timeout: 20_000 });
    await play.click();
    await expect(ani.getByText(/Plays\s*2\s*\/\s*2/)).toBeVisible();
    await expect(play).toHaveAttribute("aria-disabled", "true", {
      timeout: 20_000,
    });
  });
  // Next on a question not answered asks first, here and on the next.
  const goOn = ani.locator('provatia-answer-check [part="go-on"]');
  await runs.run("move on confirmed when unanswered", async () => {
    for (const number of [25, 26]) {
      await expect(
        ani.getByText(`Question ${String(number)}: choose the right answer.`),
      ).toBeVisible();
      await ani.locator('[part="next"]').click();
      await expect(
        ani.getByText("You have not answered this question"),
      ).toBeVisible();
      await goOn.click();
    }
  });
  // From the last question of Listening, Next goes on to Reading.
  const reading = ani.getByText("Question 37: choose the right answer.");
  await through(ani, reading);
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*15\s+of 250\s*$/);
  });
  // The first question of Script and Vocabulary alone was answered.
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [estimate("Total"), "15 of 250"],
      [estimate("Assessment result"), "＊"],
      [estimate("Script and Vocabulary, correct answers"), "1 of 12"],
      [estimate("Conversation and Expression, correct answers"), "0 of 12"],
      [estimate("Listening Comprehension, correct answers"), "0 of 12"],
      [estimate("Reading Comprehension, correct answers"), "0 of 12"],
    ],
  );
  runs.write();
});
