import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { answerPortable } from "@provatia/platform-testing/portable-answer";
import { testCatEngineUrl } from "@provatia/kernel-testing/environment";
import { reach } from "@provatia/platform-testing/screen-check";
import { importPackage } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { ENGLISH as ITEM_BANK } from "../../src/locales/item-bank/english.ts";
import {
  editedPackageFile,
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  markedPackage,
  packageFile,
  administratorTest as test,
  toastOf,
  uniqueMark,
} from "./support.ts";

/** Imports `file` on the screen of the import, in English. */
async function importFile(
  page: Page,
  file: ReturnType<typeof packageFile>,
): Promise<void> {
  await page.goto("/item-bank/import");
  await page.locator("input[type=file]").setInputFiles(file);
  await page
    .getByRole("button", { name: "Import", exact: true })
    .press("Enter");
  await expect(
    page.getByRole("heading", { name: ITEM_BANK.itemBank.storedHeading }),
  ).toBeVisible();
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a package is imported, found, read, previewed, exported, and kept from deletion with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(180_000);
      const words = strings.itemBank;
      const { context } = strings;
      const mark = uniqueMark();
      const essay = `${mark} Red planet, essay`;
      const shown: (string | RegExp)[] = ["examination.zip"];
      const hands = handsOn(page, strings, shown);
      const { heading, main, press, follow, confirm, check } = hands;
      const error = page.locator(".provatia-field-error");

      // An organisation that has content is offered it beside its list.
      await importMarkedPackage();
      await page.goto("/item-bank");
      await press(strings.more);
      await follow(words.import);
      await expect(heading).toHaveText(words.import);
      await press(strings.files.import);
      await expect(error).toHaveText([words.importRules["/file"]]);
      await expect(
        page.getByRole("button", { name: strings.files.choose }),
      ).toBeFocused();
      await check();
      const chooser = page.waitForEvent("filechooser");
      await page.keyboard.press("Enter");
      await (await chooser).setFiles(markedPackage(mark));
      await press(strings.files.import);
      await expect(page.getByText(words.imported(5))).toBeVisible();
      await check();

      await follow(strings.areas.itemBank);
      await hands.type(strings.content.titleContains, mark);
      await expect(
        main.getByRole("list", { name: words.items }).getByRole("listitem"),
      ).toHaveCount(4);
      await expect(
        main.getByRole("list", { name: words.tests }).getByRole("listitem"),
      ).toHaveCount(1);
      await press(strings.more);
      await press(words.exportSome);
      await reach(
        page,
        page.getByRole("checkbox", { name: strings.content.chooseItem(essay) }),
      );
      await page.keyboard.press(" ");
      await expect(page.getByText(words.chosen(1))).toBeVisible();
      await check();

      await follow(essay);
      await expect(heading).toHaveText(essay);
      await hands.open(words.outcomes);
      await hands.open(words.documentHeading);
      const document = page.locator(".staff-document");
      await expect(document).toContainText("Why is Mars red?");
      shown.push((await document.textContent())?.trim() ?? "");
      await check();

      const downloaded = page.waitForEvent("download");
      await press(strings.more);
      await press(words.export);
      const download = await downloaded;
      expect(download.suggestedFilename()).toBe(
        `examination-${mark}-essay-1.zip`,
      );
      // A ZIP archive starts with the signature of a local file header.
      expect(
        readFileSync(await download.path())
          .subarray(0, 4)
          .toString("latin1"),
      ).toBe("PK\u0003\u0004");

      await press(strings.more);
      await press(words.delete);
      await confirm(words.delete);
      await expect(page.getByRole("alert")).toHaveText(
        strings.problems.content_in_use,
      );
      await expect(
        page.getByRole("link", {
          name: `${mark} Mars examination ${strings.content.versionNumber(1)}`,
        }),
      ).toBeVisible();

      await follow(words.preview);
      await expect(heading).toHaveText(words.previewTitle(essay));
      await expect(page.getByText("Why is Mars red?")).toBeVisible();
      await press(words.previewOptions);
      await expect(heading).toBeFocused();
      await press(context.addVariable);
      await hands.type(context.variableName, "COHORT");
      // The content declares no variable, so the kernel refuses this one.
      await press(words.previewStart);
      await expect(error).toHaveText([context.variableRule]);
      await expect(
        page.getByRole("textbox", { name: context.variableName }),
      ).toBeFocused();
      await check();
      await press(context.removeVariable("COHORT"));
      await press(words.previewStart);
      await expect(page.getByText("Why is Mars red?")).toBeVisible();

      // Leaving the screen ends the preview.
      const ended = page.waitForResponse((response) =>
        /\/v1\/previews\/prv_\w+\/end$/.test(response.url()),
      );
      await follow(essay);
      expect((await ended).status()).toBe(204);
      await expect(heading).toHaveText(essay);
    });
  });
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/item-bank#Test parts timed apart */
    test("an imported test shows its parts and sections with their time limits in minutes and seconds", async ({
      page,
    }) => {
      const words = strings.itemBank;
      // The second section becomes a linear test part of its own, of 42
      // minutes 30 seconds, whose section presents one of its two items.
      const mark = await importMarkedPackage([
        {
          path: "test.xml",
          from: /<\/qti-assessment-section>\s*<qti-assessment-section identifier="S2" title="Written answers" visible="true">/g,
          to: '</qti-assessment-section></qti-test-part><qti-test-part identifier="P2" title="Penalaran Matematika" navigation-mode="linear" submission-mode="individual"><qti-time-limits max-time="2550"/><qti-assessment-section identifier="S2" title="Written answers" visible="true"><qti-selection select="1"/>',
        },
      ]);
      const { main, follow, check } = handsOn(page, strings, [
        "Moons",
        "Written answers",
        "Penalaran Matematika",
      ]);
      await page.goto("/item-bank");
      await page
        .getByRole("searchbox", { name: strings.content.titleContains })
        .fill(mark);
      await follow(`${mark} Mars examination`);
      await expect(
        main.getByRole("heading", {
          name: words.partHeading(2, "Penalaran Matematika"),
        }),
      ).toBeVisible();
      const second = main.getByRole("region", {
        name: words.sectionsOf("Penalaran Matematika"),
      });
      await expect(second.getByRole("row")).toHaveText([
        [words.section, words.items, words.timeLimit].join(""),
        `Written answers${words.presented(1, 2)}${words.noTimeLimit}`,
      ]);
      const facts = main.locator(".staff-facts").nth(2);
      await expect(facts.locator("dd")).toHaveText([
        strings.assembly.navigations.linear.label,
        browserLocale === "en-US"
          ? "42 minutes 30 seconds"
          : "42 menit 30 detik",
      ]);
      await check();
    });

    /** platform/item-bank#Item whose score is never set */
    test("an item whose rule never sets its score says so with the rule's place", async ({
      page,
    }) => {
      const words = strings.itemBank;
      const mark = uniqueMark();
      const counted = markedPackage(mark, [
        {
          path: "items/larger.xml",
          from: /<qti-response-processing template="[^"]*"\/>/g,
          to: '<qti-response-processing><qti-set-outcome-value identifier="SCORE"><qti-container-size><qti-variable identifier="RESPONSE"/></qti-container-size></qti-set-outcome-value></qti-response-processing>',
        },
      ]);
      await importPackage(new Uint8Array(counted.buffer));
      const misfit = words.misfitRule(
        "SCORE",
        "single float",
        "single integer",
        strings.diagnostics.place(22, 28),
      );
      const { heading, main, follow, check } = handsOn(page, strings, [misfit]);
      await page.goto("/item-bank");
      await page
        .getByRole("searchbox", { name: strings.content.titleContains })
        .fill(mark);
      await follow(`${mark} Larger moon`);
      await expect(heading).toHaveText(`${mark} Larger moon`);
      await expect(main.getByText(words.misfitRules)).toBeVisible();
      await expect(
        main.getByRole("listitem").filter({ hasText: "SCORE" }),
      ).toHaveText([misfit]);
      await check();
    });
  });
}

