import { expect, type Page, type Request } from "@playwright/test";
import { enter } from "@provatia/platform-testing/candidates";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../src/locales/item-bank/english.ts";
import type { AllStrings } from "../strings.ts";
import {
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  publishedExamination,
  sitExamination,
  administratorTest as test,
  uniqueMark,
  untilCompleted,
  writeQuestion,
} from "./support.ts";

/** The titles of the items of a section, in the order shown. */
function titles(page: Page, section: string) {
  return page
    .getByRole("list", { name: ITEM_BANK.assembly.itemsOf(section) })
    .locator(".staff-entry-name p");
}

/** The items a section is offered, as they are found. */
function offered(page: Page, section: string) {
  return page
    .getByRole("group", { name: ITEM_BANK.assembly.pickerTitle(section) })
    .getByRole("listitem");
}

/** What the only section of an assembly is called. */
const ONLY = ITEM_BANK.assembly.thisTest;

/** Finds what is titled `title` for the only section of an assembly. */
async function findItems(page: Page, title: string, count = 4): Promise<void> {
  await page
    .getByRole("searchbox", { name: ENGLISH.content.titleContains })
    .fill(title);
  await expect(offered(page, ONLY)).toHaveCount(count);
}

/** Opens the row `label` of an assembly, the first of several called so. */
async function openRow(page: Page, label: string): Promise<void> {
  const row = page.locator("details", {
    has: page.locator("summary", { hasText: label }),
  });
  if ((await row.first().getAttribute("open")) === null) {
    await row.first().locator("summary").first().press("Enter");
  }
}

/** Closes the row whose name begins with `label`. */
async function closeRow(page: Page, label: string): Promise<void> {
  const row = page.locator("details[open]", {
    has: page.locator("summary", { hasText: label }),
  });
  await row.locator("summary").first().press("Enter");
  await expect(row).toHaveCount(0);
}

/**
 * Has the score of the test be its points: two items of the examination
 * package state no maximum, which a score out of 100 needs.
 */
