import { expect } from "@playwright/test";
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
import {
  checkScreen,
  DISPLAY_NAME,
  LANGUAGES,
  test,
  uniqueEmailAddress,
} from "./support.ts";

for (const { browserLocale, strings: interfaceStrings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a staff member sets a password and enrols with the keyboard alone, each step passing the screen check", async ({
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
      const key = (await page.locator(".staff-key code").textContent()) ?? "";
      await checkScreen(page, interfaceStrings, [key]);

      await page.keyboard.press("Tab");
      await page.keyboard.type(codeAt(key, stepAt(Date.now())));
      await expect(page.getByRole("heading", { level: 2 })).toHaveText(
        strings.readyHeading,
      );
      await expect(page.getByRole("heading", { level: 2 })).toBeFocused();
      await checkScreen(page, interfaceStrings);
    });
  });
}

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
  const key = (await page.locator(".staff-key code").textContent()) ?? "";
  const wrong = codeAt(key, stepAt(Date.now()) + 5);
  await page.locator("input[name=code]").fill(wrong);
  const refusal = page.getByRole("alert");
  await expect(refusal).toHaveText(ENGLISH.signInLink.codeNotAccepted);
  // Enter pressed after the last digit, once its code is refused already.
  await page.locator("input[name=code]").press("Enter");
  await expect(refusal).toHaveText(ENGLISH.signInLink.codeNotAccepted);
  await page.locator("input[name=code]").fill(codeAt(key, stepAt(Date.now())));
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(
    ENGLISH.signInLink.readyHeading,
  );
});

/** platform/staff-interface/navigation#Enrolment whose answer is lost */
test("a code sent again after its answer was lost finds the sign-in ready", async ({
  page,
}) => {
  await page.goto(createAdministrator(uniqueEmailAddress(), DISPLAY_NAME));
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const key = (await page.locator(".staff-key code").textContent()) ?? "";
  await page.route(
    "**/v1/sign-in-link/enrollment/confirmation",
    async (route) => {
      expect((await route.fetch()).ok()).toBe(true);
      await route.abort();
    },
    { times: 1 },
  );
  await page.locator("input[name=code]").fill(codeAt(key, stepAt(Date.now())));
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.unavailable);

  await page
    .getByRole("button", { name: ENGLISH.signInLink.confirm })
    .press("Enter");
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(
    ENGLISH.signInLink.readyHeading,
  );
});

test("an invitation link used up is refused", async ({ page }) => {
  const link = createAdministrator(uniqueEmailAddress(), DISPLAY_NAME);
  await page.goto(link);
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const key = (await page.locator(".staff-key code").textContent()) ?? "";
  await page.locator("input[name=code]").fill(codeAt(key, stepAt(Date.now())));
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(
    ENGLISH.signInLink.readyHeading,
  );

  // A new page, as the link opened again in a browser loads one.
  await page.goto("about:blank");
  await page.goto(link);
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  await expect(page.getByRole("alert")).toHaveText(
    ENGLISH.signInLink.linkNotValid,
  );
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
  const key = (await page.locator(".staff-key code").textContent()) ?? "";
  await page.locator("input[name=code]").fill(codeAt(key, stepAt(Date.now())));
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(
    ENGLISH.signInLink.readyHeading,
  );
});
