import { devices, expect, type Page } from "@playwright/test";
import { codeAt, stepAt } from "@provatia/platform-testing/authenticator";
import {
  createAdministrator,
  resetSignIn,
} from "@provatia/platform-testing/platform";
import {
  enrolledAdministrator,
  PASSWORD,
} from "@provatia/platform-testing/staff-members";

import { ENGLISH } from "../../src/locales/english.ts";
import { ALL_ENGLISH, type AllStrings } from "../strings.ts";
import {
  checkScreen,
  DISPLAY_NAME,
  LANGUAGES,
  test,
  toastOf,
  uniqueEmailAddress,
} from "./support.ts";

/** The key the page shows, once it has asked for the code of its app. */
async function keyOf(page: Page): Promise<string> {
  return (await page.locator(".staff-key code").textContent()) ?? "";
}

/** What `page` says of the account that an administrator sets up, in `strings`. */
function signsInTo(page: Page, { signInLink, roleNames }: AllStrings): string {
  return signInLink.signsInTo(
    "Northfield Examinations Board",
    new URL(page.url()).host,
    [roleNames.administrator],
  );
}

/** Expects `page` to show a screen of a staff session. */
async function expectSignedIn(page: Page): Promise<void> {
  await expect(page.locator('header a[href="/account"]')).toBeVisible();
}

for (const { browserLocale, strings: interfaceStrings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/navigation#First administrator of a tutoring centre */
    test("a staff member sets a password, enrols, and is signed in with the keyboard alone, each step passing the screen check", async ({
      page,
    }) => {
      const strings = interfaceStrings.signInLink;
      const link = createAdministrator(uniqueEmailAddress(), DISPLAY_NAME);
      await page.goto(link);
      await expect(page.getByRole("heading", { level: 2 })).toHaveText(
        strings.passwordHeading,
      );
      // The link's secret leaves the address, and so the history.
      expect(new URL(page.url()).hash).toBe("");
      await checkScreen(page, interfaceStrings);

      await page.keyboard.press("Tab");
      await page.keyboard.type(PASSWORD);
      await page.keyboard.press("Enter");
      await expect(page.getByRole("heading", { level: 2 })).toHaveText(
        strings.verificationHeading,
      );
      await expect(page.getByRole("heading", { level: 2 })).toBeFocused();
      const account = signsInTo(page, interfaceStrings);
      await expect(page.getByText(account)).toBeVisible();
      await expect(page.getByText("Google Authenticator")).toBeVisible();
      const key = await keyOf(page);
      await checkScreen(page, interfaceStrings, [key, account]);

      await page.keyboard.press("Tab");
      await page.keyboard.type(codeAt(key, stepAt(Date.now())));
      await expect(page.getByRole("heading", { level: 1 })).toHaveText(
        interfaceStrings.areas.examinations,
      );
      await expectSignedIn(page);
    });
  });
}

/**
 * platform/staff-interface/navigation#Invitation opened on a phone
 * platform/staff-interface/navigation#Browser that copies nothing
 */
test("on a phone, the app of the same phone comes first, then the key to copy, and the QR code for another", async ({
  browser,
  baseURL,
}) => {
  const words = ENGLISH.signInLink;
  const context = await browser.newContext({
    ...devices["Pixel 7"],
    locale: "en",
    permissions: ["clipboard-read", "clipboard-write"],
    ...(baseURL === undefined ? {} : { baseURL }),
  });
  const page = await context.newPage();
  await page.goto(createAdministrator(uniqueEmailAddress(), DISPLAY_NAME));
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.getByRole("button", { name: words.continue }).tap();

  const opens = page.getByRole("link", { name: words.openApp });
  await expect(opens).toHaveAttribute("href", /^otpauth:\/\/totp\//);
  await expect(page.getByAltText(words.qrCode)).toBeHidden();
  await expect(page.getByText("Google Authenticator")).toBeVisible();
  await checkScreen(page, ALL_ENGLISH, [signsInTo(page, ALL_ENGLISH)]);
  await page.getByRole("button", { name: words.copyKey }).tap();
  await expect(toastOf(page)).toContainText(words.keyCopied);
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  await page.getByText(words.scanWithAnother).tap();
  await expect(page.getByAltText(words.qrCode)).toBeVisible();
  expect((await keyOf(page)).replaceAll(" ", "")).toBe(copied);
  await page.evaluate(() => {
    navigator.clipboard.writeText = () => Promise.reject(new Error("refused"));
  });
  await page.getByRole("button", { name: words.copyKey }).tap();
  await expect(toastOf(page)).toContainText(words.keyNotCopied);

  await page
    .locator("input[name=code]")
    .fill(codeAt(copied, stepAt(Date.now())));
  await expectSignedIn(page);
  await context.close();
});

test("a password shorter than 15 characters is named beside the field, which takes the focus", async ({
  page,
}) => {
  await page.goto(createAdministrator(uniqueEmailAddress(), DISPLAY_NAME));
  await page.locator("input[name=password]").fill("correct-horse-");
  await page
    .getByRole("button", { name: ENGLISH.signInLink.continue })
    .press("Enter");
  await expect(page.getByText(ENGLISH.signInLink.passwordLength)).toBeVisible();
  await expect(page.locator("input[name=password]")).toBeFocused();
  await expect(page.locator("input[name=password]")).toHaveValue(
    "correct-horse-",
  );
});

test("a password that is the email address is named as one easily guessed", async ({
  page,
}) => {
  const emailAddress = uniqueEmailAddress();
  await page.goto(createAdministrator(emailAddress, DISPLAY_NAME));
  await page.locator("input[name=password]").fill(emailAddress);
  await page.locator("input[name=password]").press("Enter");
  await expect(page.locator(".provatia-field-error")).toHaveText(
    ENGLISH.problems.password_too_common,
  );
});

test("what refused the last attempt alone is shown", async ({ page }) => {
  await page.goto(createAdministrator(uniqueEmailAddress(), DISPLAY_NAME));
  const password = page.locator("input[name=password]");
  await password.fill("correct-horse-");
  await password.press("Enter");
  await expect(page.locator(".provatia-field-error")).toHaveCount(1);

  await page.route("**/v1/sign-in-link/password", (route) => route.abort());
  await password.fill(PASSWORD);
  await password.press("Enter");
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.unavailable);
  await expect(page.locator(".provatia-field-error")).toHaveCount(0);

  await page.unroute("**/v1/sign-in-link/password");
  await password.fill("correct-horse-");
  await password.press("Enter");
  // Said as it comes: the field has the focus already.
  await expect(password).toBeFocused();
  await expect(page.getByRole("alert")).toHaveText(
    ENGLISH.signInLink.passwordLength,
  );
});

