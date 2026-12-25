import { expect, type Page } from "@playwright/test";
import type { Examination } from "@provatia/platform-client";
import { codeAfter } from "@provatia/platform-testing/authenticator";
import { ESSAY } from "@provatia/platform-testing/candidates";
import {
  type Enrolled,
  enrolledAdministrator,
  PASSWORD,
} from "@provatia/platform-testing/staff-members";
import { signIn } from "@provatia/platform-testing/staff-screens";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  checkScreen,
  DISPLAY_NAME,
  enrolledMember,
  importMarkedPackage,
  LANGUAGES,
  markedDraft,
  publishedExamination,
  sitExamination,
  test,
  toastOf,
  uniqueEmailAddress,
} from "./support.ts";

/** The navigation between areas of `page`; a long list has one of its own. */
function areasOf(page: Page) {
  return page.getByRole("navigation", { name: ENGLISH.shell.navigation });
}

/** The link of `page` to one's own account, which every session shows. */
function accountOf(page: Page) {
  return page.getByRole("banner").getByRole("link", { name: DISPLAY_NAME });
}

/**
 * Ends the staff session of `page` by signing out in another tab, which asks
 * first when `isAsked`, as the browser then gives up what it keeps.
 */
async function endSession(page: Page, isAsked = false): Promise<void> {
  const other = await page.context().newPage();
  await other.goto("/account");
  const signOut = { name: ENGLISH.account.signOut };
  await other.getByRole("button", signOut).press("Enter");
  if (isAsked) {
    await other
      .getByRole("alertdialog")
      .getByRole("button", signOut)
      .press("Enter");
  }
  await expect(other.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.signIn.title,
  );
  await other.close();
}

/** Expects `page` to ask its staff member to sign in again. */
async function expectAsked(page: Page): Promise<void> {
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.signIn.title,
  );
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.signIn.ended);
  // Who they are is known, so the password is asked for first.
  await expect(page.locator("input[type=password]")).toBeFocused();
}

/**
 * Signs `enrolled` in on the sign-in screen `page` shows, with the code of
 * a time step after `step`, and returns its step.
 */
async function signInAgain(
  page: Page,
  enrolled: Enrolled,
  step: number,
): Promise<number> {
  const { code, step: used } = await codeAfter(enrolled.key, step);
  await page
    .getByRole("textbox", { name: ENGLISH.signIn.emailAddress })
    .fill(enrolled.emailAddress);
  await page.locator("input[type=password]").fill(PASSWORD);
  await page.keyboard.press("Enter");
  await page.getByRole("textbox", { name: ENGLISH.signIn.code }).fill(code);
  await expect(accountOf(page)).toBeVisible();
  return used;
}

/**
 * platform/staff-interface/navigation#Session ended while marking
 * platform/staff-interface/navigation#Marker signed in
 */
test("a marker whose staff session ends with a response open signs in again, and is shown it with what they entered", async ({
  page,
  baseURL,
}) => {
  const { id, title, codes } = await publishedExamination(
    await importMarkedPackage(),
    1,
  );
  await sitExamination(baseURL ?? "", id, codes[0], ESSAY);
  const marker = await enrolledMember("marker");
  const step = await signIn(page, marker, marker.step);
  // There is nowhere else to go, so no navigation is shown.
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    EXAMINATIONS.marking.title,
  );
  await expect(page.getByRole("navigation")).toHaveCount(0);

  await page.getByRole("link", { name: title }).click();
  await page
    .getByRole("button", {
      name: EXAMINATIONS.marking.ofItem(
        EXAMINATIONS.marking.takes.mark,
        EXAMINATIONS.marking.question(3),
      ),
    })
    .click();
  const essay = page.getByRole("group", { name: "Why is Mars red?" });
  await expect(essay).toHaveText(ESSAY.ESSAY.base.string);
  await page.keyboard.press("4");
  const comment = page.getByRole("textbox", {
    name: EXAMINATIONS.marking.comment,
  });
  await page
    .getByText(EXAMINATIONS.marking.comment, { exact: true })
    .first()
    .click();
  await comment.fill("Names the oxide.");

  await endSession(page, true);
  const record = page.getByRole("button", {
    name: EXAMINATIONS.marking.recordMark("4"),
  });
  await record.press("Enter");
  await expectAsked(page);
  await expect(
    page.getByRole("textbox", { name: ENGLISH.signIn.emailAddress }),
  ).toHaveValue(marker.emailAddress);
  await expect(essay).toBeHidden();
  await checkScreen(page, LANGUAGES[0].strings);
  await signInAgain(page, marker, step);

  await expect(essay).toHaveText(ESSAY.ESSAY.base.string);
  await expect(comment).toHaveValue("Names the oxide.");
  await record.press("Enter");
  await expect(toastOf(page)).toContainText(EXAMINATIONS.marking.recorded("4"));
});

test("settings half changed are there after signing in again, and gone for another staff member", async ({
  page,
}) => {
  const first = await enrolledAdministrator(uniqueEmailAddress(), DISPLAY_NAME);
  const second = await enrolledAdministrator(
    uniqueEmailAddress(),
    DISPLAY_NAME,
  );
  const mark = await importMarkedPackage();
  const draft = await markedDraft(mark);
  const words = EXAMINATIONS.examinations;
  const title = page.getByRole("textbox", { name: words.title });
  const save = page.getByRole("button", { name: ENGLISH.save, exact: true });
  const step = await signIn(page, first, first.step);
  await page.goto(`/examinations/${draft.id}/settings`);
  await title.fill("Mars, in a word");

  await endSession(page);
  await save.press("Enter");
  await expectAsked(page);
  await signInAgain(page, first, step);
  await expect(title).toHaveValue("Mars, in a word");
  // The change is sent again as it was entered.
  await save.press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "Mars, in a word",
  );

  await page.goto(`/examinations/${draft.id}/settings`);
  await title.fill("Mars, in another");
  await endSession(page);
  await save.press("Enter");
  await expectAsked(page);
  await signInAgain(page, second, second.step);
  // The screen is the same, as the platform holds the examination.
  await expect(title).toHaveValue("Mars, in a word");
  const held = await asStaff<Examination>(
    "GET",
    `/v1/examinations/${draft.id}`,
  );
  expect(held.title).toBe("Mars, in a word");
});

test("a list read once the staff session has ended is shown after signing in again", async ({
  page,
}) => {
  const enrolled = await enrolledAdministrator(
    uniqueEmailAddress(),
    DISPLAY_NAME,
  );
  const step = await signIn(page, enrolled, enrolled.step);
  await endSession(page);
  await areasOf(page)
    .getByRole("link", { name: ENGLISH.areas.itemBank })
    .click();
  await expectAsked(page);

  await signInAgain(page, enrolled, step);

  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.areas.itemBank,
  );
  expect(new URL(page.url()).pathname).toBe("/item-bank");
  await expect(page.getByRole("alert")).toHaveCount(0);
});
