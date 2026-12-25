import { expect } from "@playwright/test";
import { enter } from "@provatia/platform-testing/candidates";

import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  importMarkedPackage,
  markedDraft,
  publishedExamination,
  administratorTest as test,
} from "./support.ts";

/** platform/staff-interface/examinations#Candidate waits in one of several examinations */
test("an open examination with a candidate who waits stands under Now and leads to its room, and a draft under Next", async ({
  page,
  baseURL,
}) => {
  const words = EXAMINATIONS.examinations;
  const mark = await importMarkedPackage();
  const { id, title, codes } = await publishedExamination(mark, 1);
  const draft = await markedDraft(mark, {
    title: `Mars, drafted, ${mark}`,
  });
  await page.goto("/");
  const row = (list: string, named: string) =>
    page
      .getByRole("list", { name: list, exact: true })
      .getByRole("listitem")
      .filter({ hasText: named });
  await expect(row(words.next, draft.title)).toContainText(words.isDraft);
  await expect(row(words.now, title)).toBeVisible();
  await expect(row(words.now, title)).not.toContainText(words.waiting(1));

  await enter(baseURL ?? "", codes[0]?.access_code ?? "");

  // It is said without a reload, with the highlighter, within the 15
  // seconds of "What needs someone now stands first".
  await expect(row(words.now, title).locator("mark")).toHaveText(
    words.waiting(1),
    { timeout: 15_000 },
  );
  await expect(row(words.now, title).getByRole("status")).toContainText(
    words.waiting(1),
  );
  await row(words.now, title)
    .getByRole("link", {
      name: words.ofExamination(words.openInvigilation, title),
    })
    .click();
  await expect(page).toHaveURL(`/examinations/${id}/invigilation`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "1 person needs you",
  );
});
