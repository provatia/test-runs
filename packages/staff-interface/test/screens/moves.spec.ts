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

  await expect(
    page.getByRole("heading", { name: moves.moved(name, makeUp.title) }),
  ).toBeVisible();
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

/** platform/staff-interface/examinations#Power cut in one room */
test("those paused in a room are moved to the make-up examination together, and each new code lets one in", async ({
  page,
  baseURL,
}) => {
  const mark = await importMarkedPackage();
  const { id, codes } = await publishedExamination(mark, 3);
  const makeUp = await markedDraft(mark, { title: `Mars, make-up, ${mark}` });
  await asStaff("POST", `/v1/examinations/${makeUp.id}/publication`);
  const [ani, budi, citra] = codes.map(({ entry, name }) => ({
    path: `/v1/examinations/${id}/entries/${entry}`,
    name: name ?? "",
  }));
  for (const { access_code: code } of codes) {
    const token = await enter(baseURL ?? "", code);
    await asStaff("POST", `/v1/examinations/${id}/admission`);
    await start(baseURL ?? "", token);
  }
  for (const candidate of [ani, budi]) {
    await asStaff("POST", `${candidate?.path ?? ""}/suspension`);
  }
  const { invigilation, moves } = EXAMINATIONS;

  await page.goto(`/examinations/${id}/invigilation`);
  await page.getByRole("button", { name: invigilation.wholeRoom }).click();
  await page.getByRole("link", { name: moves.severalToAnother }).click();
  await expect(
    page.getByRole("heading", { name: moves.headingOfSeveral(undefined) }),
  ).toBeVisible();
  await expect(
    page.getByRole("checkbox", { name: citra?.name ?? "" }),
  ).not.toBeChecked();
  await page.getByRole("combobox", { name: moves.to }).selectOption(makeUp.id);
  await page
    .getByRole("textbox", { name: moves.reason })
    .fill("Power cut, 09:10");
  await page
    .getByRole("button", { name: moves.moveCount(2, undefined) })
    .click();

  await expect(
    page.getByRole("heading", { name: moves.movedCount(2, makeUp.title) }),
  ).toBeVisible();
  const rows = page.getByRole("listitem");
  for (const candidate of [ani, budi]) {
    const row = rows.filter({ hasText: candidate?.name ?? "" });
    const code = await row.locator("code").innerText();
    await enter(baseURL ?? "", code.replaceAll(" ", ""));
    const left = await asStaff<Entry>("GET", candidate?.path ?? "");
    expect(left.state).toBe("withdrawn");
  }
  const stays = await asStaff<Entry>("GET", citra?.path ?? "");
  expect([stays.state, stays.attempt_open]).toEqual(["admitted", true]);
});

/** platform/staff-interface/examinations#Make-up examination for three */
test("the absent chosen are entered in the make-up examination, whose code lets them in, and stay absent from the first", async ({
  page,
  baseURL,
}) => {
  const mark = await importMarkedPackage();
  const { id, candidates } = await publishedExamination(mark, 3);
  await asStaff("POST", `/v1/examinations/${id}/close`);
  const makeUp = await markedDraft(mark, { title: `Mars, make-up, ${mark}` });
  await asStaff("POST", `/v1/examinations/${makeUp.id}/publication`);
  const words = EXAMINATIONS.absences;
  const [first, ...chosen] = candidates.map(({ name }) => name);

  await page.goto(`/examinations/${id}`);
  await expect(page.getByText(words.count(3))).toBeVisible();
  await page.getByRole("link", { name: words.enter }).click();
  await page.getByRole("checkbox", { name: first ?? "" }).uncheck();
  await page
    .getByRole("button", {
      name: EXAMINATIONS.examinations.ofExamination(
        words.enterCount(2),
        makeUp.title,
      ),
    })
    .click();

  await expect(
    page.getByRole("heading", { name: words.entered(2, "", makeUp.title) }),
  ).toBeVisible();
  const rows = page.getByRole("listitem");
  for (const name of chosen) {
    const row = rows.filter({ hasText: name });
    const code = await row.locator("code").innerText();
    await enter(baseURL ?? "", code.replaceAll(" ", ""));
  }
  const { data: absent } = await asStaff<{ readonly data: readonly Entry[] }>(
    "GET",
    `/v1/examinations/${id}/entries?state=absent`,
  );
  expect(absent.map(({ name }) => name).toSorted()).toEqual(
    candidates.map(({ name }) => name).toSorted(),
  );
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
    page.getByRole("region", { name: words.attendance(2) }).getByRole("row"),
  ).toHaveCount(3);
  await expect(page.getByText(words.unsigned)).toBeVisible();
  await page.getByRole("button", { name: words.sign }).click();

  await expect(page.getByText(words.holds)).toBeVisible();
  await page.emulateMedia({ media: "print" });
  await expect(
    page.getByRole("heading", { level: 2, name: words.signatures }),
  ).toBeVisible();
});
