import { expect, type Page, test } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import { createAdministrator } from "@provatia/platform-testing/platform";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as EXAMINATIONS } from "@provatia/staff-interface/strings/examinations";
import { ENGLISH as ITEM_BANK } from "@provatia/staff-interface/strings/item-bank";
import { ENGLISH as NEW_TEST } from "@provatia/staff-interface/strings/new-test";
import { ENGLISH as QUESTION } from "@provatia/staff-interface/strings/question";

import {
  endPart,
  estimate,
  expectSaved,
  newPage,
  open,
} from "../steps/simulation.ts";
import { enterCode, expectPage, expectResult } from "../steps/candidate.ts";
import { field, fillEach, writeQuestion } from "./questions.ts";
import {
  readReferenceTest,
  readScript,
  type ReferencePart,
  type ReferenceQuestion,
  type ReferenceTest,
  type Script,
} from "./reference-simulation.ts";
import {
  closeExamination,
  createExamination,
  importCandidates,
  joinStaff,
  publish,
  releaseOnceScored,
} from "../steps/staff.ts";

const PROGRAMME = "utbk-snbt";

/** The template of that testing programme. */
const TEMPLATE = "university-entry-reasoning-and-literacy";

/** The seconds a candidate may have used of a time limit when it is read. */
const MAX_USED_SECONDS = 60;

/** The questions to write for a test, each of which gives a point. */
interface Short {
  readonly parts: readonly ReferencePart[];
  /** The points of the questions that give more, by their identifiers. */
  readonly points: ReadonlyMap<string, number>;
}

/**
 * `test` with the questions that `answers` answers alone, and in each section
 * one more, which gives the points of all the others: the template asks for
 * the points of the whole section. The parts for practice, whose questions
 * have no right answer, are left out, as the template leaves them out.
 */
function shortened(
  { parts, questions }: ReferenceTest,
  { answers }: Script,
): Short {
  const points = new Map<string, number>();
  const counted = parts.filter(({ sections }) =>
    sections.some((section) =>
      section.questions.some((each) => questions[each]?.right.length !== 0),
    ),
  );
  const short = counted.map((part) => ({
    ...part,
    sections: part.sections.map((section) => {
      const answered = section.questions.filter((each) => answers.has(each));
      const more = section.questions.find(
        (each) => !answers.has(each) && questions[each]?.kind === "one_answer",
      );
      if (more === undefined) {
        throw new Error(`the script answers all of ${section.identifier}`);
      }
      points.set(more, section.questions.length - answered.length);
      return { ...section, questions: [...answered, more] };
    }),
  }));
  return { parts: short, points };
}

/** Writes the answers of `question` on the page of a new question. */
async function writeAnswers(
  page: Page,
  { kind, entries, columns, right }: ReferenceQuestion,
): Promise<void> {
  const texts = Object.values(entries);
  switch (kind) {
    case "one_answer":
      await fillEach(page, QUESTION.option, texts, QUESTION.add);
      await field(
        page,
        QUESTION.isRight(Object.keys(entries).indexOf(right[0] ?? "") + 1),
      ).check();
      break;
    case "statements":
      await page
        .locator("summary", { hasText: QUESTION.columns })
        .press("Enter");
      await fillEach(page, QUESTION.column, Object.values(columns));
      await fillEach(page, QUESTION.statement, texts, QUESTION.addStatement);
      for (const pair of right) {
        const [statement = "", column = ""] = pair.split(" ");
        const number = Object.keys(entries).indexOf(statement) + 1;
        await page
          .getByRole("radiogroup", {
            name: QUESTION.judged(number),
            exact: true,
          })
          .getByRole("radio", { name: columns[column] ?? "", exact: true })
          .check();
      }
      break;
    case "typed":
      await field(page, QUESTION.accepted(1)).fill(right[0] ?? "");
  }
}

