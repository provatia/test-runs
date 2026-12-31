import { type BrowserContext, expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import { storedSaves } from "@provatia/player-testing/indexed-db";

import { ENTRY_TOKEN_KEY } from "../../src/entry/flow.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage, PAGES } from "../page.ts";
import {
  admit,
  answerFirst,
  CANDIDATE_NAME,
  completion,
  enterCode,
  entryOf,
  pressStart,
  publishedExamination,
  readmit,
  refuseOpening,
  startAttempt,
  test,
} from "./support.ts";

/** The item `page` shows in the player. */
function itemOf(page: Page) {
  return page.locator("provatia-item [part=body]");
}

/**
 * A window that holds the entry token of `page`, as the browser gives it to a
 * duplicate of the tab, and has opened nothing yet.
 */
async function duplicateOf(page: Page, context: BrowserContext): Promise<Page> {
  const token = await page.evaluate(
    (key) => sessionStorage.getItem(key),
    ENTRY_TOKEN_KEY,
  );
  const duplicate = await context.newPage();
  await duplicate.addInitScript(
    ([key, kept]) => {
      sessionStorage.setItem(key, kept);
    },
    [ENTRY_TOKEN_KEY, token ?? ""] as const,
  );
  return duplicate;
}

/** platform/candidate-interface#Page reloaded */
test("a reload shows the item the candidate was on, with the responses saved before it", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await answerFirst(page);
  await page.locator('[part="next"]').click();
  await expect(page.getByText("2 of 4", { exact: true })).toBeVisible();

  await page.reload();

  await expect(page.getByText("2 of 4", { exact: true })).toBeVisible();
  await page.locator('[part="previous"]').click();
  await expect(page.getByText("1 of 4", { exact: true })).toBeVisible();
  await expect(page.getByRole("radio", { name: "Two" })).toBeChecked();
  expect((await entryOf(examination)).attempt_count).toBe(1);
});

/** platform/candidate-interface#Back during an attempt */
test("the browser's Back leaves the question in sight, however often it is pressed", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await page.locator('[part="next"]').click();
  const place = page.getByText("2 of 4", { exact: true });
  await expect(place).toBeVisible();

  for (let pressed = 0; pressed < 3; pressed++) {
    await page.evaluate(() => {
      history.back();
      return new Promise((resolve) => {
        addEventListener("popstate", resolve, { once: true });
      });
    });
    await expect(place).toBeVisible();
  }
  await page.reload();
  await expect(place).toBeVisible();
});

/** platform/candidate-interface#Answers in a tab that lost the attempt twice */
test("an answer refused in a tab whose duplicate took the attempt is saved there, the second time as the first", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  const duplicate = await duplicateOf(page, context);

  for (const answer of ["One", "Two"]) {
    await duplicate.goto(PAGES);
    await expect(itemOf(duplicate)).toBeVisible();
    // Left, so that it does not take the attempt back.
    await duplicate.goto("about:blank");
    const refused = page.waitForResponse(
      (response) =>
        response.request().method() === "POST" &&
        response.url().endsWith("/responses") &&
        response.status() === 401,
    );
    await page.getByRole("radio", { name: answer }).click();
    await refused;
    await expect(page.getByText("Saved", { exact: true })).toBeVisible();
    await expect.poll(() => page.evaluate(storedSaves, {})).toEqual([]);
  }

  await duplicate.goto(PAGES);
  await expect(duplicate.getByRole("radio", { name: "Two" })).toBeChecked();
});

/** platform/candidate-interface#Answer beside a duplicate that is shown */
test("an answer beside a duplicate that has the attempt is saved, while the duplicate goes on waiting", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  const duplicate = await duplicateOf(page, context);
  const refused: string[] = [];
  duplicate.on("response", (response) => {
    if (response.status() === 401) {
      refused.push(new URL(response.url()).pathname);
    }
  });
  const waiting = duplicate.waitForRequest((request) =>
    request.url().includes("/state?"),
  );
  await duplicate.goto(PAGES);
  await waiting;

  await page.getByRole("radio", { name: "One" }).click();

  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  expect(refused).toEqual([]);
});

/** platform/candidate-interface#Attempt that the kernel refuses to open */
test("an attempt that the kernel refuses to open is told as not loaded, and opened as the candidate tries again", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  const open = await refuseOpening(page);
  await enterCode(page, examination.accessCode);
  await admit(examination);
  await pressStart(page);

  await expectPage(page, ENGLISH.unanswered.title);
  await open();
  await page.getByRole("button", { name: ENGLISH.entry.retry }).click();
  await expect(itemOf(page)).toBeVisible();
});

/** platform/candidate-interface#Next candidate at the same computer */
test("the next candidate at the same computer is asked for an access code, and shown nothing of the one before", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await endTest(page);
  await expectPage(page, ENGLISH.end.allSaved(ENGLISH.end.ended));
  await completion(examination);
  await page.close();

  const next = await context.newPage();
  await next.goto(PAGES);

  await expectPage(next, ENGLISH.entry.title);
  await expect(next.getByLabel(ENGLISH.entry.accessCode)).toHaveValue("");
  await expect(next.getByText(CANDIDATE_NAME)).toHaveCount(0);
  await expect(next.getByText(examination.title)).toHaveCount(0);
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
  await answerFirst(page);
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