test("a code the key does not give now is refused, and the enrolment waits for a correct one", async ({
  page,
}) => {
  await page.goto(createAdministrator(uniqueEmailAddress(), DISPLAY_NAME));
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const key = await keyOf(page);
  const wrong = codeAt(key, stepAt(Date.now()) + 5);
  await page.locator("input[name=code]").fill(wrong);
  const refusal = page.getByRole("alert");
  await expect(refusal).toHaveText(ENGLISH.signInLink.codeNotAccepted);
  // Enter pressed after the last digit, once its code is refused already.
  await page.locator("input[name=code]").press("Enter");
  await expect(refusal).toHaveText(ENGLISH.signInLink.codeNotAccepted);
  await page.locator("input[name=code]").fill(codeAt(key, stepAt(Date.now())));
  await expectSignedIn(page);
});

/** platform/staff-interface/navigation#Enrolment whose answer is lost */
test("a code sent again after its answer was lost leads to the sign-in", async ({
  page,
}) => {
  await page.goto(createAdministrator(uniqueEmailAddress(), DISPLAY_NAME));
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const key = await keyOf(page);
  await page.route(
    "**/v1/sign-in-link/enrollment/confirmation",
    async (route) => {
      expect((await route.fetch()).ok()).toBe(true);
      // The cookie of the staff session is lost with the answer.
      await page.context().clearCookies();
      await route.abort();
    },
    { times: 1 },
  );
  await page.locator("input[name=code]").fill(codeAt(key, stepAt(Date.now())));
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.unavailable);

  await page
    .getByRole("button", { name: ENGLISH.signIn.submit })
    .press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.signIn.title,
  );
});

test("an invitation link used up is refused", async ({ page }) => {
  const link = createAdministrator(uniqueEmailAddress(), DISPLAY_NAME);
  await page.goto(link);
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const code = codeAt(await keyOf(page), stepAt(Date.now()));
  await page.locator("input[name=code]").fill(code);
  await expectSignedIn(page);

  // A new page, as the link opened again in a browser loads one.
  await page.goto("about:blank");
  await page.goto(link);
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  await expect(page.getByRole("alert")).toHaveText(
    ENGLISH.signInLink.linkNotValid,
  );
});

test("the right link, opened in the tab that refused another, is taken", async ({
  page,
}) => {
  await page.goto("/invitation#cut-short");
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  await expect(page.getByRole("alert")).toHaveText(
    ENGLISH.signInLink.linkNotValid,
  );

  await page.goto(createAdministrator(uniqueEmailAddress(), DISPLAY_NAME));
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page).toHaveURL(/^[^#]*$/);
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  expect(await keyOf(page)).not.toBe("");
});

test("a sign-in link's page opened without its secret asks for the link", async ({
  page,
}) => {
  for (const path of ["/invitation", "/reset"]) {
    await page.goto(path);
    await expect(page.getByText(ENGLISH.signInLink.linkMissing)).toBeVisible();
  }
});

test("a reset link's page sets a password and enrols again", async ({
  page,
}) => {
  const emailAddress = uniqueEmailAddress();
  await enrolledAdministrator(emailAddress, DISPLAY_NAME);
  await page.goto(resetSignIn(emailAddress));
  expect(new URL(page.url()).pathname).toBe("/reset");
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const code = codeAt(await keyOf(page), stepAt(Date.now()));
  await page.locator("input[name=code]").fill(code);
  await expectSignedIn(page);
});
