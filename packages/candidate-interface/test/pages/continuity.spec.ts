import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import { storedSaves } from "@provatia/player-testing/indexed-db";

import { ENGLISH } from "../../src/locales/english.ts";
import {
  CANDIDATE_NAME,
  completion,
  enterCode,
  entryOf,
  expectPage,
  PAGES,
  publishedExamination,
  readmit,
  startAttempt,
  test,
} from "./support.ts";

/** The heading once a candidate has ended and every answer is saved. */
const DONE = ENGLISH.end.allSaved(ENGLISH.end.ended);

/** The item `page` shows in the player. */
function itemOf(page: Page) {
  return page.locator("provatia-item [part=body]");
}

/** platform/candidate-interface#Page reloaded */
test("a reload shows the item the candidate was on, with the responses saved before it", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  const answer = page.getByRole("radio", { name: "Two" });
  await answer.click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await page.locator('[part="next"]').click();
  await expect(page.getByText("2 of 4", { exact: true })).toBeVisible();

  await page.reload();

  await expect(page.getByText("2 of 4", { exact: true })).toBeVisible();
  await page.locator('[part="previous"]').click();
  await expect(page.getByText("1 of 4", { exact: true })).toBeVisible();
  await expect(answer).toBeChecked();
  expect((await entryOf(examination)).attempt_count).toBe(1);
});

/** platform/candidate-interface#Next candidate at the same computer */
test("the next candidate at the same computer is asked for an access code, and shown nothing of the one before", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await endTest(page);
  await expectPage(page, DONE);
  await completion(examination);
  await page.close();

  const next = await context.newPage();
  await next.goto(PAGES);

  await expectPage(next, ENGLISH.entry.title);
  await expect(next.getByLabel(ENGLISH.entry.accessCode)).toHaveValue("");
  await expect(next.getByText(CANDIDATE_NAME)).toHaveCount(0);
  await expect(next.getByText(examination.title)).toHaveCount(0);
});

test("a tab opened beside one that takes an attempt asks for an access code", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);

  const beside = await context.newPage();
  await beside.goto(PAGES);

  await expectPage(beside, ENGLISH.entry.title);
  await expect(itemOf(page)).toBeVisible();
});

/**
 * platform/candidate-interface#Readmitted on a second computer
 * platform/candidate-interface#Waiting to go on
 * player/attempt-controller#Attempt continued on another computer
 * player/shell#Flags of an attempt continued on another computer
 */
test("a candidate readmitted on a second computer goes on there, and the first shows no item at its next request and says so", async ({
  page,
  browser,
  baseURL,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  const answer = page.getByRole("radio", { name: "Two" });
  await answer.click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Highlight", exact: true }).click();
  await expect(page.getByRole("application")).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  const highlights = () =>
    page.evaluate(storedSaves, { store: "highlights" as const });
  await expect.poll(highlights).toHaveLength(1);
  await page.locator('[part="flag"]').click();
  const kept = () => page.evaluate(() => localStorage.getItem("provatia-kept"));
  await expect.poll(kept).not.toBeNull();

  const computer = await browser.newContext(
    baseURL === undefined ? {} : { baseURL },
  );
  const second = await computer.newPage();
  await enterCode(second, examination.accessCode);
  await expectPage(second, ENGLISH.waiting.heading(CANDIDATE_NAME));
  await expect(second.getByText(ENGLISH.waiting.resumes)).toBeVisible();
  // Until the readmission, the first computer keeps the attempt.
  await expect(itemOf(page)).toBeVisible();
  await readmit(examination);
  await expect(second.getByRole("radio", { name: "Two" })).toBeChecked();

  // An answer the first computer can no longer send, which it holds.
  await page.getByRole("radio", { name: "One" }).click();

  await expectPage(page, ENGLISH.elsewhere.title);
  await expect(page.getByText(ENGLISH.elsewhere.explanation)).toBeVisible();
  await expect(page.locator("provatia-player")).toHaveCount(0);
  await expect.poll(highlights).toEqual([]);
  expect(await kept()).toBeNull();
  await expect
    .poll(() =>
      page.evaluate(async () =>
        (await indexedDB.databases()).map(({ name }) => name),
      ),
    )
    .not.toContain("provatia-saves");
  await expect(itemOf(second)).toBeVisible();
  // The tab keeps no token of the attempt.
  await page.reload();
  await expectPage(page, ENGLISH.entry.title);
  await computer.close();
});
