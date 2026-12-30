import { expect } from "@playwright/test";
import { checkAnswers } from "@provatia/player-testing/end-test";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import { touch } from "../../steps/hands.ts";
import { closeExamination, releaseOthers } from "../../steps/staff.ts";
import {
  answer,
  endControl,
  endPartOrTest,
  expectPlace,
  newPage,
  open,
  option,
  place,
  publishExamination,
} from "../../steps/simulation.ts";
import { kindsOfPackage, take } from "../../steps/take.ts";
import { rankOutcomes } from "../../steps/written-simulations.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  answeredCountRun,
  detailsRun,
  deviceCheckRun,
  expectOptions,
  timeLeftRun,
  volumeRun,
} from "../steps/question-screen.ts";
import { resultLaterRun } from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };
const BUDI = { name: "Budi Santoso", reference: `${MARK}-2` };
const CITRA = { name: "Citra Lestari", reference: `${MARK}-3` };
const DODI = { name: "Dodi Pratama", reference: `${MARK}-4` };

const SIMULATION = { programme: "eps-topik", test: "EPS-TOPIK" };

/** The questions of Reading and of Listening, in one list. */
const QUESTIONS = 40;

test("a candidate of EPS-TOPIK checks the sound, moves through Reading and Listening in one list, starts a recording that plays twice, ends once the least time has passed, and reads the score, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { codeOf } = await publishExamination(browser, {
    ...SIMULATION,
    candidates: [ANI],
    mark: MARK,
    deviceCheck: "sound",
    atCompletion: true,
  });
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await deviceCheckRun(runs, ani, false);
  await detailsRun(runs, ani, [ANI.name, ANI.reference]);

  // The least time has not passed.
  await expectPlace(ani, 1, QUESTIONS);
  await checkAnswers(ani);
  await runs.run("least time before the end", async () => {
    await endControl(ani).click();
    await expect(
      ani.getByText(/^You can end the test in \d+ seconds?, not before\./),
    ).toBeVisible();
  });
  await ani.getByRole("button", { name: "Back to the questions" }).click();

  // Reading, of whose questions the first is answered wrongly.
  await timeLeftRun(runs, ani);
  await runs.run("four options", async () => {
    await expectOptions(ani, "ABCD");
  });
  await answer(ani, "B");
  await answeredCountRun(runs, ani);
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
  await runs.run("hangul in its font", async () => {
    await open(ani, 8, QUESTIONS);
    const sentence = ani.locator('provatia-item p[lang="ko"]').first();
    await expect(sentence).toHaveText("이것은 제 책입니다.");
    await expect(sentence).toHaveCSS(
      "font-family",
      /Apple SD Gothic Neo|Noto Sans (CJK )?KR|Malgun Gothic/,
    );
  });

  // Listening: one press starts both plays of a recording of 6 seconds.
  await open(ani, 23, QUESTIONS);
  await volumeRun(runs, ani);
  await runs.run("recording plays twice once started", async () => {
    const play = ani.getByRole("button", { name: "Play" });
    await play.click();
    await expect(ani.getByText(/Plays\s*1\s*\/\s*2/)).toBeVisible();
    await expect(ani.getByText(/Plays\s*2\s*\/\s*2/)).toBeVisible({
      timeout: 20_000,
    });
    await expect(play).toHaveAttribute("aria-disabled", "true", {
      timeout: 20_000,
    });
  });
  await runs.run("answer changed", async () => {
    await open(ani, 1, QUESTIONS);
    await expect(option(ani, "B")).toBeChecked();
    await answer(ani, "A");
  });

  await checkAnswers(ani);
  await runs.run("confirmation before end", async () => {
    await expect(ani.getByText("39 questions not answered")).toBeVisible();
    await expect(endControl(ani)).toBeVisible();
  });
  await ani.getByRole("button", { name: "Back to the questions" }).click();
  await endPartOrTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");
  await runs.run("score at end", async () => {
    await expect(ani.locator(".score")).toHaveText(/^\s*2\.5\s+of 100\s*$/);
  });
});

test("candidates of EPS-TOPIK, one of them on a tablet by touch, read their results once released, and those equal at the last place are within the cut, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    ...SIMULATION,
    candidates: [BUDI, CITRA, DODI],
    mark: `${MARK}b`,
    rank: {
      outcomes: rankOutcomes("eps-topik"),
      isRead: false,
      cut: {
        places: 1,
        multiple: 1.1,
        label: "1.1 times the recruitment quota, HRD Korea",
      },
    },
  });

  // Citra answers one question; Budi and Dodi two, both rightly.
  const citraTakesIt = runs.run("taken by touch on a tablet", async () => {
    const tablet = await newPage(browser, {
      hasTouch: true,
      isMobile: true,
      viewport: { width: 810, height: 1080 },
    });
    const kinds = kindsOfPackage("eps-topik");
    const answered = await take(
      tablet,
      await touch(tablet),
      codeOf(CITRA),
      kinds,
    );
    expect([...answered].sort()).toEqual([...kinds].sort());
  });
  const answersTwo = async (candidate: typeof BUDI) => {
    const page = await newPage(browser);
    await enterCode(page, codeOf(candidate));
    await page.getByRole("button", { name: "Start" }).click();
    await answer(page, "A");
    await open(page, 2, QUESTIONS);
    await answer(page, "B");
    await endPartOrTest(page);
    await expectPage(page, "Done. All your answers are saved.");
    return page;
  };
  const [budi] = await Promise.all([answersTwo(BUDI), answersTwo(DODI)]);
  await citraTakesIt;

  await closeExamination(administrator, id);
  await resultLaterRun(runs, budi, codeOf(BUDI));
  await runs.run("result after release", async () => {
    await releaseOthers(administrator, id, 3);
    await expectResult(budi, codeOf(BUDI), "5 of 100");
  });
  await administrator.goto(`/examinations/${id}/results`);
  await runs.run("rank of entries", async () => {
    await expect(administrator.getByText(/\brank 1 of 3\b/)).toHaveCount(2);
    await expect(administrator.getByText(/\brank 3 of 3\b/)).toHaveCount(1);
  });
  await runs.run("cut with a tie at it", async () => {
    await expect(
      administrator.getByText(
        /\brank 1 of 3, within the cut, which holds 2 entries/,
      ),
    ).toHaveCount(2);
    await expect(
      administrator.getByText(
        /\brank 3 of 3, outside the cut, which holds 2 entries/,
      ),
    ).toHaveCount(1);
  });
});

takenByEachHand({ programme: "eps-topik", test: "EPS-TOPIK" });
