import { expect, type FileChooser, type Page } from "@playwright/test";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { reach } from "@provatia/platform-testing/screen-check";

import { ENGLISH as NEEDS } from "../../src/locales/access-needs/english.ts";
import { ENGLISH as CANDIDATES } from "../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import {
  checkScreen,
  DATA,
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  PHOTO,
  publishedExamination,
  administratorTest as test,
  uniqueMark,
} from "./support.ts";

/** A PNP document that gives 15 minutes more, and prohibits captions. */
const PNP = pnpDocument(
  "<additional-testing-time><fixed-minutes>15</fixed-minutes></additional-testing-time><prohibit-set><captions/></prohibit-set>",
);

/** `text` with a capital where it begins. */
const sentenceCase = (text: string) =>
  `${text.charAt(0).toUpperCase()}${text.slice(1)}`;

/** `text` with a small letter where it begins. */
const lowered = (text: string) =>
  `${text.charAt(0).toLowerCase()}${text.slice(1)}`;

/** The file of `text`, as a file chooser is given it. */
function textFile(name: string, mimeType: string, text: string) {
  return { name, mimeType, buffer: Buffer.from(text) };
}

/** The file of candidate records of `rows`, each without its line break. */
function csv(...rows: readonly string[]) {
  return textFile(
    "candidates.csv",
    "text/csv",
    ["reference,name,groups", ...rows, ""].join("\n"),
  );
}