async function scoreInPoints(
  page: Page,
  words: AllStrings["assembly"] = ITEM_BANK.assembly,
): Promise<void> {
  await openRow(page, words.testSettings);
  await page
    .getByRole("radio", { name: words.scoreScales.points.label })
    .press(" ");
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a test is assembled, previewed, and changed with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(180_000);
      const words = strings.assembly;
      const mark = await importMarkedPackage();
      const [essay, larger, moons] = [
        `${mark} Red planet, essay`,
        `${mark} Larger moon`,
        `${mark} Moons of Mars`,
      ];
      const title = `${mark} Planets`;
      const { heading, main, press, follow, open, type, check, expectSaid } =
        handsOn(page, strings, ["Why is Mars red?"]);
      await page.goto("/item-bank");
      await follow(strings.itemBank.newTest);
      await expect(heading).toHaveText(strings.itemBank.newTest);
      await check();
      await follow(strings.newTest.ways.fromScratch);
      await expect(heading).toHaveText(words.assemble);

      await press(words.submitNew);
      const name = page.getByRole("textbox", { name: words.title });
      await expect(name).toBeFocused();
      await expect(page.locator(".provatia-field-error")).toHaveText([
        words.rules.settings["/title"],
      ]);
      await expect(page.getByRole("alert")).toHaveText([
        words.rules.settings["/title"],
        words.rules.items,
        strings.problems.invalid_request,
      ]);
      await check();
      await page.keyboard.type(title);

      // A section without an item offers those of the item bank at once.
      await type(strings.content.titleContains, mark);
      await expect(main.getByText(words.addShown(4))).toBeVisible();
      const { previewTitle } = strings.itemBank;
      await press(previewTitle(essay));
      const preview = page.getByRole("dialog", { name: previewTitle(essay) });
      await expect(
        preview.getByRole("heading", { name: previewTitle(essay) }),
      ).toBeFocused();
      await expect(preview.getByText("Why is Mars red?")).toBeVisible();
      await check();
      const ended = page.waitForResponse((response) =>
        /\/v1\/previews\/prv_\w+\/end$/.test(response.url()),
      );
      await press(words.closePreview);
      expect((await ended).status()).toBe(204);
      await expect(
        page.getByRole("button", { name: previewTitle(essay) }),
      ).toBeFocused();
      await press(words.addShown(4));
      await expect(
        page.getByText(words.addedTogether(4), { exact: true }),
      ).toBeVisible();
      await check();
      await press(words.stopAddingTo(words.thisTest));

      const enter = async (label: string, text: string) => {
        await page.getByRole("textbox", { name: label, exact: true }).focus();
        await page.keyboard.type(text);
      };
      await scoreInPoints(page, words);
      await page
        .getByRole("radio", { name: words.navigations.linear.label })
        .check();
      await page
        .getByRole("radio", {
          name: words.explanationsWhen.after_each_item.label,
        })
        .check();
      await enter(words.leastTime, "0:10");
      await enter(words.instructions, "Mars");
      await check();
      await open(words.testSettings);
      const { said } = words;
      await expect(
        page.locator("summary", { hasText: words.testSettings }),
      ).toContainText(
        [
          said.navigations.linear.slice(1),
          said.scoreScales.points,
          said.scoresOf.total,
          said.explained,
        ].join(", "),
      );
      await open(words.itemSettings);
      await page
        .getByRole("combobox", { name: words.answering.triesAtEach })
        .selectOption("2");
      await page
        .getByRole("checkbox", { name: words.answering.needsAnswers })
        .check();
      await expect(
        page.locator("summary", { hasText: words.itemSettings }),
      ).toContainText([said.tries(2), said.complete].join(", "));
      await check();

      const [first, second] = [`${mark} Choices`, `${mark} Essays`];
      await press(words.addSection);
      const titled = page.getByRole("textbox", { name: words.sectionTitle });
      await expect(titled.last()).toBeFocused();
      await page.keyboard.type(second);
      await titled.first().focus();
      await page.keyboard.type(first);
      // The essay goes to the second section, and the focus with it.
      await press(words.moveItem(words.toSection, essay));
      const section = page.getByRole("combobox", { name: words.moveToSection });
      await expect(section).toBeFocused();
      await page.keyboard.type(second);
      await expect(section).toHaveValue("1");
      await check();
      await press(words.moveHere);
      await expect(
        page.getByRole("button", {
          name: words.moveItem(words.toSection, essay),
          exact: true,
        }),
      ).toBeFocused();
      await expect(
        page.getByText(words.movedToSection(essay, 1, second)),
      ).toBeAttached();
      await enter(words.sectionTimeLimit, "30");

      await press(words.stopAddingTo(second));
      await main
        .locator("summary", { hasText: words.sectionSettings })
        .last()
        .press("Enter");
      await page.getByRole("checkbox", { name: words.closesBefore }).check();
      await check();
      const orbits = `${mark} Orbits, uploaded`;
      await press(words.removeItem(orbits));
      // The focus goes to the button of the item that took its place.
      await expect(
        page.getByRole("button", { name: words.removeItem(larger) }),
      ).toBeFocused();
      // What is removed by mistake comes back where it was.
      await expectSaid(words.removed(orbits));
      await press(strings.undo);
      await expect(
        page.getByRole("button", { name: words.removeItem(orbits) }),
      ).toBeVisible();
      await press(words.removeItem(orbits));
      await press(strings.order.moveUp(moons));
      await expect(
        page.getByRole("button", { name: strings.order.moveUp(moons) }),
      ).toBeFocused();
      await press(strings.order.moveDown(first));

      await press(words.submitNew);
      await expect(heading).toHaveText(title);
      await expect(main.getByRole("link", { name: essay })).toBeVisible();
      await check();
      await follow(strings.itemBank.preview);
      await expect(heading).toHaveText(strings.itemBank.previewTitle(title));
      // The essay's section comes first, and its item is the test's first.
      await expect(page.getByText("Why is Mars red?")).toBeVisible();

      await follow(title);
      await follow(words.revise);
      await expect(heading).toHaveText(words.reviseTitle(title));
      await expect(
        page.getByRole("button", { name: words.removeItem(larger) }),
      ).toBeVisible();
      await check();
      await press(words.submitRevision(2));
      await expect(heading).toHaveText(title);
      await expect(main).toContainText(strings.content.versionNumber(2));
    });
  });
}

