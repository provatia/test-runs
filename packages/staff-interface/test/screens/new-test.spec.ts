import { expect } from "@playwright/test";
import type { Test } from "@provatia/platform-client";
import { reach } from "@provatia/platform-testing/screen-check";
import { asStaff } from "@provatia/platform-testing/staff-session";

import {
  handsOn,
  LANGUAGES,
  type PageOf,
  templateTexts,
  administratorTest as test,
  uniqueMark,
  writeQuestion,
} from "./support.ts";

/** A template of one section, of 30 questions, with a cohort score. */
const TEMPLATE = "upper-secondary-physics";

/** What finds it alone, in the language of the interface. */
const SOUGHT = { en: "physics", id: "Fisika" };

/** Its name. */
const NAME = {
  en: "Upper secondary school: physics",
  id: "Kemampuan akademik SMA dan SMK: Fisika",
};

for (const { language, browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/tests#Questions pasted for a section */
    test("a template is found, filled with a search and pasted questions, and left, and its test is created once and put in an examination, with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(240_000);
      const { assembly, examinations, itemBank, newTest, question } = strings;
      const { template: words, section: ofSection } = newTest;
      const mark = uniqueMark();
      const title = `${mark} Practice`;
      for (let number = 1; number < 30; number += 1) {
        await writeQuestion(`${mark} Energy ${String(number)}`);
      }
      const { heading, main, press, follow, type, check, expectSaid } = handsOn(
        page,
        strings,
        await templateTexts(TEMPLATE),
      );

      await page.goto("/item-bank/new-test");
      await expect(heading).toHaveText(itemBank.newTest);
      await follow(newTest.ways.fromTemplate);
      await expect(heading).toHaveText(newTest.templates.title);
      await type(newTest.templates.find, SOUGHT[language]);
      await expect(main).toContainText(newTest.templates.found(1));
      await check();
      await follow(NAME[language]);
      await expect(heading).toHaveText(NAME[language]);

      // Creating it leads to what is missing: the title first.
      await press(words.create);
      const name = page.getByRole("textbox", { name: words.title });
      await expect(name).toBeFocused();
      await expect(main).toContainText(words.lacks.everything());
      await check();
      await page.keyboard.type(title);
      await follow(words.chooseFor("Fisika"));
      await expect(heading).toHaveText(ofSection.title("Fisika"));
      await type(strings.content.titleContains, mark);
      await press(assembly.addShown(29));
      await expect(main).toContainText(words.points(29, 30));
      await expect(main).toContainText(words.lacks.points(1));
      await check();

      // The last question is pasted, and the page leads back to the section.
      await follow(ofSection.paste);
      await expect(heading).toHaveText(question.paste.title);
      await type(
        question.paste.field,
        [`1. ${mark} Heat`, "A. Mars", "B. Venus", "Answer: A"].join("\n"),
      );
      await press(question.paste.save(1));
      await expect(main).toContainText(ofSection.pasted(1, "Fisika"));
      await check();
      // The way back above the title has the same name as the button.
      const back = main.getByRole("link", { name: ofSection.title("Fisika") });
      await reach(page, back.last());
      await page.keyboard.press("Enter");
      await expect(main).toContainText(words.points(30, 30));
      await expect(main).toContainText(ofSection.whole);
      await check();

      // It is there when the browser opens the page anew.
      await page.reload();
      await expect(main).toContainText(words.points(30, 30));
      await follow(ofSection.done);
      await expect(name).toHaveValue(title);
      await expect(main).toContainText(words.whole);
      await check();
      await press(words.create);
      await page.keyboard.press("Enter");
      await expectSaid(words.created);
      await expect(heading).toHaveText(title);
      const { data: made } = await asStaff<PageOf<Test>>(
        "GET",
        `/v1/tests?title=${mark}`,
      );
      expect(made).toMatchObject([{ title, template: TEMPLATE }]);
      // Whoever finds that it lacks a later choice is sent to exchange it here.
      await expect(
        main.getByRole("link", { name: strings.exchange.offer }),
      ).toBeVisible();

      // An examination of it has the cohort score without a word of it.
      await follow(itemBank.useInExamination);
      await expect(heading).toHaveText(examinations.create);
      await press(examinations.whom);
      await press(examinations.later);
      await press(examinations.submitCreate);
      await expect(main).toContainText(examinations.stages.draft);
      await page.goto(`${page.url()}/cohort-scores`);
      const { cohort } = strings.results;
      await expect(
        page.getByRole("table", { name: cohort.scores }).getByRole("row"),
      ).toContainText([cohort.mean, /500.*100$/]);
    });
  });
}
