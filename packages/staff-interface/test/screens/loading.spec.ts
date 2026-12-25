import { expect, type Page } from "@playwright/test";

import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { ENGLISH as ITEM_BANK } from "../../src/locales/item-bank/english.ts";
import { INDONESIAN as ITEM_BANK_IN_INDONESIAN } from "../../src/locales/item-bank/indonesian.ts";
import { ENGLISH as QUESTION } from "../../src/locales/question/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../src/locales/text-editor/english.ts";
import {
  DISPLAY_NAME,
  enrolledMember,
  importMarkedPackage,
  publishedExamination,
  signInAs,
  administratorTest as test,
  uniqueMark,
} from "./support.ts";

/** What only the code of the player's components holds. */
const PLAYER_CODE = "customElements.define";

/**
 * The scripts `page` downloads from now on, each as its text once it has
 * arrived.
 */
function recordScripts(page: Page): Promise<string>[] {
  const scripts: Promise<string>[] = [];
  page.on("response", (response) => {
    if (new URL(response.url()).pathname.endsWith(".js")) {
      scripts.push(response.text());
    }
  });
  return scripts;
}

/** Expects `page` to show the screen titled `title`, its heading focused. */
async function expectMovedTo(page: Page, title: string): Promise<void> {
  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(title);
  await expect(heading).toBeFocused();
}

/** platform/staff-interface/loading#First screen of a staff member */
test("the first screen downloads the strings of one language and no code of the player or of an area, which loads when it is opened", async ({
  page,
}) => {
  const scripts = recordScripts(page);
  // One's own account is a screen of no area.
  await page.goto("/account");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    DISPLAY_NAME,
  );
  const first = await Promise.all(scripts);
  const holding = (text: string) =>
    first.filter((script) => script.includes(text)).length;
  expect(holding(ENGLISH.account.keysDescription)).toBe(1);
  expect(holding(INDONESIAN.account.keysDescription)).toBe(0);
  expect(holding(PLAYER_CODE)).toBe(0);
  expect(holding("/v1/content")).toBe(0);

  await page
    .getByRole("navigation", { name: ENGLISH.shell.navigation })
    .getByRole("link", { name: ENGLISH.areas.itemBank })
    .press("Enter");
  await expectMovedTo(page, ENGLISH.areas.itemBank);
  expect(scripts.length).toBeGreaterThan(first.length);
  const all = await Promise.all(scripts);
  expect(all.filter((script) => script.includes(PLAYER_CODE))).toEqual([]);
  const holdingNow = (text: string) =>
    all.filter((script) => script.includes(text)).length;
  expect(holdingNow(ITEM_BANK.assembly.purpose)).toBe(1);
  expect(holdingNow(ITEM_BANK_IN_INDONESIAN.assembly.purpose)).toBe(0);
});

/** platform/staff-interface/loading#Examination opened */
test("an invigilator who opens an examination downloads neither code nor words of the item bank", async ({
  page,
  baseURL,
}) => {
  const { id } = await publishedExamination(await importMarkedPackage(), 1);
  await signInAs(page, baseURL ?? "", await enrolledMember("invigilator"));
  const scripts = recordScripts(page);
  await page.goto(`/examinations/${id}`);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.waitForLoadState("networkidle");
  const all = await Promise.all(scripts);
  expect(all.some((script) => script.includes("/v1/examinations"))).toBe(true);
  for (const held of [
    ITEM_BANK.itemBank.fileDescription,
    ITEM_BANK.assembly.purpose,
    "/v1/packages",
  ]) {
    expect(all.filter((script) => script.includes(held))).toEqual([]);
  }
});

/** platform/staff-interface/loading#Formula never opened */
test("a question without a formula is written and saved without the code of the formula editor", async ({
  page,
}) => {
  const files: string[] = [];
  page.on("request", (made) => {
    files.push(new URL(made.url()).pathname);
  });
  const formulas = () =>
    files.filter((file) => file.includes("formula-editor"));
  await page.goto("/item-bank/questions/new");
  const field = (label: string) => page.getByLabel(label, { exact: true });
  const text = `${uniqueMark()} Which planet is red?`;
  await field(QUESTION.text).fill(text);
  await field(QUESTION.option(1)).fill("Mars");
  await field(QUESTION.option(2)).fill("Venus");
  await field(QUESTION.isRight(1)).check();
  await page.getByRole("button", { name: QUESTION.save, exact: true }).click();
  await expectMovedTo(page, text);
  expect(formulas()).toEqual([]);

  // The name of its file is what the first half looked for.
  await page.goto("/item-bank/questions/new");
  await page
    .getByRole("button", { name: TEXT_EDITOR.insert, exact: true })
    .first()
    .click();
  await page
    .getByRole("button", { name: TEXT_EDITOR.formula, exact: true })
    .first()
    .click();
  await expect.poll(formulas).not.toEqual([]);
});

/** platform/staff-interface/loading#Area that does not load */
test("an area that does not load says so in its place, and is shown once the page is loaded again", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.areas.examinations,
  );
  await page.route("**/assets/*.js", (route) => route.abort());
  const title = ENGLISH.areas.candidates;
  await page
    .getByRole("navigation")
    .getByRole("link", { name: title })
    .press("Enter");
  await expectMovedTo(page, ENGLISH.shell.notLoadedTitle);
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.unavailable);

  await page.unroute("**/assets/*.js");
  await page.getByRole("button", { name: ENGLISH.retry }).press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
});

test("a page whose language does not load says so in that language", async ({
  page,
}) => {
  await page.route("**/assets/*.js", (route) =>
    route.request().url().includes("english")
      ? route.abort()
      : route.continue(),
  );
  await page.goto("/");
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.unavailable);
  await page.unroute("**/assets/*.js");
  await page.getByRole("button", { name: ENGLISH.retry }).press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.areas.examinations,
  );
});

/** platform/staff-interface/loading#Too many requests of one address */
test("a page whose first request the proxy turns away says why, and is shown once it is asked for again", async ({
  page,
}) => {
  await page.route("**/v1/me", (route) =>
    route.fulfill({ status: 429, contentType: "text/html", body: "" }),
  );
  await page.goto("/");
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.tooManyRequests);
  await page.unroute("**/v1/me");
  await page.getByRole("button", { name: ENGLISH.retry }).press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.areas.examinations,
  );
});
