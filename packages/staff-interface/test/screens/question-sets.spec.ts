import { expect } from "@playwright/test";
import { asStaff } from "@provatia/platform-testing/staff-session";

import {
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  administratorTest as test,
} from "./support.ts";

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a question set is made, held by two tests, and changed with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(180_000);
      const { assembly, itemBank, questionSet: words, used } = strings;
      const mark = await importMarkedPackage();
      const title = `${mark} Ratios`;
      const { heading, main, press, follow, type, check, expectSaid } = handsOn(
        page,
        strings,
        ["Mars", "\u201cMars\u201d"],
      );
      const open = async (label: string) => {
        await page.locator("summary", { hasText: label }).first().focus();
        await page.keyboard.press("Enter");
      };
      await page.goto("/item-bank");
      await press(strings.more);
      await follow(words.make);
      await expect(heading).toHaveText(words.make);
      await check();

      // The item bank of the run holds more than a keyboard passes by soon.
      await type(strings.content.titleContains, mark);
      await expect(main.getByText(assembly.addShown(4))).toBeVisible();
      // An empty set is refused at its title and at its questions.
      await press(words.save);
      await expect(
        page.getByRole("textbox", { name: words.title }),
      ).toBeFocused();
      await expect(main).toContainText(words.rules.items);
      await check();
      await type(words.title, title);
      await press(assembly.addShown(4));
      await open(assembly.itemSettings);
      await page.getByRole("checkbox", { name: assembly.shuffle }).focus();
      await page.keyboard.press("Space");
      await type(assembly.select, "2");
      await page.getByRole("textbox", { name: assembly.instructions }).focus();
      await page.keyboard.type("Mars");
      await check();
      await press(words.save);
      await expectSaid(words.saved);
      await expect(heading).toHaveText(title);
      await expect(main).toContainText(words.someShuffled(2, 4));
      await expect(main).toContainText(used.nowhere);
      await check();

      // The first test begins with the set, and the second is given it.
      const [first, second] = [`${mark} First`, `${mark} Second`];
      await follow(itemBank.putInNewTest(1));
      await type(assembly.title, first);
      // Two items of the package state no maximum, which 100 needs.
      const points = page.getByRole("radio", {
        name: assembly.scoreScales.points.label,
      });
      await open(assembly.testSettings);
      await points.press(" ");
      await expect(main).toContainText(assembly.summary(1, 4));
      await check();
      await press(assembly.submitNew);
      await expect(heading).toHaveText(first);

      await page.goto("/item-bank/assembly");
      await type(assembly.title, second);
      await open(assembly.testSettings);
      await points.press(" ");
      // The questions offered for the empty section stand before the button,
      // and those of the whole run are more than a keyboard passes by soon.
      await type(strings.content.titleContains, mark);
      await expect(main.getByText(assembly.addShown(4))).toBeVisible();
      await press(words.add);
      const sets = page.getByRole("group", { name: words.found });
      await sets
        .getByRole("searchbox", { name: strings.content.titleContains })
        .fill(title);
      await press(assembly.addItem(title));
      await expect(main).toContainText(
        [assembly.said.givenSome("2", 4), assembly.said.shuffled].join(", "),
      );
      await check();
      await press(assembly.submitNew);
      await expect(heading).toHaveText(second);
      await expect(main.getByRole("link", { name: title })).toBeVisible();

      await main.getByRole("link", { name: title }).first().click();
      await expect(heading).toHaveText(title);
      const holders = main.getByRole("list", { name: used.heading });
      await expect(holders.getByRole("link", { name: first })).toBeVisible();
      await expect(holders.getByRole("link", { name: second })).toBeVisible();

      // A correction leaves both tests with the version they hold.
      await follow(assembly.revise);
      await expect(heading).toHaveText(assembly.reviseTitle(title));
      await expect(
        page.getByRole("textbox", { name: words.title }),
      ).toHaveValue(title);
      await press(assembly.removeItem(`${mark} Larger moon`));
      await check();
      await press(assembly.submitRevision(2));
      await expect(heading).toHaveText(title);
      await expect(main).toContainText(words.someShuffled(2, 3));
      await expect(main).toContainText(used.reached);
      await expect(holders).toContainText(used.keeps("1"));
      await check();
      const { data } = await asStaff<{
        data: { title: string; referenced_versions: number[] }[];
      }>("GET", `/v1/content/${page.url().split("/").at(-1) ?? ""}/references`);
      expect(
        data.map((test) => [test.title, test.referenced_versions]).sort(),
      ).toEqual([
        [first, [1]],
        [second, [1]],
      ]);
    });
  });
}