test("a refused item, selection, and time limit are shown where they are, and stay with the item as it moves", async ({
  page,
}) => {
  const words = ITEM_BANK.assembly;
  const mark = await importMarkedPackage();
  await page.goto("/item-bank/assembly");
  await page.getByRole("textbox", { name: words.title }).fill(mark);
  await page.getByRole("textbox", { name: words.timeLimit }).fill("0");
  await findItems(page, mark);
  await page.getByRole("button", { name: words.addShown(4) }).press("Enter");
  await scoreInPoints(page);
  const time = page.getByRole("textbox", { name: words.timeLimit });
  const select = page.getByRole("textbox", { name: words.select });
  const leastTime = page.getByRole("textbox", { name: words.leastTime });
  await leastTime.fill("0");
  await openRow(page, words.itemSettings);
  await select.fill("5");
  await closeRow(page, words.testSettings);
  await closeRow(page, words.itemSettings);
  const save = page.getByRole("button", { name: words.submitNew });
  const errors = page.locator(".provatia-field-error");
  await save.press("Enter");
  await expect(errors).toHaveText([
    words.rules.settings["/time_limit_seconds"],
    words.rules.select,
    words.rules.settings["/least_time_seconds"],
  ]);
  await expect(time).toBeFocused();

  // A row that was closed over its refusal opens again, and the focus goes to
  // the field, in a section's row as in that of the test.
  await time.fill("90");
  await closeRow(page, words.itemSettings);
  await save.press("Enter");
  await expect(select).toBeFocused();
  await select.fill("2");
  await closeRow(page, words.testSettings);
  await save.press("Enter");
  await expect(leastTime).toBeFocused();
  await expect(errors).toHaveText([
    words.rules.settings["/least_time_seconds"],
  ]);
  await leastTime.fill("");
  const gone = `${mark} Larger moon`;
  const { data } = await asStaff<{ data: { id: string }[] }>(
    "GET",
    `/v1/content?kind=item&title=${encodeURIComponent(gone)}`,
  );
  // The item leaves the item bank while the author assembles the test: the
  // imported test that pins it is deleted first.
  const tests = await asStaff<{ data: { id: string }[] }>(
    "GET",
    `/v1/content?kind=test&title=${mark}`,
  );
  for (const { id } of [...tests.data, ...data]) {
    await asStaff("DELETE", `/v1/content/${id}`);
  }
  await save.press("Enter");
  const version = page.getByRole("combobox", { name: words.versionOf(gone) });
  await expect(page.locator(".provatia-field-error")).toHaveText([
    words.rules.item,
  ]);
  await expect(version).toBeFocused();
  await expect(version).toHaveAttribute("aria-invalid", "true");
  // The settings opened for the selection stay open once it is accepted.
  await expect(page.getByRole("textbox", { name: words.select })).toBeVisible();
  await page
    .getByRole("button", { name: ENGLISH.order.moveUp(gone) })
    .press("Enter");
  await expect(version).toHaveAttribute("aria-invalid", "true");
  await page
    .getByRole("button", { name: words.removeItem(gone) })
    .press("Enter");
  await save.press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(mark);
});