/** Gives the answer of `values` to `question` on its screen. */
async function answer(
  page: Page,
  { kind, entries, columns }: ReferenceQuestion,
  values: readonly string[],
): Promise<void> {
  for (const value of values) {
    switch (kind) {
      case "one_answer":
        await page
          .getByRole("radio", { name: entries[value] ?? "", exact: true })
          .press(" ");
        break;
      case "statements": {
        const [statement = "", column = ""] = value.split(" ");
        await page
          .getByRole("radiogroup", {
            name: entries[statement] ?? "",
            exact: true,
          })
          .getByRole("radio", { name: columns[column] ?? "", exact: true })
          .press("Enter");
        break;
      }
      case "typed":
        await page.getByRole("textbox").fill(value);
    }
  }
  await expectSaved(page);
}

/**
 * Makes the test `title` from the template, each of its sections filled with
 * the questions of its topic.
 */
async function fillTemplate(
  page: Page,
  title: string,
  parts: readonly ReferencePart[],
  topicOf: (section: string) => string,
): Promise<void> {
  const { section: words, template } = NEW_TEST;
  const heading = page.getByRole("heading", { level: 1 });
  await page.goto(`/item-bank/templates/${TEMPLATE}`);
  await page.getByRole("textbox", { name: template.title }).fill(title);
  for (const section of parts.flatMap(({ sections }) => sections)) {
    await page.getByRole("link", { name: section.title }).click();
    await expect(heading).toHaveText(words.title(section.title));
    await page
      .getByLabel(WORDS.content.topic, { exact: true })
      .selectOption(topicOf(section.identifier));
    // What was found before stays until the questions of the topic are read.
    await expect(
      page
        .getByRole("list", { name: WORDS.content.found })
        .getByRole("listitem"),
    ).toHaveCount(section.questions.length);
    await page
      .getByRole("button", {
        name: ITEM_BANK.assembly.addShown(section.questions.length),
        exact: true,
      })
      .click();
    await expect(page.getByText(words.whole, { exact: true })).toBeVisible();
    await page.getByRole("link", { name: words.done, exact: true }).click();
  }
  await expect(page.getByText(template.whole)).toBeVisible();
  await page
    .getByRole("button", { name: template.create, exact: true })
    .click();
  await expect(heading).toHaveText(title);
}

/** Expects the player to count down the times of `units`, and no other. */
async function expectTimes(
  page: Page,
  units: readonly { readonly title: string; readonly seconds: number }[],
): Promise<void> {
  const timed = units.filter(({ seconds }) => seconds > 0);
  await expect(async () => {
    const shown = await page.locator("provatia-timers").evaluate((element) =>
      (
        element as unknown as {
          readonly timers: readonly { title: string; seconds: number }[];
        }
      ).timers.map(({ title, seconds }) => ({ title, seconds })),
    );
    expect(shown.map(({ title }) => title).toSorted()).toEqual(
      timed.map(({ title }) => title).toSorted(),
    );
    for (const { title, seconds } of timed) {
      const left = shown.find((each) => each.title === title)?.seconds ?? 0;
      expect(left).toBeLessThanOrEqual(seconds);
      expect(left).toBeGreaterThan(seconds - MAX_USED_SECONDS);
    }
  }).toPass({ timeout: 30_000 });
}

/** Opens the examination with the access code `code`, and starts. */
async function start(page: Page, code: string): Promise<void> {
  await enterCode(page, code);
  await page.getByRole("button", { name: "Start" }).click();
}

