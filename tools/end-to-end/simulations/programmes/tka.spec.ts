import { expect, type Page } from "@playwright/test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import {
  type Candidate,
  closeExamination,
  giveNeeded,
  releaseOnceScored,
} from "../../steps/staff.ts";
import {
  endPartOrTest,
  estimate,
  expectPlace,
  newPage,
  publishExamination,
  questionShown,
} from "../../steps/simulation.ts";
import { deliveryRuns } from "../steps/delivery.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  printedReportsRun,
  reportRuns,
  resultLaterRun,
  scoresReadRun,
} from "../steps/results.ts";
import { detailsRun } from "../steps/question-screen.ts";
import { test } from "../steps/runs.ts";
import { practiceRuns, takeParts } from "./tka.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };
const CITRA = { name: "Citra Lestari", reference: `${MARK}-3` };

/** The questions of the practice, and of each compulsory part and survey. */
const COMPULSORY = [3, 30, 5, 30, 5, 25] as const;

/** The questions of each part of a subject a candidate chooses. */
const CHOSEN = 25;

/** The section of each subject that a candidate of the run chooses. */
const SECTIONS = {
  Fisika: "FIS",
  Kimia: "KIM",
  Biologi: "BIO",
  Ekonomi: "EKO",
};

/** A subject a candidate of the run chooses. */
type Subject = keyof typeof SECTIONS;

/**
 * Takes the candidate of `accessCode`, who chose `subjects` and answers
 * nothing, through every part they are presented: the practice, the
 * compulsory subjects with their surveys, and then the subjects chosen, in
 * the order of the test, each known by its first question, and none other.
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
  // the 98 questions before it, and the second from the first's 25.
  for (const subject of subjects) {
    await expectPlace(page, before + 1, before + CHOSEN);
    await expect
      .poll(() => questionShown(page))
      .toBe(`${SECTIONS[subject]}-01`);
    before += CHOSEN;
    await endPartOrTest(page);
  }
  await expectPage(page, "Done. All your answers are saved.");
}

test("a candidate of TKA practises, takes the compulsory subjects and their surveys, ends, and reads the result once released, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "tka",
    test: "TKA SMA/MA and SMK/MAK",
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
      [BUDI, ["Fisika", "Kimia"]],
      [CITRA, ["Biologi", "Ekonomi"]],
    ];
    for (const [candidate, chosen] of choices) {
      await giveNeeded(administrator, id, candidate, { parts: chosen });
    }
    for (const [candidate, chosen] of choices) {
      const page = candidate === BUDI ? budi : await newPage(browser);
      await takeChosen(page, codeOf(candidate), chosen);
    }
  });

  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await detailsRun(runs, ani, [ANI.name]);

  await practiceRuns(runs, ani, "ABCDE");

  // Bahasa Indonesia, 1 point, its survey, Bahasa Inggris, its survey, and
  // Matematika, each numbered on from the questions before it; the
  // examination names no subject Ani chose.
  await takeParts(ani, [
    [30, true],
    [5, true],
    [30, false],
    [5, false],
    [25, false],
  ]);

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOnceScored(administrator, id, 3);
  await runs.run("result after release", async () => {
    // programmes/coverage#Ability read on its scale
    await expectResult(ani, codeOf(ANI), "235.55 on a scale from 200 to 800");
  });
  // An ability counts every question the attempt was given: Ani opened the
  // first of each subject alone, and answered that of Bahasa Indonesia, whose
  // others count as not correct. Of discrimination 1 and difficulties from -2
  // to 2, one right of 30 is -2.6445, none of 30 is -2.9272, and none of 25,
  // as Matematika and each subject chosen have, is -2.7667, placed at a mean
  // of 500 and a deviation of 100. All are Kurang, in Indonesian as in
  // English.
  await runs.run("score on the scale", async () => {
    const indonesian = await newPage(browser, { locale: "id-ID" });
    await indonesian.goto("/candidate/");
    await indonesian.getByRole("textbox").fill(codeOf(ANI));
    for (const [page, oneRight, none, noneOfMathematics] of [
      [
        ani,
        "235.55 on a scale from 200 to 800",
        "207.28 on a scale from 200 to 800",
        "223.33 on a scale from 200 to 800",
      ],
      [
        indonesian,
        "235,55 pada skala 200 sampai 800",
        "207,28 pada skala 200 sampai 800",
        "223,33 pada skala 200 sampai 800",
      ],
    ] as const) {
      await expect(page.locator(".total .score")).toHaveText(oneRight);
      await expect(page.locator(".values dd")).toHaveText([
        "Kurang",
        none,
        "Kurang",
        noneOfMathematics,
        "Kurang",
      ]);
    }
  });
  // Budi answered nothing. A score and a category of each subject taken, and
  // none of the other 18 or of the whole test.
  await scoresReadRun(
    runs,
    "all scores read",
    { page: budi, code: codeOf(BUDI) },
    (
      [
        [
          "Bahasa Indonesia Wajib dan Literasi Membaca",
          "207.28 on a scale from 200 to 800",
        ],
        ["Bahasa Inggris Wajib", "207.28 on a scale from 200 to 800"],
        [
          "Matematika Wajib dan Numerasi Dasar",
          "223.33 on a scale from 200 to 800",
        ],
        ["Fisika", "223.33 on a scale from 200 to 800"],
        ["Kimia", "223.33 on a scale from 200 to 800"],
      ] as const
    ).flatMap(([subject, score]) => [
      [estimate(subject), score] as const,
      [estimate(`Kategori ${subject}`), "Kurang"] as const,
    ]),
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report verified by code", "report looked up by number"],
  );
  await printedReportsRun(runs, administrator, id, [
    ANI.name,
    BUDI.name,
    CITRA.name,
  ]);
  await deliveryRuns(runs, administrator, id, [
    "report of the examination",
    "items shared with another examination",
  ]);
});

takenByEachHand({ programme: "tka", test: "TKA SMA/MA and SMK/MAK" });