test("a section that closes the one before begins a test part of its own, and is timed to the second", async ({
  page,
}) => {
  const words = ITEM_BANK.assembly;
  const mark = await importMarkedPackage();
  await page.goto("/item-bank/assembly");
  await page.getByRole("textbox", { name: words.title }).fill(`${mark} Tryout`);
  await page.getByRole("textbox", { name: words.timeLimit }).fill("100");
  await findItems(page, mark);
  await page.getByRole("button", { name: words.addShown(4) }).press("Enter");
  await scoreInPoints(page);
  await page.getByRole("button", { name: words.addSection }).press("Enter");
  const [first, second] = ["Penalaran Umum", "Penalaran Matematika"];
  const named = page.getByRole("textbox", { name: words.sectionTitle });
  await named.first().fill(first);
  await named.last().fill(second);
  const moved = `${mark} Moons of Mars`;
  await page
    .getByRole("button", { name: words.moveItem(words.toSection, moved) })
    .press("Enter");
  await page
    .getByRole("combobox", { name: words.moveToSection })
    .selectOption({ label: second });
  await page.getByRole("button", { name: words.moveHere }).press("Enter");
  await expect(titles(page, second)).toHaveText([moved]);

  const section = page.getByRole("region", { name: second });
  await section
    .locator("summary", { hasText: words.sectionSettings })
    .press("Enter");
  await section.getByRole("checkbox", { name: words.closesBefore }).check();
  await section
    .getByRole("textbox", { name: words.sectionTimeLimit })
    .fill("42:30");
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/v1/tests") &&
      response.request().method() === "POST",
  );
  await page.getByRole("button", { name: words.submitNew }).press("Enter");
  const { id } = (await (await created).json()) as { id: string };
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    `${mark} Tryout`,
  );
  const { assembly } = await asStaff<{
    assembly: {
      time_limit_seconds: number;
      parts: {
        sections: {
          title: string;
          time_limit_seconds?: number;
          items: unknown[];
        }[];
      }[];
    };
  }>("GET", `/v1/tests/${id}/assembly`);
  expect(assembly.time_limit_seconds).toBe(6000);
  expect(
    assembly.parts.map(({ sections }) =>
      sections.map((each) => [
        each.title,
        each.time_limit_seconds,
        each.items.length,
      ]),
    ),
  ).toEqual([[[first, undefined, 3]], [[second, 2550, 1]]]);
});

/** platform/staff-interface/tests#Identifiers of a revised test */
test("a section keeps the QTI identifier that the API gave it, and shows none", async ({
  page,
}) => {
  const words = ITEM_BANK.assembly;
  const mark = uniqueMark();
  const [held, added] = [`${mark} Ratios`, `${mark} Percentages`];
  for (const title of [held, added]) {
    await writeQuestion(title);
  }
  const { data } = await asStaff<{ data: { id: string }[] }>(
    "GET",
    `/v1/content?kind=item&title=${encodeURIComponent(held)}`,
  );
  const { id } = await asStaff<{ id: string }>("POST", "/v1/tests", {
    title: `${mark} Mathematics`,
    navigation_mode: "nonlinear",
    parts: [
      {
        title: "Mathematics",
        sections: [
          {
            title: "Algebra",
            qti_identifier: "ALG",
            items: data.map((item) => ({ item: item.id })),
          },
        ],
      },
    ],
  });
  await page.goto(`/item-bank/${id}/revision`);
  await page
    .getByRole("button", { name: words.addItemsTo("Algebra") })
    .press("Enter");
  await page
    .getByRole("searchbox", { name: ENGLISH.content.titleContains })
    .fill(added);
  await page.getByRole("button", { name: words.addItem(added) }).press("Enter");
  await expect(page.getByRole("main")).not.toContainText("ALG");
  await page
    .getByRole("button", { name: words.submitRevision(2) })
    .press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    `${mark} Mathematics`,
  );
  const { version, assembly } = await asStaff<{
    version: number;
    assembly: object;
  }>("GET", `/v1/tests/${id}/assembly`);
  expect(version).toBe(2);
  expect(assembly).toMatchObject({
    parts: [{ sections: [{ qti_identifier: "ALG", items: [{}, {}] }] }],
  });
});

