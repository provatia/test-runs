import { expect, type Page, test } from "@playwright/test";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { createAdministrator } from "@provatia/platform-testing/platform";
import { ENGLISH as PLAYER } from "@provatia/player-components/locales";
import {
  recordApiRequests,
  undescribedRequests,
} from "@provatia/platform-testing/screen-check";
import { endTest } from "@provatia/player-testing/end-test";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { ENGLISH as ITEM_BANK } from "@provatia/staff-interface/strings/item-bank";
import { ENGLISH as QUESTION } from "@provatia/staff-interface/strings/question";

import { enterCode, expectPage, expectResult } from "../steps/candidate.ts";
import { newPage } from "../steps/simulation.ts";
import {
  closeExamination,
  createExamination,
  giveAccessNeeds,
  importCandidates,
  joinStaff,
  markListed,
  press,
  publish,
  releaseOthers,
  scoreInPoints,
} from "../steps/staff.ts";
import {
  field,
  questionsOf,
  writeQuestion,
  type Written,
} from "./questions.ts";
import { SUBJECTS } from "./subjects.ts";

test.afterEach(async ({ browser }) => {
  // What is shown of a failure is then of the test that failed.
  await Promise.all(browser.contexts().map((context) => context.close()));
});

/** The kind whose right answer is corrected, in each language another. */
const CORRECTED: Readonly<Record<string, Written["kind"]>> = {
  en: "one_answer",
  id: "typed",
  ja: "gaps",
  ko: "several_answers",
  ar: "words",
};

/** The PNP document of who asks for words explained, and in `language`. */
function needsOf(language: string): string {
  return pnpDocument(
    `<activate-at-initialization-set><glossary-on-screen/><keyword-translation/></activate-at-initialization-set><keyword-translation xml:lang="${language}"/>`,
  );
}

/** Puts the `count` questions of `topic` in a new test called `title`. */
async function assembleTest(
  page: Page,
  { topic, title }: { readonly topic: string; readonly title: string },
  count: number,
): Promise<void> {
  const { assembly } = ITEM_BANK;
  await page.goto("/item-bank/assembly");
  await page.getByRole("textbox", { name: assembly.title }).fill(title);
  await scoreInPoints(page);
  const picker = page.getByRole("group", {
    name: assembly.pickerTitle(assembly.thisTest),
  });
  await picker
    .getByLabel(WORDS.content.topic, { exact: true })
    .selectOption(topic);
  await press(picker, assembly.addShown(count));
  await press(page, assembly.submitNew);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
}

/**
 * Answers each of `questions` rightly in the order the test asks them, and
 * returns the numbers of those that a person marks.
 */
async function answerAll(
  page: Page,
  questions: readonly Written[],
  language: string,
): Promise<readonly number[]> {
  const marked: number[] = [];
  const count = questions.length;
  const direction = language === "ar" ? "rtl" : "ltr";
  for (let number = 1; number <= count; number += 1) {
    await expect(
      page.getByText(`${String(number)} of ${String(count)}`, { exact: true }),
    ).toBeVisible();
    const places = questions.map(
      ({ shown, text }) => shown?.(page) ?? page.getByText(text),
    );
    let found = -1;
    await expect
      .poll(
        async () => {
          const visible = await Promise.all(
            places.map((place) => place.first().isVisible()),
          );
          found = visible.indexOf(true);
          return found;
        },
        { message: `question ${String(number)} is one of those written` },
      )
      .not.toBe(-1);
    const [asked, place] = [questions[found], places[found]];
    if (asked === undefined || place === undefined) {
      throw new Error(`question ${String(number)} is none of those written`);
    }
    await test.step(`answer: ${asked.kind}`, async () => {
      await expect(place.first()).toHaveCSS("direction", direction);
      await asked.answer(page);
      await expect(page.getByText("Saved", { exact: true })).toBeVisible();
    });
    if (asked.isMarked === true) {
      marked.push(number);
    }
    if (number < count) {
      await page.locator('[part="next"]').click();
    }
  }
  return marked;
}