/** programmes/coverage#Same answers as the imported package */
test("UTBK SNBT is written in the editor, put into its template, taken, and scored as the imported package scores the same answers", async ({
  browser,
}) => {
  const mark = crypto.randomUUID().slice(0, 8);
  const page = await newPage(browser);
  const reference = await readReferenceTest(page, PROGRAMME);
  const script = readScript(PROGRAMME, "scores.json", reference);
  const { parts, points } = shortened(reference, script);
  const title = `Tryout ${mark}`;
  const topicOf = (section: string) => `${section} ${mark}`;
  const asked = (identifier: string) => {
    const question = reference.questions[identifier];
    if (question === undefined) {
      throw new Error(`the package holds no question ${identifier}`);
    }
    return question;
  };

  await joinStaff(
    page,
    createAdministrator(`author.${mark}@example.org`, "Rina Halim"),
  );
  for (const { identifier, questions } of parts.flatMap(
    ({ sections }) => sections,
  )) {
    for (const name of questions) {
      const question = asked(name);
      await test.step(`write: ${name}`, () =>
        writeQuestion(
          page,
          { language: "id", topic: topicOf(identifier) },
          {
            kind: question.kind,
            text: question.text,
            write: async () => {
              await writeAnswers(page, question);
              const more = points.get(name);
              if (more !== undefined) {
                await field(page, QUESTION.points).fill(String(more));
              }
            },
          },
        ));
    }
  }
  await test.step("fill the template", () =>
    fillTemplate(page, title, parts, topicOf));

  const ani = { name: "Ani Wulandari", reference: `${mark}-1` };
  const budi = { name: "Budi Santoso", reference: `${mark}-2` };
  await importCandidates(page, [ani, budi], mark);
  const id = await createExamination(page, {
    title: `Examination ${mark}`,
    test: title,
    group: mark,
    admitsByCode: true,
    markers: 1,
  });
  const codes = await publish(page, 2);
  const code = codes.get(ani.reference) ?? "";

  const candidate = await newPage(browser);
  await start(candidate, code);
  // The player numbers the questions on from one part to the next.
  let before = 0;
  for (const [index, part] of parts.entries()) {
    await test.step(`take: ${part.title}`, async () => {
      const names = part.sections.flatMap(({ questions }) => questions);
      await expect(
        candidate.getByText(asked(names[0] ?? "").text),
      ).toBeVisible();
      await expectTimes(candidate, [part, ...part.sections.slice(0, 1)]);
      for (const [place, name] of names.entries()) {
        const values = script.answers.get(name);
        if (values === undefined) {
          continue;
        }
        if (place > 0) {
          await open(candidate, before + place + 1, before + names.length);
        }
        await answer(candidate, asked(name), values);
      }
      await (index + 1 < parts.length
        ? endPart(candidate)
        : endTest(candidate));
      before += names.length;
    });
  }
  await expectPage(candidate, "Done. All your answers are saved.");

  // Another answers nothing: a score of a subtest is one among all candidates.
  const other = await newPage(browser);
  await start(other, codes.get(budi.reference) ?? "");
  for (const index of parts.keys()) {
    await (index + 1 < parts.length ? endPart(other) : endTest(other));
  }
  await expectPage(other, "Done. All your answers are saved.");

  await closeExamination(page, id);
  await releaseOnceScored(page, id, 2);

  // Staff read the points that the script states.
  const { results } = EXAMINATIONS;
  const { SCORE: total, ...subtests } = script.scores;
  const sections = parts.flatMap((part) => part.sections);
  /** The points of the subtest `name`, whose sections are named after it. */
  const greatest = (name = "") =>
    sections
      .filter(({ identifier }) => identifier.startsWith(name))
      .flatMap(({ questions }) => questions)
      .reduce((sum, each) => sum + (points.get(each) ?? 1), 0);
  await page.goto(`/examinations/${id}/results`);
  await page.getByRole("link", { name: ani.name }).click();
  const rowOf = (name: string, score: string) =>
    page
      .getByRole("list", { name: results.otherScores })
      .getByRole("listitem")
      .filter({ hasText: new RegExp(`^${name}${score}$`) });
  await expect(
    rowOf(results.total, results.scoreOf(String(total), String(greatest()))),
  ).toBeVisible();
  for (const [outcome, score] of Object.entries(subtests)) {
    const only = sections.find(({ identifier }) => identifier === outcome);
    await expect(
      rowOf(
        only?.title ?? outcome,
        results.scoreOf(String(score), String(greatest(outcome))),
      ),
    ).toBeVisible();
  }

  // Of two candidates, the one with points stands a deviation above the mean.
  const score = "600 among 2 candidates";
  await expectResult(candidate, code, score);
  const [first, ...others] = parts.map((part) => estimate(part.title));
  await expect(candidate.locator(".total .label")).toHaveText(first ?? "");
  await expect(candidate.locator(".values dt")).toHaveText(others);
  await expect(candidate.locator(".values dd")).toHaveText(
    others.map(() => score),
  );
});