/** platform/staff-interface/tests#Section scores chosen */
test("the scores of the sections are chosen with the total, and the choice stands on the next version", async ({
  page,
}) => {
  const words = ITEM_BANK.assembly;
  const mark = await importMarkedPackage();
  await page.goto("/item-bank/assembly");
  await page.getByRole("textbox", { name: words.title }).fill(`${mark} Shown`);
  await findItems(page, mark);
  await page.getByRole("button", { name: words.addShown(4) }).press("Enter");
  await scoreInPoints(page);
  const ofSections = page.getByRole("radio", { name: words.scoresOf.section });
  await ofSections.press(" ");
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/v1/tests") &&
      response.request().method() === "POST",
  );
  await page.getByRole("button", { name: words.submitNew }).press("Enter");
  const { id } = (await (await created).json()) as { id: string };
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    `${mark} Shown`,
  );
  const { assembly } = await asStaff<{ assembly: object }>(
    "GET",
    `/v1/tests/${id}/assembly`,
  );
  expect(assembly).toHaveProperty("scores_shown", {
    total_label: words.proposed.total,
    each: "section",
  });

  await page.goto(`/item-bank/${id}/revision`);
  await openRow(page, words.testSettings);
  await expect(ofSections).toBeChecked();
});

/** platform/staff-interface/tests#Pass mark of a school */
test("the score of a new test is out of 100, and a candidate with 27 of 35 right answers passes it at 75", async ({
  page,
  baseURL,
}) => {
  const words = ITEM_BANK.assembly;
  const mark = uniqueMark();
  for (let count = 0; count < 35; count += 1) {
    await writeQuestion(`${mark} Which planet is red?`);
  }
  // The title by which `publishedExamination` finds a test.
  const title = `${mark} Mars examination`;
  await page.goto("/item-bank/assembly");
  await page.getByRole("textbox", { name: words.title }).fill(title);
  await findItems(page, mark, 35);
  await page.getByRole("button", { name: words.addShown(35) }).press("Enter");
  await openRow(page, words.testSettings);
  await page.getByRole("textbox", { name: words.passScoreOutOf100 }).fill("75");
  await page.getByRole("button", { name: words.submitNew }).press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);

  const { id, codes } = await publishedExamination(mark, 1);
  const [code] = codes;
  const answers = Array.from({ length: 35 }, (_, index) => [
    `I${String(index + 1)}`,
    { base: { identifier: index < 27 ? "B" : "A" } },
  ]);
  await sitExamination(
    baseURL ?? "",
    id,
    code,
    Object.fromEntries(answers) as Record<string, object>,
  );
  await untilCompleted(id, 1);
  await asStaff("POST", `/v1/examinations/${id}/close`);
  await asStaff("POST", `/v1/examinations/${id}/release`);
  const token = await enter(baseURL ?? "", code?.access_code ?? "");
  const read = await page.request.get("/v1/entry/results", {
    headers: { authorization: `Bearer ${token}` },
  });
  expect(await read.json()).toMatchObject({
    results: [
      {
        outcomes: [
          {
            label: words.proposed.total,
            value: { base: { float: 77.14 } },
            maximum: 100,
          },
          { identifier: "PASS", value: { base: { boolean: true } } },
        ],
      },
    ],
  });
});

test("an imported question that states no maximum is refused at itself while the score is out of 100, and taken once it is the points", async ({
  page,
}) => {
  const words = ITEM_BANK.assembly;
  const mark = await importMarkedPackage();
  await page.goto("/item-bank/assembly");
  await page.getByRole("textbox", { name: words.title }).fill(mark);
  for (const item of ["Red planet, essay", "Moons of Mars"]) {
    await findItems(page, `${mark} ${item}`, 1);
    await page
      .getByRole("button", { name: words.addItem(`${mark} ${item}`) })
      .press("Enter");
  }
  const save = page.getByRole("button", { name: words.submitNew });
  await save.press("Enter");
  await expect(page.locator(".provatia-field-error")).toHaveText([
    words.rules.itemWithoutMaximum,
  ]);
  await expect(
    page.getByRole("combobox", {
      name: words.versionOf(`${mark} Moons of Mars`),
    }),
  ).toBeFocused();
  await scoreInPoints(page);
  await save.press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(mark);
});

