/** Exchanging the questions of an imported test. */
import { expect } from "@playwright/test";
import type { Test } from "@provatia/platform-client";
import {
  asStaff,
  importPackage,
} from "@provatia/platform-testing/staff-session";

import {
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  packageFile,
  administratorTest as test,
  testTitled,
} from "./support.ts";

/** A question of `points` points that `title` names. */
function question(title: string, points: number): object {
  return {
    kind: "one_answer",
    title,
    language: "en",
    text: "<p>Mars</p>",
    points,
    options: [
      { id: "A", text: "Mars" },
      { id: "B", text: "Moons" },
    ],
    right: "A",
  };
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /**
     * platform/staff-interface/tests#Question exchanged by keyboard
     * platform/staff-interface/tests#Corrected question of an imported test
     */
    test("a question of an imported test is exchanged for one of the same points, and later for its corrected version, with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(180_000);
      const { assembly, exchange: words, used } = strings;
      const { content: contentWords } = strings;
      const mark = await importMarkedPackage();
      const title = `${mark} Mars examination`;
      const essay = `${mark} Red planet, essay`;
      const [same, other] = [`${mark} Same points`, `${mark} Other points`];
      const { id, version } = await asStaff<{ id: string; version: number }>(
        "POST",
        "/v1/questions",
        question(same, 5),
      );
      await asStaff("POST", "/v1/questions", question(other, 2));
      const imported = await testTitled(title);
      const { heading, main, press, follow, type, check, expectSaid } = handsOn(
        page,
        strings,
        ["Moons", "Written answers"],
      );
      const dialog = page.getByRole("dialog");
      const third = main.getByRole("listitem").nth(2);

      await page.goto(`/item-bank/${imported.id}`);
      await expect(main.getByRole("link", { name: essay })).toBeVisible();
      await check();
      await follow(words.offer);
      await expect(heading).toHaveText(words.offer);
      await expect(main).toContainText(words.purpose(2));
      await expect(third).toContainText(essay);
      await expect(third).toContainText(words.points(5));
      await check();

      await press(assembly.submitRevision(2));
      await expect(main).toContainText(words.none);
      await press(words.exchangeTitle(essay));
      await expect(dialog).toContainText(words.points(5));
      await type(contentWords.titleContains, mark);
      await expect(
        dialog.getByRole("listitem").filter({ hasText: other }),
      ).toContainText(`${words.points(2)} \u00b7 ${words.mustGive(5)}`);
      await expect(
        dialog.getByRole("button", { name: words.useTitle(other) }),
      ).toHaveCount(0);
      await check();
      await press(words.useTitle(same));
      await expectSaid(words.takesPlace(same, essay));
      await expect(dialog).toHaveCount(0);
      await expect(
        third.getByRole("button", { name: words.exchangeTitle(same) }),
      ).toBeFocused();
      await expect(third).toContainText(words.inPlaceOf(essay));
      await check();
      await press(assembly.submitRevision(2));
      await expectSaid(words.saved(2));
      await expect(heading).toHaveText(title);
      await expect(main).toContainText(contentWords.versionNumber(2));
      const questions = main.locator(".staff-outline li");
      await expect(questions.nth(2)).toHaveText(same);
      await expect(questions).toHaveCount(4);

      await asStaff("POST", `/v1/questions/${id}/versions`, {
        ...question(same, 5),
        right: "B",
        version,
      });
      await page.goto(`/item-bank/${id}`);
      await expect(main).toContainText(used.reached);
      await follow(used.of(used.changeTest, title));
      await expect(heading).toHaveText(words.offer);
      await press(words.exchangeTitle(same));
      await expect(dialog).toContainText(words.hasLater(2, 1));
      await check();
      await press(words.useVersion(2));
      await expect(third).toContainText(words.laterVersion(2, 1));
      await press(assembly.submitRevision(3));
      await expect(heading).toHaveText(title);
      const saved = await asStaff<Test>("GET", `/v1/tests/${imported.id}`);
      expect(saved.version).toBe(3);
      await page.goto(`/item-bank/${id}`);
      await expect(main).toContainText(used.holds("2"));
    });

    test("the page of a test that uses a file of its package says why its questions cannot be exchanged", async ({
      page,
    }) => {
      const { exchange: words } = strings;
      const { content } = await importPackage(
        new Uint8Array(packageFile("adaptive").buffer),
      );
      const adaptive = content.find(({ kind }) => kind === "test");
      const { main, check } = handsOn(page, strings, ["Planets"]);
      await page.goto(`/item-bank/${adaptive?.id ?? ""}`);
      await expect(main).toContainText(
        strings.problems.questions_not_exchangeable,
      );
      await expect(main.getByRole("link", { name: words.offer })).toHaveCount(
        0,
      );
      await check();
    });
  });
}