/** Enters the list `file` of `count` candidates, in English. */
async function enterList(
  page: Page,
  file: ReturnType<typeof csv>,
  count: number,
): Promise<void> {
  await page.goto("/candidates/import");
  await page.locator("input[type=file]").setInputFiles(file);
  await page
    .getByRole("button", { name: CANDIDATES.import(count), exact: true })
    .press("Enter");
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a candidate is added, found, given access needs, grouped, and erased with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      const words = strings.candidates;
      const mark = uniqueMark();
      const name = `Citra ${mark}`;
      const group = `Year 12 ${mark}`;
      const needs = strings.accessNeeds;
      const usual = `${sentenceCase(needs.phrases.half)}, ${lowered(needs.supports["text-appearance"].label)}`;
      const minutes = sentenceCase(needs.phrases.minutes(15));
      const minutesAndBreaks = `${sentenceCase(needs.phrases.minutes(20))}, ${needs.phrases.breaks}`;
      const hands = handsOn(page, strings, [
        /<access-for-all-pnp/,
        /^[0-9a-f]{32}$/,
        usual,
        minutes,
        minutesAndBreaks,
        /^[.,]$/,
      ]);
      const {
        heading,
        main,
        press,
        follow,
        open,
        type,
        confirm,
        check,
        expectSaid,
      } = hands;
      const toggle = async (label: string) => {
        await reach(page, page.getByRole("checkbox", { name: label }));
        await page.keyboard.press("Space");
      };
      const said = page.locator(".staff-said-needs");
      const error = page.locator(".provatia-field-error");
      const noNeeds = page.getByText(needs.none);

      await page.goto("/candidates");
      await follow(words.register);
      await press(words.submit);
      await expect(error).toHaveText([
        words.rules["/name"],
        words.rules["/reference"],
      ]);
      await check();
      const field = page.getByRole("textbox", { name: words.name });
      await expect(field).toBeFocused();
      await page.keyboard.type(name);
      await page.keyboard.press("Tab");
      await page.keyboard.type(`${mark}-1`);
      await page.keyboard.press("Enter");
      await expectSaid(words.registered(name));
      // The form is there for the next candidate.
      await expect(field).toBeFocused();
      await expect(field).toHaveValue("");
      await check();

      await follow(strings.areas.candidates);
      await type(words.startsWith, mark);
      await expect(
        main
          .getByRole("list", { name: strings.areas.candidates })
          .getByRole("listitem"),
      ).toHaveCount(1);
      await check();
      await follow(name);
      await expect(heading).toHaveText(name);
      await expect(page.getByText(words.tookNone)).toBeVisible();

      // platform/staff-interface/candidates#More time given with the keyboard
      await open(needs.change);
      await type(needs.time, needs.times.half);
      await toggle(needs.supports["text-appearance"].label);
      await check();
      await press(needs.save);
      await expectSaid(needs.saved);
      await expect(said).toHaveText(usual);
      // The notice stays while the focus is on it, however long the check.
      await reach(page, page.getByRole("button", { name: strings.undo }));
      await check();
      // platform/staff-interface/candidates#Need set by mistake
      await press(strings.undo);
      await expect(noNeeds).toBeVisible();
      await expectSaid(needs.removed);
      await expect(
        page.getByRole("button", { name: strings.undo }),
      ).toHaveCount(0);

      // platform/staff-interface/candidates#Document from elsewhere in the form
      await open(needs.document);
      await press(needs.addDocument);
      await expect(error).toHaveText([needs.documentRule]);
      await check();
      const chooser = page.waitForEvent("filechooser");
      await page.keyboard.press("Enter");
      await (
        await chooser
      ).setFiles(textFile("pnp.xml", "application/xml", PNP));
      await press(needs.addDocument);
      await expectSaid(needs.saved);
      await expect(said).toHaveText(minutes);
      await expect(page.getByText(needs.kept)).toContainText(
        `${needs.alsoProhibited} ${needs.supports.captions.label}.`,
      );
      await expect(
        page.getByRole("textbox", { name: needs.minutes }),
      ).toHaveValue("15");
      await expect(page.locator(".staff-document")).toHaveText(PNP);
      // What no field shows stays as the time changes.
      await type(needs.minutes, "20");
      await toggle(needs.breaks);
      await press(needs.save);
      await expect(said).toHaveText(minutesAndBreaks);
      await expect(page.locator(".staff-document")).toContainText(
        "<prohibit-set> <captions/> </prohibit-set>",
      );
      await open(needs.more(0));
      await check();
      // Removing them is taken back where it is said.
      await press(needs.remove);
      await expectSaid(needs.removed);
      await expect(noNeeds).toBeVisible();
      await press(strings.undo);
      await expect(noNeeds).toHaveCount(0);
      await expectSaid(needs.saved);

      await page.goto("/candidates");
      await follow(words.groups);
      await expect(heading).toHaveText(words.groups);
      await type(words.groupName, group);
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(group);
      await expect(page.getByText(words.noMembers)).toBeVisible();
      await type(words.startsWith, mark);
      await press(words.addMember(name));
      await expectSaid(words.membersAdded(1));
      const members = main
        .getByRole("list", { name: words.members })
        .getByRole("listitem");
      await expect(members).toHaveCount(1);
      await check();
      await press(words.removeMember(name));
      await expectSaid(words.memberRemoved(name));
      await expect(page.getByText(words.noMembers)).toBeVisible();
      await press(strings.undo);
      await expect(members).toHaveCount(1);

      // platform/staff-interface/candidates#Mistyped group
      const renamed = `${group} A`;
      await type(words.groupName, renamed);
      await page.keyboard.press("Enter");
      await expectSaid(strings.saved);
      await expect(heading).toHaveText(renamed);
      await follow(words.groups);
      await expect(main.getByRole("link", { name: renamed })).toBeVisible();
      await check();
      await follow(renamed);
      await press(strings.more);
      await press(words.deleteGroup);
      await expect(page.getByRole("alertdialog")).toHaveAccessibleName(
        words.deleteGroupTitle(renamed),
      );
      await confirm(words.deleteGroup);
      await expect(heading).toHaveText(words.groups);
      await expectSaid(words.groupDeleted(renamed));
      await expect(main.getByRole("link", { name: renamed })).toHaveCount(0);

      // platform/staff-interface/candidates#Misspelt name of a candidate
      await page.goto("/candidates");
      await type(words.startsWith, mark);
      await follow(name);
      const corrected = `${name} Wulandari`;
      await type(words.name, corrected);
      await type(words.reference, `${mark}-9`);
      await page.keyboard.press("Enter");
      await expectSaid(strings.saved);
      await expect(heading).toHaveText(corrected);
      await expect(main.getByText(`${mark}-9`, { exact: true })).toBeVisible();
      await check();

      await press(strings.more);
      const copied = page.waitForEvent("download");
      await press(words.copy);
      expect((await copied).suggestedFilename()).toBe(`${mark}-9.zip`);
      await press(strings.more);
      await press(words.erase);
      await expect(page.getByRole("alertdialog")).toHaveAccessibleName(
        words.eraseTitle(corrected, `${mark}-9`),
      );
      await confirm(words.erase);
      await expect(heading).toHaveText(strings.areas.candidates);
      await expectSaid(words.isErased(corrected));
      await expect(main.getByRole("link", { name: corrected })).toHaveCount(0);
    });

    /** platform/staff-interface/actions#List as a school has it */
    test("an empty list is downloaded, one with faults refused, and one as a school has it entered, with the keyboard alone, passing the screen check", async ({
      page,
    }) => {
      const { candidates: words, listEntry } = strings;
      const mark = uniqueMark();
      const heading = page.getByRole("heading", { level: 1 });
      const columns = ["No", "NIS", "Nama Siswa", "L/P"];
      // A list is shown with what its file calls the columns.
      const data = [
        ...Object.values(DATA),
        mark,
        ...columns,
        "reference",
        "name",
        listEntry.named(listEntry.headings.reference, "NIS"),
        listEntry.named(listEntry.headings.name, "Nama Siswa"),
      ];
      /** Chooses `file` in the file chooser that the button `name` opens. */
      const choose = async (
        name: string,
        file: Parameters<FileChooser["setFiles"]>[0],
      ) => {
        await reach(page, page.getByRole("button", { name, exact: true }));
        const chooser = page.waitForEvent("filechooser");
        await page.keyboard.press("Enter");
        await (await chooser).setFiles(file);
      };
      await page.goto("/candidates/import");
      await reach(
        page,
        page.getByRole("button", { name: listEntry.downloadEmpty }),
      );
      const saved = page.waitForEvent("download");
      await page.keyboard.press("Enter");
      const empty = await saved;
      expect(empty.suggestedFilename()).toBe(`${words.fileName}.xlsx`);
      await choose(listEntry.enter, await empty.path());
      await expect(page.getByText(listEntry.noRows)).toBeVisible();
      await checkScreen(page, strings, data);

      await choose(listEntry.enter, csv(`${mark}-1,,`, `${mark}-1,Dian,`));
      await expect(heading).toHaveText(listEntry.toCorrect(2));
      await expect(heading).toBeFocused();
      const faults = page.getByRole("table").getByRole("row");
      await expect(faults).toHaveCount(3);
      await expect(faults.nth(1)).toContainText(listEntry.rules.name);
      await expect(faults.nth(2)).toContainText(listEntry.alsoAt(2));
      await checkScreen(page, strings, data);

      const rows = [
        "DAFTAR SISWA;;;",
        columns.join(";"),
        `1;${mark}-1;Dian ${mark};P`,
        `2;${mark}-2;"Eka; ${mark}";P`,
      ];
      await choose(
        listEntry.chooseCorrected,
        textFile("kelas.csv", "text/csv", rows.join("\n")),
      );
      await expect(heading).toHaveText(words.toImport(2));
      const read = page.getByRole("table", { name: listEntry.firstLines });
      await expect(read.getByRole("row").last()).toHaveText(
        `${mark}-2Eka; ${mark}`,
      );
      await expect(page.getByText(/“No”.*“L\/P”/)).toBeVisible();
      await checkScreen(page, strings, data);
      await reach(page, page.getByRole("button", { name: words.import(2) }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(strings.areas.candidates);
      await expect(page.locator(".staff-toast")).toContainText(
        words.imported.created(2),
      );
    });

    /**
     * platform/staff-interface/candidates#Photos of a class
     * platform/staff-interface/candidates#Two left
     */
    test("the photos of a class are compared with the names and stored together, and who still has none is named, each screen passing the screen check", async ({
      page,
    }) => {
      const words = strings.candidates.photos;
      const { heading, main, press, follow, check } = handsOn(page, strings);
      const { candidates } = await publishedExamination(
        await importMarkedPackage(),
        4,
      );
      const given = candidates.slice(0, 3);
      const left = candidates.at(-1)?.name ?? "";
      const lacking = main.getByRole("list", { name: words.lacking });

      await page.goto("/candidates");
      await follow(words.link);
      await expect(lacking).toContainText(left);
      await check();
      await page.locator("input[type=file]").setInputFiles([
        ...given.map(({ reference }) => ({
          ...PHOTO,
          name: `${reference}.png`,
        })),
        { ...PHOTO, name: "IMG_2214.png" },
      ]);
      await expect(heading).toHaveText(words.toStore(3));
      await expect(heading).toBeFocused();
      const faces = main.getByRole("list", { name: words.compare });
      await expect(faces.getByRole("img")).toHaveCount(3);
      for (const { name } of given) {
        await expect(faces).toContainText(name);
      }
      await expect(
        main.getByRole("list", { name: words.leftOut(1) }),
      ).toContainText("IMG_2214.png");
      await check();

      await press(words.store(3));
      await expect(main).toContainText(words.stored(3));
      await expect(heading).toBeFocused();
      await expect(lacking).toContainText(left);
      for (const { name } of given) {
        await expect(lacking).not.toContainText(name);
      }
      await check();
    });
  });
}