/** platform/test-assembly#Least score of a section above the maximum */
test("the least score of a section is refused above its points at its field, and saved below them", async ({
  page,
}) => {
  const words = ITEM_BANK.assembly;
  const question = await writeQuestion();
  await page.goto("/item-bank/assembly");
  await page
    .getByRole("textbox", { name: words.title })
    .fill(`${question} Least`);
  await findItems(page, question, 1);
  await page
    .getByRole("button", { name: words.addItem(question) })
    .press("Enter");
  // A test of one section asks for the least score of the test alone.
  await page.getByRole("button", { name: words.addSection }).press("Enter");
  await page
    .getByRole("textbox", { name: words.sectionTitle })
    .first()
    .fill("Mars");
  await page
    .getByRole("button", {
      name: words.removeSectionNamed(words.sectionNumber(2)),
    })
    .press("Enter");
  await openRow(page, words.itemSettings);
  const least = page.getByRole("textbox", { name: words.sectionPassScore });
  await least.fill("2");
  const save = page.getByRole("button", { name: words.submitNew });
  await save.press("Enter");
  await expect(least).toBeFocused();
  await expect(page.locator(".provatia-field-error")).toHaveText([
    words.rules.sectionPassScore,
  ]);
  await least.fill("0.5");
  const created = page.waitForResponse(
    (response) =>
      response.url().endsWith("/v1/tests") &&
      response.request().method() === "POST" &&
      response.ok(),
  );
  await save.press("Enter");
  const { id } = (await (await created).json()) as { id: string };
  const { assembly } = await asStaff<{
    assembly: { parts: { sections: { pass_score?: number }[] }[] };
  }>("GET", `/v1/tests/${id}/assembly`);
  expect(assembly.parts[0]?.sections[0]?.pass_score).toBe(0.5);
});

test("an assembly not saved is there again when the author returns, and can be thrown away", async ({
  page,
}) => {
  const words = ITEM_BANK.assembly;
  await page.goto("/item-bank/assembly");
  const title = page.getByRole("textbox", { name: words.title });
  await title.fill("Planets, half done");
  await page.getByRole("button", { name: words.addSection }).press("Enter");
  await page.getByRole("link", { name: "Candidates" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Candidates",
  );
  await page.goBack();
  await expect(title).toHaveValue("Planets, half done");
  await expect(page.getByText(words.summary(2, 0))).toBeVisible();

  // The page goes, as when the browser is killed, and another is opened.
  const again = await page.context().newPage();
  await page.close();
  await again.goto("/item-bank/assembly");
  const kept = again.getByRole("textbox", { name: words.title });
  await expect(kept).toHaveValue("Planets, half done");
  await expect(again.getByText(words.summary(2, 0))).toBeVisible();
  await expect(again.getByText(ENGLISH.restored)).toBeVisible();
  await again.getByRole("button", { name: ENGLISH.startOver }).press("Enter");
  await expect(kept).toHaveValue("");
  await again.reload();
  await expect(kept).toHaveValue("");
  await expect(again.getByText(ENGLISH.restored)).toHaveCount(0);
});

test("items are ordered by pointer, and an imported test is not offered to be changed", async ({
  page,
}) => {
  const mark = await importMarkedPackage();
  await page.goto("/item-bank/assembly");
  await findItems(page, mark);
  for (const title of [`${mark} Moons of Mars`, `${mark} Larger moon`]) {
    await page
      .getByRole("button", { name: ITEM_BANK.assembly.addItem(title) })
      .click();
  }
  await page
    .getByRole("button", { name: `Move ${mark} Larger moon up` })
    .click();
  await expect(titles(page, ONLY)).toHaveText([
    `${mark} Larger moon`,
    `${mark} Moons of Mars`,
  ]);

  const answered = page.waitForResponse(/\/v1\/tests\/tst_\w+\/assembly$/);
  await page.goto("/item-bank");
  await page
    .getByRole("searchbox", { name: ENGLISH.content.titleContains })
    .fill(mark);
  await page.getByRole("link", { name: `${mark} Mars examination` }).click();
  expect((await answered).status()).toBe(409);
  await expect(
    page.getByRole("link", { name: ITEM_BANK.itemBank.preview }),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: ITEM_BANK.assembly.revise }),
  ).toHaveCount(0);
});

