import { expect } from "@playwright/test";
import { codeAfter } from "@provatia/platform-testing/authenticator";
import { reach } from "@provatia/platform-testing/screen-check";
import {
  enrolledAdministrator,
  PASSWORD,
} from "@provatia/platform-testing/staff-members";
import { signIn } from "@provatia/platform-testing/staff-screens";

import {
  administratorTest,
  checkScreen,
  DATA,
  DISPLAY_NAME,
  LANGUAGES,
  test,
  toastOf,
  uniqueEmailAddress,
} from "./support.ts";

/** The password a staff member changes theirs to. */
const NEW_PASSWORD = "tujuh belas huruf baru";

for (const { browserLocale, strings } of LANGUAGES) {
  administratorTest.describe(
    `with a browser that prefers ${browserLocale}`,
    () => {
      administratorTest.use({ locale: browserLocale });

      administratorTest(
        "one's own account and the refusal of an empty password change pass the screen check",
        async ({ page }) => {
          const data = [DATA.emailAddress];
          await page.goto("/");
          await reach(page, page.getByRole("link", { name: DISPLAY_NAME }));
          await page.keyboard.press("Enter");
          await expect(page.getByRole("heading", { level: 1 })).toHaveText(
            DISPLAY_NAME,
          );
          await checkScreen(page, strings, data);
          await reach(
            page,
            page.getByRole("button", { name: strings.account.change }),
          );
          await page.keyboard.press("Enter");
          await expect(page.locator(".provatia-field-error")).not.toHaveCount(
            0,
          );
          await checkScreen(page, strings, data);
        },
      );
    },
  );
}

administratorTest(
  "a language that is not read says why, and a code is taken with the space an app shows in it",
  async ({ page }) => {
    const [{ strings }] = LANGUAGES;
    await page.goto("/");
    await expect(page.getByRole("link", { name: DISPLAY_NAME })).toBeVisible();
    await page.route("**/v1/me", (route) => route.abort());
    await page.getByRole("link", { name: DISPLAY_NAME }).click();
    await expect(page.getByRole("alert")).toHaveText(strings.unavailable);
    await page.unroute("**/v1/me");
    await page.getByRole("button", { name: strings.retry }).click();
    await expect(
      page.getByRole("combobox", { name: strings.account.language }),
    ).toBeVisible();

    await page.locator("input[name=code]").fill("123 456");
    await expect(page.locator("input[name=code]")).toHaveValue("123456");
  },
);

test("a staff member's password change is refused for a wrong password, and the new one signs them in", async ({
  page,
}) => {
  // Three codes, each of a later time step of 30 s.
  test.setTimeout(180_000);
  const [{ strings }] = LANGUAGES;
  const enrolled = await enrolledAdministrator(
    uniqueEmailAddress(),
    DISPLAY_NAME,
  );
  const signedIn = await signIn(page, enrolled, enrolled.step);
  await page.goto("/account");
  await reach(
    page,
    page.getByRole("textbox", { name: strings.account.currentPassword }),
  );
  await page.keyboard.type("not the password at all");
  await page.keyboard.press("Tab");
  await page.keyboard.type(NEW_PASSWORD);
  await page.keyboard.press("Tab");
  await page.keyboard.type("000000");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert")).toHaveText(
    strings.problems.reauthentication_failed,
  );

  await page
    .getByRole("textbox", { name: strings.account.currentPassword })
    .fill(PASSWORD);
  const change = await codeAfter(enrolled.key, signedIn);
  await page.locator("input[name=code]").fill(change.code);
  await page.locator("input[name=code]").press("Enter");
  await expect(toastOf(page)).toContainText(strings.account.changed);

  await page
    .getByRole("button", { name: strings.account.signOut, exact: true })
    .press("Enter");
  await page.locator("input[name=email_address]").fill(enrolled.emailAddress);
  await page.locator("input[name=password]").fill(NEW_PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const { code } = await codeAfter(enrolled.key, change.step);
  await page.locator("input[name=code]").fill(code);
  await expect(page.getByRole("navigation")).toBeVisible();
});
