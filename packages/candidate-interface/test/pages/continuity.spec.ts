import { type BrowserContext, expect, type Page } from "@playwright/test";
import type { AttemptAccess } from "@provatia/platform-client";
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
  erase,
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

/** The path that takes an open attempt again. */
const TAKING = "/candidate-session-tokens";

/**
 * How long `shown` waits each time from now on before it takes the attempt
 * again, from the moment the kernel refuses a request of its, in milliseconds.
 */
function pausesOf(shown: Page): number[] {
  const pauses: number[] = [];
  let refusedAt: number | undefined;
  shown.on("request", (request) => {
    if (request.url().endsWith(TAKING) && refusedAt !== undefined) {
      pauses.push(Date.now() - refusedAt);
    }
  });
  shown.on("response", (response) => {
    if (response.url().endsWith(TAKING)) {
      refusedAt = undefined;
    } else if (response.status() === 401) {
      refusedAt ??= Date.now();
    }
  });
  return pauses;
}

/**
 * How often each of `windows` takes the attempt again from now on, and how many
 * milliseconds ago the last did.
 */
function takingsOf(windows: readonly Page[]) {
  const takings = windows.map(() => 0);
  let lastAt = Date.now();
  for (const [index, shown] of windows.entries()) {
    shown.on("request", (request) => {
      if (request.url().endsWith(TAKING)) {
        takings[index] = (takings[index] ?? 0) + 1;
        lastAt = Date.now();
      }
    });
  }
  return { takings, quietFor: () => Date.now() - lastAt };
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

/** platform/candidate-interface#Three windows of an attempt, all shown */
test("three windows of an attempt take it from each other a few times, and not for ever", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  const windows = [page];
  for (let opened = 1; opened < 3; opened += 1) {
    const duplicate = await duplicateOf(page, context);
    await duplicate.goto(PAGES);
    await expect(itemOf(duplicate)).toBeVisible();
    windows.push(duplicate);
  }
  const { takings, quietFor } = takingsOf(windows);

  await windows[2]?.locator('[part="next"]').click();

  // Longer than the third pause.
  await expect.poll(quietFor).toBeGreaterThan(3000);
  expect(Math.max(...takings)).toBeLessThanOrEqual(3);
});

/** platform/candidate-interface#Attempt lost beside a duplicate while the candidate works */
test("the window the candidate works in takes the attempt again without a pause, however often its duplicate takes it", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  const duplicate = await duplicateOf(page, context);
  await duplicate.goto(PAGES);
  await expect(itemOf(duplicate)).toBeVisible();
  const pauses = pausesOf(page);

  await expect(async () => {
    // Back from the second question, and Next from the first.
    await page.locator('[part="previous"], [part="next"]').first().click();
    expect(pauses.length).toBeGreaterThanOrEqual(3);
  }).toPass({ intervals: [1000] });

  // The third loss in a row would bring a pause of a second at least.
  expect(Math.max(...pauses)).toBeLessThan(1000);
});

/** platform/candidate-interface#Answer held beside a duplicate that is shown */
test("two windows that both send an answer they hold pause before they take the attempt from each other, and it is saved in the end", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  let token: string | undefined;
  await context.route(`**${TAKING}`, async (route) => {
    const response = await route.fetch();
    const access = (await response.json()) as AttemptAccess;
    token = access.candidate_session_token;
    await route.fulfill({ response });
  });
  // The kernel refuses a token that was replaced, and is not reached with the
  // one in force.
  const saves = "**/responses";
  await context.route(saves, async (route) => {
    const sent = await route.request().headerValue("authorization");
    await (token === undefined || sent === `Bearer ${token}`
      ? route.abort()
      : route.continue());
  });
  await page.getByRole("radio", { name: "One" }).click();
  const duplicate = await duplicateOf(page, context);
  await duplicate.goto(PAGES);
  await expect(duplicate.getByRole("radio", { name: "One" })).toBeChecked();
  const windows = [pausesOf(page), pausesOf(duplicate)];

  // The first loss brings no pause, and the next half a second at least.
  for (const pauses of windows) {
    await expect
      .poll(() => Math.max(0, ...pauses), { timeout: 20_000 })
      .toBeGreaterThan(400);
  }
  await context.unroute(saves);
  await expect.poll(() => page.evaluate(storedSaves, {})).toEqual([]);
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

/** platform/candidate-interface#Candidate erased while they write */
test("a candidate erased while they write is shown no item, asked for the code again, and told whom to ask if it is no longer known, which it is not", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await answerFirst(page);
  await erase(examination);
  await page.getByRole("radio", { name: "One" }).click();

  await expectPage(page, ENGLISH.entry.title);
  await expect(itemOf(page)).toHaveCount(0);
  await expect(
    page.getByText(
      "A code entered here lasts 12 hours at most. Enter yours again to go on. If it is no longer known, ask whoever gave you the code.",
    ),
  ).toBeVisible();
  await page.getByLabel(ENGLISH.entry.accessCode).fill(examination.accessCode);
  await expect(page.getByText(ENGLISH.entry.unknownCode)).toBeVisible();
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