/**
 * Questions that are typed, each with what three candidates type: the first
 * two the right answer written otherwise than its author did, and the third a
 * wrong one that is close to it. Before it, each types what the page `refuses`.
 */
const TYPED_ALIKE: readonly {
  readonly text: string;
  readonly label: string;
  readonly accepted: string;
  readonly refuses?: string;
  readonly typed: readonly [string, string, string];
}[] = [
  {
    text: "Tulis lima di bawah nol.",
    label: QUESTION.typedNumber,
    accepted: "-5",
    typed: ["\u22125", "\u2013 5", "5"],
  },
  {
    text: "Tulis dua setengah di bawah nol.",
    label: QUESTION.typedNumber,
    accepted: "-2.5",
    refuses: "- 2,5 cm",
    typed: ["- 2,5", "\u2212\u00a02,5", "2,5"],
  },
  {
    text: "Apa ibu kota Prancis?",
    label: QUESTION.typedText,
    accepted: "Paris",
    typed: ["Paris.", "PARIS", "Paris,"],
  },
  {
    text: "Serangga apa yang berasal dari ulat?",
    label: QUESTION.typedText,
    accepted: "kupu-kupu",
    typed: ["kupu\u2013kupu", "kupu\u2011kupu", "kupu - kupu"],
  },
  {
    text: "Hari apa sesudah Kamis?",
    label: QUESTION.typedText,
    accepted: "Jum'at",
    typed: ["Jum`at", "Jum\u02bcat", "Jumat"],
  },
];

test.describe.configure({ mode: "parallel" });

test("an answer typed with another dash, a space after its sign, a backtick, or a full stop has its points, one that reads otherwise has none, and one that is no number is not saved", async ({
  browser,
}) => {
  const mark = crypto.randomUUID().slice(0, 8);
  const topic = `Typed ${mark}`;
  const title = `Typed alike ${mark}`;
  const group = `Class typed ${mark}`;
  const candidates = ["Eka Putri", "Rizky Pratama", "Siti Rahma"].map(
    (name, index) => ({ name, reference: `${mark}-${String(index + 1)}` }),
  );
  const questionsFor = (candidate: number): readonly Written[] =>
    TYPED_ALIKE.map(({ text, label, accepted, refuses, typed }) => ({
      text,
      kind: "typed",
      points: 1,
      write: async (page) => {
        await field(page, label).check();
        await field(page, QUESTION.accepted(1)).fill(accepted);
      },
      answer: async (page) => {
        const box = page.getByRole("textbox");
        if (refuses !== undefined) {
          await box.fill(refuses);
          await expect(
            page.getByText(PLAYER.strings.answer.notNumber).first(),
          ).toBeVisible();
        }
        await box.fill(typed[candidate] ?? accepted);
      },
    }));

  const page = await newPage(browser);
  await joinStaff(
    page,
    createAdministrator(`author.${mark}@example.org`, "Dewi Lestari"),
  );
  for (const question of questionsFor(0)) {
    await writeQuestion(page, { language: "id", topic }, question);
  }
  await assembleTest(page, { topic, title }, TYPED_ALIKE.length);
  await importCandidates(page, candidates, group);
  const id = await createExamination(page, {
    title: `Examination typed ${mark}`,
    test: title,
    group,
    admitsByCode: true,
    markers: 1,
  });
  const codes = await publish(page, candidates.length);

  const taken: [candidate: Page, code: string, score: string][] = [];
  for (const [index, { reference }] of candidates.entries()) {
    const candidate = await newPage(browser);
    const code = codes.get(reference) ?? "";
    await enterCode(candidate, code);
    await candidate.getByRole("button", { name: "Start" }).click();
    await answerAll(candidate, questionsFor(index), "id");
    await endTest(candidate);
    await expectPage(candidate, "Done. All your answers are saved.");
    const count = String(TYPED_ALIKE.length);
    taken.push([candidate, code, `${index < 2 ? count : "0"} of ${count}`]);
  }

  await closeExamination(page, id);
  await releaseOthers(page, id, candidates.length);
  for (const [candidate, code, score] of taken) {
    await expectResult(candidate, code, score);
  }
});

