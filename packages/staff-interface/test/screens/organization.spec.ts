import { expect, type Locator, type Page } from "@playwright/test";
import { enter } from "@provatia/platform-testing/candidates";
import { scrollsHorizontally } from "@provatia/platform-testing/screen-check";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { readFileSync } from "node:fs";

import { ENGLISH as CANDIDATES } from "../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import {
  handsOn,
  importMarkedPackage,
  LANGUAGES,
  publishedExamination,
  administratorTest as test,
} from "./support.ts";

// In order: they change what is set for the whole organisation, and a change
// is refused when another came after it was read.
test.describe.configure({ mode: "default" });

/** A photo of 160 by 160 pixels, as a staff member chooses one. */
const PHOTO = {
  name: "mars.png",
  mimeType: "image/png",
  buffer: readFileSync(
    new URL("../../../../content/planets/images/mars.png", import.meta.url),
  ),
};

/** The field of a candidate record's screen that takes its photo. */
function photoChooser(page: Page): Locator {
  return page.locator('input[type=file][accept="image/jpeg,image/png"]');
}

/** Stores `file` as the photo of the candidate record `record`. */
async function storePhoto(
  page: Page,
  record: string,
  file: typeof PHOTO,
): Promise<void> {
  const words = CANDIDATES;
  await page.goto(`/candidates/${record}`);
  await photoChooser(page).setInputFiles(file);
  await page.getByRole("button", { name: words.storePhoto }).click();
}

/** platform/staff-interface/invigilation#Candidate checked against the photo */
test("an invigilator on a phone compares who waits with the photo stored for them, and is told of one who has none", async ({
  page,
  baseURL,
}) => {
  test.setTimeout(120_000);
  await page.goto("/settings");
  await page.getByRole("link", { name: SETTINGS.photos.title }).click();
  await page
    .getByRole("textbox", { name: SETTINGS.photos.retention })
    .fill("400");
  await page.getByRole("button", { name: ENGLISH.save, exact: true }).click();
  await expect(page.getByText(SETTINGS.photos.held(400))).toBeVisible();

  const { id, candidates, codes } = await publishedExamination(
    await importMarkedPackage(),
    2,
  );
  const [first, second] = codes;
  await storePhoto(page, candidates[0]?.id ?? "", PHOTO);
  await expect(page.getByText(CANDIDATES.photoHeld)).toBeVisible();
  for (const code of [first, second]) {
    await enter(baseURL ?? "", code?.access_code ?? "");
  }

  await page.setViewportSize({ width: 360, height: 640 });
  await page.goto(`/examinations/${id}/invigilation`);
  const rows = page.locator(".staff-needs").getByRole("listitem");
  await expect(rows).toHaveCount(2);
  const head = rows.first();
  await expect(head).toContainText(first?.reference ?? "");
  const photo = head.getByRole("img", {
    name: EXAMINATIONS.invigilation.photo,
  });
  await expect
    .poll(() => photo.evaluate((image: HTMLImageElement) => image.naturalWidth))
    .toBe(160);
  for (const shown of [
    photo,
    head.getByText(first?.name ?? ""),
    head.getByText(first?.reference ?? ""),
    head.getByRole("button", { name: EXAMINATIONS.invigilation.admit }),
    head.getByRole("button", { name: EXAMINATIONS.invigilation.refuse }),
  ]) {
    await expect(shown).toBeInViewport({ ratio: 1 });
  }
  expect(await scrollsHorizontally(page)).toBe(false);

  const other = rows.filter({ hasText: second?.reference ?? "" });
  await expect(
    other.getByText(EXAMINATIONS.invigilation.noPhoto),
  ).toBeVisible();
  await expect(other.getByRole("img")).toHaveCount(0);
});

test("a photo is shown before it is stored, a file that is none is refused at its field, and a photo is removed once confirmed", async ({
  page,
}) => {
  const words = CANDIDATES;
  const record = await asStaff<{ readonly id: string }>(
    "POST",
    "/v1/candidate-records",
    { name: "Eka Putri", reference: `photo-${crypto.randomUUID()}` },
  );
  await page.goto(`/candidates/${record.id}`);
  await expect(page.getByText(words.noPhoto)).toBeVisible();

  await photoChooser(page).setInputFiles({
    name: "notes.png",
    mimeType: "image/png",
    buffer: Buffer.from("not an image"),
  });
  await expect(page.getByText(words.notAPhoto)).toBeVisible();
  await page.getByRole("button", { name: words.storePhoto }).click();
  await expect(page.getByText(words.photoRule)).toBeVisible();

  await photoChooser(page).setInputFiles(PHOTO);
  const preview = page.getByRole("img", { name: words.photoToStore });
  await expect
    .poll(() =>
      preview.evaluate((image: HTMLImageElement) => image.naturalWidth),
    )
    .toBe(160);
  await page.getByRole("button", { name: words.storePhoto }).click();
  await expect(page.getByText(words.photoHeld)).toBeVisible();

  await page.getByRole("button", { name: words.removePhoto }).click();
  const dialog = page.getByRole("alertdialog");
  // A key confirms at once; a pointer's press too soon is left out.
  await dialog.getByRole("button", { name: words.removePhoto }).press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText(words.noPhoto)).toBeVisible();
  const read = await asStaff<{ readonly has_photo: boolean }>(
    "GET",
    `/v1/candidate-records/${record.id}`,
  );
  expect(read.has_photo).toBe(false);
});

for (const { browserLocale, language, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/settings#Page of a closed examination */
    test("an administrator has closed examinations deleted, reads the day on the page of one, and keeps them again with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      const words = strings.closedExaminations;
      const { heading, main, press, follow, type, check, expectSaid } = handsOn(
        page,
        strings,
      );
      const { id, title } = await publishedExamination(
        await importMarkedPackage(),
        1,
      );
      await asStaff("POST", `/v1/examinations/${id}/close`);

      await page.goto("/settings");
      await follow(words.title);
      await expect(main).toContainText(words.kept);
      await check();
      await type(words.retention, "29");
      await press(words.turnOn);
      await expect(main).toContainText(words.retentionRule);
      await type(words.retention, "90");
      await press(words.turnOn);
      await expect(main).toContainText(words.deleted(90));
      await check();

      await page.goto(`/examinations/${id}`);
      await expect(heading).toHaveText(title);
      const { deletes_at: deletesAt } = await asStaff<{ deletes_at: string }>(
        "GET",
        `/v1/examinations/${id}`,
      );
      const day = await page.evaluate(
        ([instant, locale]) =>
          new Date(instant).toLocaleDateString(locale, { dateStyle: "long" }),
        [deletesAt, language === "en" ? "en-GB" : "id"] as const,
      );
      await expect(main).toContainText(strings.examinations.isDeletedOn(day));
      await check();

      await page.goto("/settings/closed-examinations");
      await press(words.turnOff);
      await expectSaid(words.turnedOff);
      await expect(main).toContainText(words.kept);
      await expect(heading).toBeFocused();
      await page.goto(`/examinations/${id}`);
      await expect(heading).toHaveText(title);
      await expect(main).not.toContainText(
        strings.examinations.isDeletedOn(day),
      );
    });
  });
}
