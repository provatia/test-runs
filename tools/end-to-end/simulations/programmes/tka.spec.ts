import { expect, type Page, test } from "@playwright/test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import {
  type Candidate,
  chooseFor,
  closeExamination,
  releaseOnceScored,
} from "../../steps/staff.ts";
import {
  answer,
  endPartOrTest,
  estimate,
  expectPlace,
  expectSaved,
  newPage,
  open,
  option,
  publishExamination,
  TIME_ZONE,
} from "../../steps/simulation.ts";
import {
  admissionRuns,
  deliveryRuns,
  identityRuns,
  roomStaffRuns,
  startCodeRun,
} from "../steps/delivery.ts";
import { reportRuns, scoresReadRun } from "../steps/results.ts";
import { answerStatements, detailsRun } from "../steps/question-screen.ts";
import { Runs } from "../steps/runs.ts";

test.use({ timezoneId: TIME_ZONE });

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };
const CITRA = { name: "Citra Lestari", reference: `${MARK}-3` };

/** The questions of the practice, and of each compulsory part and survey. */
const COMPULSORY = [3, 30, 5, 30, 5, 25] as const;

/** The questions of each part of a subject a candidate chooses. */
const CHOSEN = 30;

/**
 * The number that the text of the first question of each subject a candidate
 * chooses states: its place among all the subjects of the reference
 * simulation.
 */
const FIRST_OF = { fisika: 189, kimia: 219, biologi: 249, ekonomi: 279 };

/** A subject a candidate of the run chooses. */
type Subject = keyof typeof FIRST_OF;

/**
 * Takes the candidate of `accessCode`, who chose `subjects` and answers
 * nothing, through every part they are presented: the practice, the
 * compulsory subjects with their surveys, and then the subjects chosen, in
 * the order of the test, each known by the text of its first question, and
 * none other.
 */
async function takeChosen(
  page: Page,
  accessCode: string,
  subjects: readonly Subject[],
): Promise<void> {
  await enterCode(page, accessCode);
  await page.getByRole("button", { name: "Start" }).click();
  let before = 0;
  for (const count of COMPULSORY) {
    await expectPlace(page, before + 1, before + count);
    before += count;
    await endPartOrTest(page);
  }
  // The subjects not chosen are not counted: the first chosen goes on from
  // the 98 questions before it, and the second from the first's 30.
  for (const subject of subjects) {
    await expectPlace(page, before + 1, before + CHOSEN);
    const first = new RegExp(`^Soal nomor ${String(FIRST_OF[subject])}:`);
    await expect(page.getByText(first)).toBeVisible();
    before += CHOSEN;
    await endPartOrTest(page);
  }
  await expectPage(page, "Done. All your answers are saved.");
}

test("a candidate of TKA practises, takes the compulsory subjects and their surveys, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
}) => {
  const runs = new Runs("tka");
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "tka",
    test: "TKA",
    candidates: [ANI, BUDI, CITRA],
    mark: MARK,
    scoreReports: true,
  });
  // Ani chose no subject; Budi and Citra two each, of which none is the
  // same. Each is presented the parts of their own after the compulsory
  // ones, the first of them titled as the subject.
  const budi = await newPage(browser);
  await runs.run("subjects of an entry", async () => {
    const choices: readonly (readonly [Candidate, readonly Subject[]])[] = [
      [BUDI, ["fisika", "kimia"]],
      [CITRA, ["biologi", "ekonomi"]],
    ];
    for (const [candidate, chosen] of choices) {
      await chooseFor(administrator, id, candidate, ["CHOSEN_PARTS", chosen]);
    }
    for (const [candidate, chosen] of choices) {
      const page = candidate === BUDI ? budi : await newPage(browser);
      await takeChosen(page, codeOf(candidate), chosen);
    }
  });

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await detailsRun(runs, ani, [ANI.name]);

  // The practice asks one question of each kind.
  await runs.run("named for a screen reader", async () => {
    await expectPlace(ani, 1, 3);
    await expect(
      ani.getByRole("button", { name: /^Time left: / }),
    ).toBeVisible();
    await expect(
      ani.getByRole("radio", { name: /^Jawaban [A-E]$/ }),
    ).toHaveCount(5);
  });
  await runs.run("three kinds of question", async () => {
    for (const label of "ABCDE") {
      await expect(option(ani, label)).toBeVisible();
    }
    await answer(ani, "A");
    await open(ani, 2, 3);
    for (const label of "BC") {
      await ani.getByRole("checkbox", { name: `Pernyataan ${label}` }).click();
    }
    await expect(ani.getByRole("checkbox", { checked: true })).toHaveCount(2);
    await expectSaved(ani);
    await open(ani, 3, 3);
    await answerStatements(ani, ["Salah", "Benar", "Salah"]);
    await expectSaved(ani);
  });
  await endPartOrTest(ani);

  // Bahasa Indonesia, 1 point, its survey, Bahasa Inggris, its survey, and
  // Matematika, each numbered on from the questions before it; the
  // examination names no subject Ani chose.
  let before = 3;
  for (const [count, answers] of [
    [30, true],
    [5, true],
    [30, false],
    [5, false],
    [25, false],
  ] as const) {
    await expectPlace(ani, before + 1, before + count);
    before += count;
    if (answers) {
      await answer(ani, "A");
    }
    await endPartOrTest(ani);
  }
  await expectPage(ani, "Done. All your answers are saved.");
  const scoresAtEnd = await ani.locator(".score").count();

  await closeExamination(administrator, id);
  await releaseOnceScored(administrator, id, 3);
  await runs.run("result after release", async () => {
    expect(scoresAtEnd, "scores shown on the end page").toBe(0);
    await expectResult(ani, codeOf(ANI), "510.83");
  });
  // An ability is estimated from the questions the attempt presented: Ani
  // saw the first of each subject alone, of discrimination 1 and difficulty
  // -2. With a standard normal prior, it right is 0.1083, and it not
  // answered -0.7732, placed at a mean of 500 and a deviation of 100.
  await runs.run("score on the scale", async () => {
    await expect(ani.locator(".total .score")).toHaveText("510.83");
    await expect(ani.locator(".values dd")).toHaveText(["422.68", "422.68"]);
  });
  // Budi answered nothing. A score of each subject taken, and none of the
  // other 18 or of the whole test; none reaches the 725 of Istimewa.
  await scoresReadRun(
    runs,
    "all scores read",
    { page: budi, code: codeOf(BUDI) },
    [
      "Bahasa Indonesia Wajib dan Literasi Membaca",
      "Bahasa Inggris Wajib",
      "Matematika Wajib dan Numerasi Dasar",
      "Fisika",
      "Kimia",
    ].map((subject) => [estimate(subject), "422.68"] as const),
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report verified by code", "report looked up by number"],
  );
  await deliveryRuns(runs, administrator, id, [
    "report of the examination",
    "items shared with another examination",
  ]);
  runs.write();
});

test("the staff of TKA admit its candidates, release the start code, and see who waits, as the rules of its owner ask", async ({
  browser,
}) => {
  const runs = new Runs("tka");
  const simulation = { programme: "tka", test: "TKA" };
  await admissionRuns(runs, browser, simulation);
  await startCodeRun(runs, browser, simulation);
  await roomStaffRuns(runs, browser, simulation);
  await identityRuns(runs, browser, simulation, [
    "slip with photo and room",
    "photo beside the waiting entry",
  ]);
  runs.write();
});