test("a test revised in its title alone keeps everything the API lets an assembly state", async ({
  page,
}) => {
  const mark = await importMarkedPackage();
  const { data } = await asStaff<{ data: { id: string }[] }>(
    "GET",
    `/v1/content?kind=item&title=${mark}%20Moons`,
  );
  const instructions = "<p>Read each question twice.</p>";
  const rules = {
    tries: 3,
    may_skip: false,
    may_be_incomplete: false,
    may_comment: true,
    may_read_again: false,
    may_read_explanations: false,
    may_read_solutions: false,
  };
  const { id } = await asStaff<{ id: string }>("POST", "/v1/tests", {
    title: `${mark} Planets`,
    navigation_mode: "linear",
    explanations_shown: "after_each_item",
    time_limit_seconds: 90,
    least_time_seconds: 30,
    instructions,
    pass_score: 1,
    pass_label: "Passed",
    scores_shown: {
      total_label: "Jumlah",
      each: "topic",
      without_topic_label: "Lainnya",
    },
    parts: [
      {
        title: "Natural satellites",
        rules,
        sections: [
          {
            title: "Moons",
            time_limit_seconds: 90,
            instructions,
            pass_score: 1,
            rules: { tries: 2 },
            items: data.map((item) => ({ item: item.id, version: 1 })),
            shuffle: true,
            select: 1,
          },
        ],
      },
    ],
  });
  const read = async () =>
    (await asStaff<{ assembly: object }>("GET", `/v1/tests/${id}/assembly`))
      .assembly;
  const before = await read();

  const words = ITEM_BANK.assembly;
  await page.goto(`/item-bank/${id}/revision`);
  await page
    .getByRole("textbox", { name: words.title, exact: true })
    .fill(`${mark} Planets again`);
  await page.getByRole("button", { name: words.submitRevision(2) }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    `${mark} Planets again`,
  );
  expect(await read()).toEqual({ ...before, title: `${mark} Planets again` });
});

test("the screen that revises an assembly makes the same requests for a test of 50 items as for one of 1", async ({
  page,
}) => {
  const items: string[] = [];
  let mark = "";
  while (items.length < 50) {
    mark = await importMarkedPackage();
    const { data } = await asStaff<{ data: { id: string }[] }>(
      "GET",
      `/v1/content?kind=item&title=${mark}`,
    );
    items.push(...data.map(({ id }) => id));
  }
  const requested: string[][] = [];
  for (const count of [1, 50]) {
    const { id } = await asStaff<{ id: string }>("POST", "/v1/tests", {
      title: `${mark} Planets, ${String(count)}`,
      navigation_mode: "nonlinear",
      parts: [
        {
          title: "Planets",
          sections: [
            {
              title: "Planets",
              items: items.slice(0, count).map((item) => ({ item })),
            },
          ],
        },
      ],
    });
    const paths: string[] = [];
    const listen = (request: Request) => {
      const { pathname } = new URL(request.url());
      if (pathname.startsWith("/v1/")) {
        paths.push(pathname.replace(id, "{test}"));
      }
    };
    page.on("request", listen);
    await page.goto(`/item-bank/${id}/revision`);
    await expect(titles(page, "Planets")).toHaveCount(count);
    await page.waitForLoadState("networkidle");
    page.off("request", listen);
    requested.push(paths.sort());
  }
  expect(requested[0]).toContain("/v1/content");
  expect(requested[1]).toEqual(requested[0]);
});