/** platform/staff-interface/actions#Refused package */
test("each diagnostic of a refused package is listed with its file, line, and column", async ({
  page,
}) => {
  const undeclared = {
    from: 'response-identifier="RESPONSE"',
    to: 'response-identifier="RESPONSE_2"',
  };
  await page.goto("/item-bank/import");
  await page.locator("input[type=file]").setInputFiles(
    editedPackageFile(
      "examination",
      ["items/essay.xml", "items/larger.xml", "items/moons.xml"].map(
        (path) => ({ path, ...undeclared }),
      ),
    ),
  );
  await page
    .getByRole("button", { name: "Import", exact: true })
    .press("Enter");

  await expect(page.getByRole("alert")).toHaveText(
    ENGLISH.problems.invalid_content,
  );
  const listed = page
    .getByRole("table", { name: ENGLISH.diagnostics.heading })
    .getByRole("row");
  // The first row names the columns.
  await expect(listed).toHaveCount(4);
  const rows = await Promise.all(
    [1, 2, 3].map((row) => listed.nth(row).locator("th, td").allTextContents()),
  );
  expect(rows.map(([file]) => file)).toEqual([
    "items/moons.xml",
    "items/larger.xml",
    "items/essay.xml",
  ]);
  expect(rows[0]).toEqual([
    "items/moons.xml",
    "16",
    "5",
    "qti-choice-interaction is bound to RESPONSE_2, which no qti-response-declaration declares",
  ]);
  for (const [, line, column, detail] of rows) {
    expect(line).toMatch(/^\d+$/);
    expect(column).toMatch(/^\d+$/);
    expect(detail).toContain("RESPONSE_2");
  }
  // The file chosen stays, to be named beside the form.
  await expect(page.getByText("examination.zip")).toBeVisible();
});

/** platform/staff-interface/navigation#Preview of a portable custom interaction */
test("a portable custom interaction runs in a preview, and the kernel records its response", async ({
  page,
}) => {
  await importFile(page, packageFile("portable"));
  await page.getByRole("link", { name: "A moon of Mars", exact: true }).click();
  await page
    .getByRole("link", { name: ITEM_BANK.itemBank.preview, exact: true })
    .click();
  await answerPortable(page);
});