test("a reference in use is refused, and a PNP document that breaks the profile shows where", async ({
  page,
}) => {
  const words = CANDIDATES;
  const mark = uniqueMark();
  await enterList(page, csv(`${mark}-1,Dian ${mark},Year 12 ${mark}`), 1);
  await expect(page.locator(".staff-toast")).toContainText(
    words.imported.created(1),
  );

  await page.goto("/candidates/new");
  await page.getByRole("textbox", { name: "Name" }).fill("Eka Putri");
  await page.getByRole("textbox", { name: "Number" }).fill(`${mark}-1`);
  await page
    .getByRole("button", { name: words.submit, exact: true })
    .press("Enter");
  await expect(
    page.getByRole("textbox", { name: "Number" }),
  ).toHaveAccessibleDescription(
    new RegExp(`${ENGLISH.problems.reference_in_use}$`),
  );
  await expect(page.getByRole("textbox", { name: "Name" })).toHaveValue(
    "Eka Putri",
  );

  // The group the file named gathers the candidate.
  await page.goto("/candidates/groups");
  await page.getByRole("link", { name: `Year 12 ${mark}` }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    `Year 12 ${mark}`,
  );
  // With a key: a press of the pointer is left out for a moment after the row
  // it falls on has come.
  await page.getByRole("link", { name: `Dian ${mark}` }).press("Enter");
  await page.locator("summary", { hasText: NEEDS.document }).press("Enter");
  await page
    .locator('input[type=file][accept*=".xml"]')
    .setInputFiles(
      textFile(
        "pnp.xml",
        "application/xml",
        PNP.replace("<fixed-minutes>15", "<fixed-minutes>soon"),
      ),
    );
  await page.getByRole("button", { name: NEEDS.addDocument }).press("Enter");
  await expect(page.locator(".provatia-field-error")).toHaveText([
    NEEDS.documentRule,
  ]);
  await expect(page.locator(".staff-notes li")).toContainText([
    /at line 1, column \d+/,
  ]);
  await expect(page.getByText(NEEDS.none)).toBeVisible();
});
