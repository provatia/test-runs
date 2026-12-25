import { expect, type Page } from "@playwright/test";
import type {
  Entry,
  EntryRecord,
  Examination,
} from "@provatia/platform-client";
import { enter, start } from "@provatia/platform-testing/candidates";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  importMarkedPackage,
  markedDraft,
  publishedExamination,
  administratorTest as test,
} from "./support.ts";

/** An attempt in progress, and a make-up examination of the same test. */
async function takenIll(publicUrl: string): Promise<{
  /** The path of the entry's screen. */
  readonly screen: string;
  /** The path of the entry in the API. */
  readonly entry: string;
  readonly name: string;
  readonly makeUp: Examination;
}> {
  const mark = await importMarkedPackage();
  const { id, codes } = await publishedExamination(mark, 1);
  const makeUp = await markedDraft(mark, { title: `Mars, make-up, ${mark}` });
  const [code] = codes;
  const token = await enter(publicUrl, code?.access_code ?? "");
  await asStaff("POST", `/v1/examinations/${id}/admission`);
  await start(publicUrl, token);
  const entry = code?.entry ?? "";
  return {
    screen: `/examinations/${id}/invigilation/${entry}`,
    entry: `/v1/examinations/${id}/entries/${entry}`,
    name: code?.name ?? "",
    makeUp,
  };
}

/** Moves the candidate `name` to `makeUp` on the screen of a move. */
async function move(
  page: Page,
  name: string,
  makeUp: Examination,
): Promise<void> {
  const moves = EXAMINATIONS.moves;
  await expect(
    page.getByRole("heading", { name: moves.heading(name) }),
  ).toBeVisible();
  await page.getByRole("combobox", { name: moves.to }).selectOption(makeUp.id);
  await page
    .getByRole("textbox", { name: moves.reason })
    .fill("Taken ill, 09:20");
  await page.getByRole("button", { name: moves.move(name) }).click();

  await expect(page.getByText(moves.moved(name))).toBeVisible();
  const { data } = await asStaff<{ readonly data: readonly Entry[] }>(
    "GET",
    `/v1/examinations/${makeUp.id}/entries`,
  );
  expect(data.map((entry) => entry.name)).toEqual([name]);
}

/** platform/staff-interface/invigilation#Candidate taken ill */
test("ending an attempt is confirmed as the measure for misconduct, which offers the move to a make-up examination in its place", async ({
  page,
  baseURL,
}) => {
  const { screen, name, makeUp } = await takenIll(baseURL ?? "");
  const words = EXAMINATIONS.invigilation;

  await page.goto(screen);
  await page.getByRole("button", { name: words.end }).click();
  const dialog = page.getByRole("alertdialog");
  await expect(dialog.getByText(words.endConsequences)).toBeVisible();
  await dialog
    .getByRole("link", { name: EXAMINATIONS.moves.moveInstead })
    .click();

  await move(page, name, makeUp);
});

/** platform/staff-interface/examinations#Candidate taken ill moved from their screen */
test("a candidate taken ill is moved from their screen without choosing to end their attempt", async ({
  page,
  baseURL,
}) => {
  const { screen, entry, name, makeUp } = await takenIll(baseURL ?? "");

  await page.goto(screen);
  await page.getByRole("link", { name: EXAMINATIONS.moves.toAnother }).click();
  await expect(page.getByRole("alertdialog")).toHaveCount(0);

  await move(page, name, makeUp);
  const { happenings } = await asStaff<EntryRecord>("GET", `${entry}/record`);
  expect(happenings.map(({ type }) => type)).not.toContain("terminated");
});

/**
 * platform/invigilation#Report signed by the invigilator and the coordinator
 */
test("a closed examination's report shows its attendance, which its staff signs, and a printed copy holds every section", async ({
  page,
}) => {
  const { id } = await publishedExamination(await importMarkedPackage(), 2);
  await asStaff("POST", `/v1/examinations/${id}/close`);
  const words = EXAMINATIONS.report;

  await page.goto(`/examinations/${id}`);
  await page.getByRole("link", { name: words.title }).first().click();
  await expect(
    page.getByRole("region", { name: words.attendance }).getByRole("row"),
  ).toHaveCount(3);
  await expect(page.getByText(words.unsigned)).toBeVisible();
  await page.getByRole("button", { name: words.sign }).click();

  await expect(page.getByText(words.holds)).toBeVisible();
  await page.emulateMedia({ media: "print" });
  await expect(
    page.getByRole("heading", { level: 2, name: words.signatures }),
  ).toBeVisible();
});