test("a test with an adaptive section asks for the credentials of its CAT engine, naming it", async ({
  page,
}) => {
  await importFile(page, packageFile("adaptive"));
  await page.getByRole("link", { name: "Adaptive planets" }).click();
  await page
    .getByRole("link", { name: ITEM_BANK.itemBank.preview, exact: true })
    .click();
  const { catEngines } = ENGLISH;
  const engines = page.getByRole("group", { name: catEngines.title });
  await expect(engines.getByRole("alert")).toContainText(catEngines.rule);
  await expect(engines.getByRole("alert")).toContainText(testCatEngineUrl());
  await engines
    .getByRole("button", { name: catEngines.addEngine })
    .press("Enter");
  await page
    .getByRole("button", { name: ITEM_BANK.itemBank.previewStart })
    .press("Enter");
  // Each credential is missing, and named at its field.
  await expect(engines.locator(".provatia-field-error").first()).toHaveText(
    catEngines.engineRule,
  );
});

/** Finds what is marked `mark`, in English, to choose items of it. */
async function chooseItems(page: Page, mark: string): Promise<void> {
  const words = ITEM_BANK.itemBank;
  await page.goto("/item-bank");
  await page
    .getByRole("searchbox", { name: ENGLISH.content.titleContains })
    .fill(mark);
  await expect(
    page.getByRole("list", { name: words.items }).getByRole("listitem"),
  ).toHaveCount(4);
  await page.getByRole("button", { name: ENGLISH.more, exact: true }).click();
  await page.getByRole("button", { name: words.exportSome }).click();
}

test("an export of more items than one takes is refused with the greatest number", async ({
  page,
}) => {
  const words = ITEM_BANK.itemBank;
  const mark = uniqueMark();
  await importFile(page, markedPackage(mark));
  await chooseItems(page, mark);
  await page.getByRole("checkbox").first().check();
  // The answer to 101 items, without an item bank that holds as many.
  await page.route("**/v1/exports", (route) =>
    route.fulfill({
      status: 422,
      contentType: "application/problem+json",
      json: {
        type: "about:blank",
        title: "Unprocessable Content",
        status: 422,
        code: "invalid_request",
        detail: "a member is invalid",
        errors: [{ field: "/items", detail: "must have 1 to 100 entries" }],
      },
    }),
  );
  await page.getByRole("button", { name: words.exportChosen }).press("Enter");
  await expect(page.getByRole("alert")).toContainText(words.rules["/items"]);
});

test("chosen items are exported together, and an item is deleted once no test uses it", async ({
  page,
}) => {
  const words = ITEM_BANK.itemBank;
  const mark = uniqueMark();
  await importFile(page, markedPackage(mark));
  await chooseItems(page, mark);
  const choices = page.getByRole("checkbox");
  await expect(choices).toHaveCount(4);
  for (const index of [0, 1]) {
    await choices.nth(index).check();
  }
  const downloaded = page.waitForEvent("download");
  await page.getByRole("button", { name: words.exportChosen }).press("Enter");
  expect((await downloaded).suggestedFilename()).toBe("items.zip");

  for (const title of [`${mark} Mars examination`, `${mark} Larger moon`]) {
    await page
      .getByRole("searchbox", { name: ENGLISH.content.titleContains })
      .fill(title);
    await page.getByRole("link", { name: title, exact: true }).click();
    await page.getByRole("button", { name: ENGLISH.more, exact: true }).click();
    await page.getByRole("button", { name: words.delete }).press("Enter");
    await page
      .getByRole("alertdialog")
      .getByRole("button", { name: words.delete })
      .press("Enter");
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(
      ENGLISH.areas.itemBank,
    );
    await expect(toastOf(page)).toContainText(words.isDeleted(title));
  }
  await page
    .getByRole("searchbox", { name: ENGLISH.content.titleContains })
    .fill(mark);
  await expect(
    page.getByRole("list", { name: words.items }).getByRole("listitem"),
  ).toHaveCount(3);
  await expect(page.getByRole("list", { name: words.tests })).toHaveCount(0);
});

test.describe("with a browser that prefers id-ID", () => {
  test.use({ locale: "id-ID" });

  /** platform/staff-interface/questions#Way back */
  test("a question leads back to the area by the one name it has", async ({
    page,
  }) => {
    const mark = await importMarkedPackage();
    await page.goto("/item-bank");
    await page
      .getByRole("searchbox", { name: INDONESIAN.content.titleContains })
      .fill(mark);
    await page.getByRole("link", { name: `${mark} Larger moon` }).click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(
      `${mark} Larger moon`,
    );
    await page
      .getByRole("main")
      .getByRole("link", { name: "Soal", exact: true })
      .click();
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Soal");
    await expect(page).toHaveTitle("Soal – Provatia");
    await expect(
      page.getByRole("navigation").locator("[aria-current=page]"),
    ).toHaveText("Soal");
  });
});