for (const subject of SUBJECTS) {
  const { language } = subject;

  test(`one question of each kind is written in the language ${language}, answered rightly for every point, marked, and rescored once a right answer is corrected`, async ({
    browser,
  }) => {
    const mark = crypto.randomUUID().slice(0, 8);
    const topic = `Mars ${language} ${mark}`;
    const title = `Planets ${language} ${mark}`;
    const examination = `Examination ${language} ${mark}`;
    const group = `Class ${language} ${mark}`;
    const eka = { name: "Eka Putri", reference: `${mark}-1` };
    const questions = questionsOf(subject);
    const points = questions.reduce((sum, each) => sum + each.points, 0);

    const page = await newPage(browser);
    const requests = recordApiRequests(page);
    await joinStaff(
      page,
      createAdministrator(`author.${mark}@example.org`, "Dewi Lestari"),
    );
    let corrected = "";
    for (const question of questions) {
      await test.step(`write: ${question.kind}`, () =>
        writeQuestion(page, { language, topic }, question));
      if (question.kind === CORRECTED[language]) {
        await page.waitForURL(/\/item-bank\/itm_\w+$/);
        corrected = new URL(page.url()).pathname;
      }
    }

    await assembleTest(page, { topic, title }, questions.length);
    await importCandidates(page, [eka], group);
    await giveAccessNeeds(page, eka, needsOf(subject.essay.translatedInto));
    const id = await createExamination(page, {
      title: examination,
      test: title,
      group,
      admitsByCode: true,
      markers: 1,
    });
    const code = (await publish(page, 1)).get(eka.reference) ?? "";

    const candidate = await newPage(browser);
    await enterCode(candidate, code);
    await candidate.getByRole("button", { name: "Start" }).click();
    const marked = await answerAll(candidate, questions, language);
    await endTest(candidate);
    await expectPage(candidate, "Done. All your answers are saved.");

    const toMark = marked.map(EXAMINATIONS.marking.question);
    await page.goto(`/examinations/${id}/marking`);
    // The page reads the answers again until they have arrived.
    await expect(
      page.getByRole("button", {
        name: EXAMINATIONS.marking.ofItem(
          EXAMINATIONS.marking.takes.mark,
          toMark.at(-1) ?? "",
        ),
        exact: true,
      }),
    ).toBeVisible();
    await markListed(page, toMark, 1);
    await closeExamination(page, id);
    await releaseOthers(page, id, 1);
    await expectResult(
      candidate,
      code,
      `${String(points)} of ${String(points)}`,
    );

    const question = questions.find(({ kind }) => kind === CORRECTED[language]);
    await page.goto(corrected);
    await page
      .getByRole("link", { name: ITEM_BANK.contentPage.change, exact: true })
      .press("Enter");
    const save = page.getByRole("button", {
      name: QUESTION.saveChange,
      exact: true,
    });
    await expect(save).toBeVisible();
    await question?.correct?.(page);
    await save.press("Enter");
    await page
      .getByRole("link", {
        name: ITEM_BANK.used.of(ITEM_BANK.used.rescore, ""),
      })
      .press("Enter");
    await page.getByRole("button", { name: /^Rescore with “/ }).press("Enter");
    const why = page.getByRole("dialog");
    await why
      .getByRole("textbox", { name: EXAMINATIONS.results.reason, exact: true })
      .fill("The key was wrong.");
    await press(why, EXAMINATIONS.results.rescore);
    await expect(async () => {
      await expectResult(
        candidate,
        code,
        `${String(points - 1)} of ${String(points)}`,
      );
    }).toPass({ timeout: 60_000 });
    expect(requests).not.toEqual([]);
    expect(undescribedRequests(requests)).toEqual([]);
  });
}
