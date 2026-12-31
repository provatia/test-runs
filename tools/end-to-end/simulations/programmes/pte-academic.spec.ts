import { type APIRequestContext, expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";

import { enterCode, expectPage, expectResult } from "../../steps/candidate.ts";
import {
  closeExamination,
  openMarking,
  releaseOthers,
  signInStaff,
} from "../../steps/staff.ts";
import {
  answer,
  endPart,
  estimate,
  expectPlace,
  expectSaved,
  newPage,
  option,
  publishExamination,
  question,
  through,
} from "../../steps/simulation.ts";
import { takenByEachHand } from "../steps/each-hand.ts";
import {
  deviceCheckRun,
  playsOnceRun,
  silenceRun,
  timeLeftRun,
  volumeRun,
  wordCountRun,
  writingBoxRun,
} from "../steps/question-screen.ts";
import { reportRuns, resultLaterRun, scoresReadRun } from "../steps/results.ts";
import { test } from "../steps/runs.ts";

/** What sets this run's names apart from those of another. */
const MARK = crypto.randomUUID().slice(0, 8);

const ANI = { name: "Ani Wulandari", reference: `${MARK}-1` };

/** The item whose response the program leaves to a marker, question 8. */
const LEFT = "REPEAT_SENTENCE-02";

/** The item that the program gives points for its sounds, and none for its content. */
const WITHOUT_CONTENT = "REPEAT_SENTENCE-03";

/** The words missing from the text that three kinds of question ask for. */
const MISSING_WORDS = ["borrow", "lively", "built", "while"];

/**
 * What stands above a question that takes a point back for each `wrong` choice,
 * which Pearson's own screens do not say.
 */
const takesBack = (wrong: string) =>
  `In the real test and here, each ${wrong} takes one point back from this question. The question never gives less than 0.`;

/** Such a choice among several options. */
const WRONG_OPTION = "wrong option you choose";

/**
 * Answers the spoken question shown, whose recording plays first: the
 * microphone then opens for its 15 seconds, which the screen counts, and
 * closes at their end.
 */
async function speak(page: Page): Promise<void> {
  const phase = (name: string) =>
    page.locator(`provatia-recording-interaction [data-phase="${name}"]`);
  await expect(phase("listening")).toBeVisible();
  await expect(phase("recording")).toContainText("15 seconds", {
    timeout: 20_000,
  });
  await expect(phase("recorded")).toBeVisible({ timeout: 30_000 });
  await expectSaved(page);
}

/** A response as whoever marks it takes it. */
interface Taken {
  readonly id: string;
  readonly responses: {
    readonly RESPONSE?: {
      readonly base?: {
        readonly file?: { readonly id: string; readonly mime: string };
      } | null;
    };
  };
  readonly outcomes: readonly {
    readonly identifier: string;
    readonly maximum: number;
  }[];
}

/**
 * Marks as a program of the organisation does, whose `request` holds nothing
 * but its platform credential, what the examination `id` has to mark once
 * its `count` responses are there: each trait at its most, but 0 for the
 * content of `WITHOUT_CONTENT` beside points for its other traits, and not the
 * response to `LEFT`. It returns the media type and the size of the one
 * recording it downloads.
 */
async function markByProgram(
  request: APIRequestContext,
  id: string,
  count: number,
): Promise<{ readonly mime: string; readonly bytes: number }[]> {
  const examination = `/v1/examinations/${id}`;
  let items: readonly { readonly item: string }[] = [];
  await expect(async () => {
    const progress = await request.get(`${examination}/marking-progress`);
    expect(progress.status()).toBe(200);
    ({ items } = (await progress.json()) as { items: typeof items });
    expect(items).toHaveLength(count);
  }).toPass({ timeout: 60_000 });
  const recordings: { mime: string; bytes: number }[] = [];
  for (const { item } of items.filter((each) => each.item !== LEFT)) {
    const next = await request.post(
      `${examination}/items/${item}/next-response`,
    );
    expect(next.status(), item).toBe(201);
    const { id: response, responses, outcomes } = (await next.json()) as Taken;
    const file = responses.RESPONSE?.base?.file;
    if (file !== undefined) {
      const recording = await request.get(
        `/v1/responses/${response}/files/${file.id}`,
      );
      expect(recording.status(), item).toBe(200);
      recordings.push({
        mime: file.mime,
        bytes: (await recording.body()).length,
      });
    }
    const values = Object.fromEntries(
      outcomes.map(({ identifier, maximum }) => [
        identifier,
        item === WITHOUT_CONTENT && identifier === "CONTENT" ? 0 : maximum,
      ]),
    );
    const marked = await request.post(`/v1/responses/${response}/marks`, {
      data: { values },
    });
    expect(marked.ok(), `${item}: ${await marked.text()}`).toBe(true);
  }
  return recordings;
}

test("a candidate of PTE Academic checks their microphone, speaks, writes, reads, and listens, a program of the organisation and a marker mark the answers trait by trait, and the candidate reads the scores once they are released, as the journey sheet says", async ({
  browser,
  runs,
  playwright,
  baseURL,
}) => {
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme: "pte-academic",
    test: "PTE Academic",
    candidates: [ANI],
    mark: MARK,
    deviceCheck: "sound_and_microphone",
    scoreReports: true,
    markers: 1,
  });
  const ani = await newPage(browser);
  await enterCode(ani, codeOf(ANI));
  await deviceCheckRun(runs, ani);
  await ani.getByRole("button", { name: "Start" }).click();

  // The personal introduction, a part of its own, and then Speaking: two
  // sentences to repeat, each recorded, and the rest left unanswered.
  await expect(ani.locator("provatia-player #item-label")).toHaveText(
    "Perkenalan diri",
  );
  await endPart(ani);
  await expectPlace(ani, 1, 35);
  await through(ani, question(ani, 7));
  await runs.run("spoken answer recorded", () => speak(ani));
  await through(ani, question(ani, 8));
  await speak(ani);
  await through(ani, question(ani, 33));
  await wordCountRun(runs, ani);
  await writingBoxRun(runs, ani);
  await endPart(ani);

  // Reading, 12 marks: the four words of a text, both right statements, two
  // paragraphs in their order, four words moved, and one right option.
  await timeLeftRun(runs, ani);
  await runs.run("kinds of question read", async () => {
    const lists = ani.getByRole("combobox");
    await expect(lists).toHaveCount(4);
    for (const [index, word] of MISSING_WORDS.entries()) {
      await lists.nth(index).selectOption(word);
      await expectSaved(ani);
    }
    await through(ani, question(ani, 41));
    // programmes/coverage#Points taken back within a question
    await expect(ani.getByText(takesBack(WRONG_OPTION))).toBeVisible();
    for (const statement of ["Pernyataan B", "Pernyataan D"]) {
      await ani.getByRole("checkbox", { name: statement }).click();
    }
    await expect(ani.getByRole("checkbox", { checked: true })).toHaveCount(2);
    await expectSaved(ani);
    await through(ani, question(ani, 43));
    const paragraphs = ani.locator("provatia-order-interaction");
    await expect(paragraphs.getByRole("listitem")).toHaveCount(5);
    for (const start of ["In 1998", "They had no money"]) {
      await paragraphs.getByRole("button", { name: `Add ${start}` }).click();
    }
    await expectSaved(ani);
    await through(ani, question(ani, 45));
    const bank = ani.locator("provatia-gap-match-interaction");
    const words = bank.getByRole("group", { name: "Choices" });
    await expect(words.getByRole("button")).toHaveCount(7);
    // A gap is a control in the text, not a button element as the words are.
    const gaps = bank.locator('[role="button"]');
    await expect(gaps).toHaveCount(4);
    for (const [index, word] of MISSING_WORDS.entries()) {
      await words.getByRole("button", { name: word }).click();
      await gaps.nth(index).click();
      await expect(gaps.nth(index)).toHaveText(word);
      await expectSaved(ani);
    }
    await through(ani, question(ani, 49));
    await expect(option(ani, "E")).toBeVisible();
    await answer(ani, "A");
  });
  await endPart(ani);

  // Listening, 9.125 marks: one right statement, the four words of a text, one
  // wrong word marked, and five of the eight words of a sentence of 5 marks.
  await volumeRun(runs, ani);
  await through(ani, question(ani, 52));
  await expect(
    ani.getByRole("checkbox", { name: "Pernyataan E" }),
  ).toBeVisible();
  await silenceRun(runs, ani, 7);
  await playsOnceRun(runs, ani);
  await runs.run("kinds of question heard", async () => {
    await expect(ani.getByText(takesBack(WRONG_OPTION))).toBeVisible();
    await ani.getByRole("checkbox", { name: "Pernyataan A" }).click();
    await expectSaved(ani);
    await through(ani, question(ani, 54));
    await expect(ani.getByRole("textbox")).toHaveCount(4);
    for (const [index, word] of MISSING_WORDS.entries()) {
      await ani
        .getByRole("textbox", { name: `Answer ${String(index + 1)} of 4` })
        .fill(word);
      await expectSaved(ani);
    }
    await through(ani, question(ani, 61));
    await expect(
      ani.getByText(
        takesBack("word you mark that is the same in the recording"),
      ),
    ).toBeVisible();
    await ani.getByRole("checkbox", { name: "night" }).click();
    await expectSaved(ani);
    await through(ani, question(ani, 63));
    await ani.getByRole("textbox").fill("Volunteers mend the damaged books");
    await expectSaved(ani);
  });
  await endTest(ani);
  await expectPage(ani, "Done. All your answers are saved.");

  // What Ani reached of the spoken and the written answers awaits a mark:
  // the 32 questions of Speaking, a summary of a text, and that of a
  // recording. One is left to a marker.
  const [marker] = await signInStaff(
    administrator,
    ["marker"] as const,
    () => newPage(browser),
    MARK,
  );
  await runs.run("program marks traits", async () => {
    const issued = await administrator.request.post(
      "/v1/platform-credentials",
      {
        headers: { Origin: new URL(administrator.url()).origin },
        data: { name: `Marking program ${MARK}`, scopes: ["marks:write"] },
      },
    );
    expect(issued.status()).toBe(201);
    const { secret } = (await issued.json()) as { secret: string };
    const request = await playwright.request.newContext({
      ...(baseURL === undefined ? {} : { baseURL }),
      extraHTTPHeaders: { Authorization: `Bearer ${secret}` },
    });
    const recordings = await markByProgram(request, id, 34);
    await request.dispose();
    expect(recordings).toHaveLength(1);
    expect(recordings[0]?.mime).toMatch(/^audio\//);
    expect(recordings[0]?.bytes).toBeGreaterThan(1_000);
  });
  await runs.run("marker marks traits", async () => {
    await openMarking(marker, `PTE Academic, ${MARK}`, 1);
    const { marking } = EXAMINATIONS;
    await expectPage(marker, marking.question(8));
    await expect(
      marker.getByText(
        "Jawaban yang mendapat 0 untuk CONTENT tidak mendapat nilai dari aspek lain.",
      ),
    ).toBeVisible();
    await expect(marker.getByText(marking.keysOn)).toBeVisible();
    for (const [trait, mark] of [
      ["CONTENT", 3],
      ["PRONUNCIATION", 4],
      ["ORAL_FLUENCY", 4],
    ] as const) {
      await expect(marker.getByRole("group", { name: trait })).toBeVisible();
      await marker.keyboard.press(String(mark));
      await marker.keyboard.press("Enter");
    }
    await marker.keyboard.press("Enter");
    await expect(marker.locator(".staff-toast")).toContainText(
      marking.recorded("3 + 4 + 4"),
    );
  });

  await closeExamination(administrator, id);
  await resultLaterRun(runs, ani, codeOf(ANI));
  await releaseOthers(administrator, id, 1);
  await runs.run("result after release", async () => {
    await expectResult(ani, codeOf(ANI), "60 on a scale from 10 to 90");
  });
  // One point lost anywhere lowers one of the scores. Speaking's 125.69 marks:
  // 12 of the texts read aloud, 17.69 of the sentences, the marker's 11 of 13
  // points 1.69 of them and the one without content none, 40 of the images, 16
  // of the lectures, 24 of the discussions, and 16 of the situations.
  // Writing's 24.125: 9 of the summary of a text, 12 of that of a recording,
  // and 3.125 of the sentence typed. Listening's 83.82: the 17.69, the 16, the
  // 24, 5 of the short questions, the 12, and its own 9.125. Reading's 22: the
  // 9, its own 12, and the wrong word. Overall, 172.82: the 1.54 for the sounds
  // of the sentence without content would make it 61 of 90.
  await scoresReadRun(
    runs,
    "all scores read",
    { page: ani, code: codeOf(ANI) },
    [
      [estimate("Overall"), "60 on a scale from 10 to 90"],
      [estimate("Listening"), "66 on a scale from 10 to 90"],
      [estimate("Reading"), "32 on a scale from 10 to 90"],
      [estimate("Speaking"), "89 on a scale from 10 to 90"],
      [estimate("Writing"), "40 on a scale from 10 to 90"],
    ],
  );
  await reportRuns(
    runs,
    browser,
    { page: ani, code: codeOf(ANI), candidate: ANI.name },
    ["report downloaded", "report verified by code"],
  );
});

takenByEachHand({
  programme: "pte-academic",
  test: "PTE Academic",
  deviceCheck: "sound_and_microphone",
});
