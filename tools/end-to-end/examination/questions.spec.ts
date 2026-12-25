import { expect, type Page, test } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";
import { createAdministrator } from "@provatia/platform-testing/platform";
import {
  recordApiRequests,
  undescribedRequests,
} from "@provatia/platform-testing/screen-check";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { ENGLISH as ITEM_BANK } from "@provatia/staff-interface/strings/item-bank";
import { ENGLISH as QUESTION } from "@provatia/staff-interface/strings/question";

import { enterCode, expectPage, expectResult } from "../steps/candidate.ts";
import { newPage, TIME_ZONE } from "../steps/simulation.ts";
import {
  closeExamination,
  createExamination,
  giveAccessNeeds,
  importCandidates,
  joinStaff,
  markListed,
  publish,
  releaseOthers,
  scoreInPoints,
} from "../steps/staff.ts";
import { questionsOf, writeQuestion, type Written } from "./questions.ts";
import { SUBJECTS } from "./subjects.ts";

test.use({ timezoneId: TIME_ZONE });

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
  return `<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><activate-at-initialization-set><glossary-on-screen/><keyword-translation/></activate-at-initialization-set><keyword-translation xml:lang="${language}"/></access-for-all-pnp>`;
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
  await picker
    .getByRole("button", { name: assembly.addShown(count), exact: true })
    .press("Enter");
  await page
    .getByRole("button", { name: assembly.submitNew, exact: true })
    .press("Enter");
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
    await expect(async () => {
      const visible = await Promise.all(
        places.map((place) => place.first().isVisible()),
      );
      found = visible.indexOf(true);
      expect(found, `question ${String(number)}`).toBeGreaterThanOrEqual(0);
    }).toPass({ timeout: 30_000 });
    const asked = questions[found];
    if (asked === undefined) {
      throw new Error(`question ${String(number)} is none of those written`);
    }
    await test.step(`answer: ${asked.kind}`, async () => {
      await expect(places[found]?.first() ?? page.locator("body")).toHaveCSS(
        "direction",
        direction,
      );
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
    const emailAddress = `author.${mark}@example.org`;
    await joinStaff(page, {
      link: createAdministrator(emailAddress, "Dewi Lestari"),
      emailAddress,
    });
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
      timeZone: TIME_ZONE,
      isAutomatic: true,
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
      `${String(points)}( of ${String(points)})?`,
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
    await page.getByRole("link", { name: examination, exact: true }).click();
    await page
      .getByRole("button", {
        name: EXAMINATIONS.results.startRescoring,
        exact: true,
      })
      .press("Enter");
    await expect(async () => {
      await expectResult(
        candidate,
        code,
        `${String(points - 1)}( of ${String(points)})?`,
      );
    }).toPass({ timeout: 60_000 });
    expect(requests).not.toEqual([]);
    expect(undescribedRequests(requests)).toEqual([]);
  });
}
