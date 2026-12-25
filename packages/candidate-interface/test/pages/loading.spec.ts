import { expect, type Response } from "@playwright/test";

import { ENGLISH } from "../../src/locales/english.ts";
import {
  admitEvery,
  CANDIDATE_NAME,
  enterCode,
  entryOf,
  expectPage,
  PAGES,
  pressStart,
  publishedExamination,
  startAttempt,
  test,
} from "./support.ts";

/** The English strings of the pages. */
const STRINGS = ENGLISH.strings;

/** What defines the player's element, which the pages' code names and does not define. */
const PLAYER_CODE = /customElements\.define\(["'`]provatia-player["'`]/;

/** The scripts of the pages and of the player. */
const SCRIPTS = "**/assets/*.js";

/** platform/candidate-interface#Entry page without the player */
test("the entry page downloads no code of the player, which loads while the candidate waits", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  const scripts: Promise<string>[] = [];
  const read = (response: Response) => {
    if (new URL(response.url()).pathname.endsWith(".js")) {
      scripts.push(response.text());
    }
  };
  page.on("response", read);
  const holdsPlayer = async () =>
    (await Promise.all(scripts)).some((script) => PLAYER_CODE.test(script));
  await page.goto(PAGES);
  await expectPage(page, STRINGS.entry.title);
  expect(scripts.length).toBeGreaterThan(0);
  expect(await holdsPlayer()).toBe(false);

  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  await expect.poll(holdsPlayer).toBe(true);
  // The player's own scripts are still arriving, and a read that the end of
  // the test cuts off fails it.
  page.off("response", read);
  await Promise.all(scripts);
});

/** platform/candidate-interface#Player that does not load */
test("a player that does not load at Start is said so, starts no attempt, and Try again and Start show the attempt", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await page.goto(PAGES);
  await expectPage(page, STRINGS.entry.title);
  // The pages of an accepted code load; the player does not.
  await page.route(SCRIPTS, async (route) => {
    const response = await route.fetch();
    if (PLAYER_CODE.test(await response.text())) {
      await route.abort();
    } else {
      await route.fulfill({ response });
    }
  });
  await page.getByLabel(STRINGS.entry.accessCode).fill(examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  await admitEvery(examination);
  await pressStart(page);
  await expectPage(page, STRINGS.unanswered.title);
  expect((await entryOf(examination)).attempt_count).toBe(0);

  await page.unroute(SCRIPTS);
  await page.getByRole("button", { name: STRINGS.entry.retry }).click();
  await pressStart(page);
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
});

test("pages of an accepted code that do not load are said so, and Try again shows the waiting page", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await page.goto(PAGES);
  await expectPage(page, STRINGS.entry.title);
  await page.route(SCRIPTS, (route) => route.abort());
  await page.getByLabel(STRINGS.entry.accessCode).fill(examination.accessCode);
  await expectPage(page, STRINGS.unanswered.title);

  await page.unroute(SCRIPTS);
  await page.getByRole("button", { name: STRINGS.entry.retry }).click();
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
});

/** platform/candidate-interface#Page that takes long to load */
test("a page whose entry is not answered for says that it is loading, and then shows the attempt", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  const body = page.locator("provatia-item [part=body]");
  const answered = Promise.withResolvers<undefined>();
  await page.route("**/v1/entry", async (route) => {
    await answered.promise;
    await route.continue();
  });
  await page.reload();
  await expect(page.getByText(STRINGS.reading)).toHaveCSS("opacity", "1");
  answered.resolve(undefined);
  await expect(body).toBeVisible();
});

test("each file of the code of a question is asked for once", async ({
  page,
}) => {
  const asked: string[] = [];
  page.on("request", (request) => {
    const file = /\/assets\/([\w.-]+\.js)$/.exec(
      new URL(request.url()).pathname,
    )?.[1];
    if (file !== undefined) {
      asked.push(file);
    }
  });
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await page.locator('[part="next"]').click();
  await page.locator('[part="previous"]').click();
  await expect(page.getByText("1 of 4", { exact: true })).toBeVisible();
  expect(asked).toContainEqual(expect.stringMatching(/^choice-interaction-/));
  expect(asked.toSorted()).toEqual([...new Set(asked)].toSorted());
});
