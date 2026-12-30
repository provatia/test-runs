import { expect } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import { codeAfter } from "@provatia/platform-testing/authenticator";
import {
  stringsOutsideLocale,
  wcagFailures,
} from "@provatia/platform-testing/screen-check";
import {
  enrolledAdministrator,
  PASSWORD,
} from "@provatia/platform-testing/staff-members";

import { ENGLISH } from "../../src/locales/english.ts";
import {
  DISPLAY_NAME,
  LANGUAGES,
  test,
  uniqueEmailAddress,
} from "./support.ts";

/** platform/staff-interface/accessibility#Signed in with the keyboard */
test("a staff member signs in with the keyboard alone, and is at the heading of the first screen", async ({
  page,
}) => {
  const enrolled = await enrolledAdministrator(
    uniqueEmailAddress(),
    DISPLAY_NAME,
  );
  await page.goto("/");
  // The first field has the focus, and each step gives it to its own.
  await expect(page.locator("input[name=email_address]")).toBeFocused();
  await page.keyboard.type(enrolled.emailAddress);
  await page.keyboard.press("Tab");
  await page.keyboard.type(PASSWORD);
  await page.keyboard.press("Enter");
  await expect(page.locator("input[name=code]")).toBeFocused();
  const { code } = await codeAfter(enrolled.key, enrolled.step);
  // The code is sent by itself once it is whole.
  await page.keyboard.type(code);
  const heading = page.getByRole("heading", { level: 1 });
  await expect(heading).toHaveText(ENGLISH.areas.examinations);
  await expect(heading).toBeFocused();
  await expect(page).toHaveTitle(
    `${ENGLISH.areas.examinations} – ${ENGLISH.product}`,
  );
});

/** platform/staff-interface/navigation#Wrong password */
test("a wrong password is refused with the message of every refusal, keeping the email address", async ({
  page,
}) => {
  const enrolled = await enrolledAdministrator(
    uniqueEmailAddress(),
    DISPLAY_NAME,
  );
  await page.goto("/");
  await page.locator("input[name=email_address]").fill(enrolled.emailAddress);
  await page.locator("input[name=password]").fill("not the password at all");
  await page
    .getByRole("button", { name: ENGLISH.signIn.continue })
    .press("Enter");
  await page.locator("input[name=code]").fill("000000");

  await expect(page.getByRole("alert")).toHaveText(ENGLISH.signIn.notAccepted);
  await expect(page.locator("input[name=email_address]")).toHaveValue(
    enrolled.emailAddress,
  );
  await expect(page.locator("input[name=password]")).toHaveValue("");

  // An address no staff member has is refused with the same message.
  await page.locator("input[name=email_address]").fill(uniqueEmailAddress());
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await page.locator("input[name=code]").fill("000000");
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.signIn.notAccepted);
});

test("a sign-in that is not answered as it could be says why each time, and gives the code's field the focus", async ({
  page,
}) => {
  await page.route("**/v1/sign-in", async (route) => {
    await route.fulfill({
      status: 503,
      contentType: "application/problem+json",
      json: {
        type: "about:blank",
        title: "Service Unavailable",
        status: 503,
        code: "temporarily_unavailable",
        detail: "no turn to check the password",
      },
    });
  });
  await page.goto("/");
  await page.locator("input[name=email_address]").fill(uniqueEmailAddress());
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  const { signIn, problems } = ENGLISH;
  for (const [attempt, code] of ["000000", "000001"].entries()) {
    await page.locator("input[name=code]").fill(code);
    await expect(page.getByRole("alert")).toHaveText(
      problems.temporarily_unavailable,
    );
    await expect(page.locator("input[name=code]")).toHaveValue("");
    await expect(page.locator("input[name=code]")).toBeFocused();
    if (attempt === 0) {
      await page.getByRole("button", { name: signIn.submit }).focus();
    }
  }
});

test("fields left empty are named beside them, the first takes the focus, and nothing is sent", async ({
  page,
  apiRequests,
}) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.signIn.title,
  );
  const before = apiRequests.length;
  await page
    .getByRole("button", { name: ENGLISH.signIn.continue })
    .press("Enter");
  await expect(
    page.getByText(ENGLISH.signIn.missingEmailAddress),
  ).toBeVisible();
  await expect(page.getByText(ENGLISH.signIn.missingPassword)).toBeVisible();
  await expect(page.locator("input[name=email_address]")).toBeFocused();
  await page.locator("input[name=email_address]").fill(uniqueEmailAddress());
  await page
    .getByRole("button", { name: ENGLISH.signIn.continue })
    .press("Enter");
  await expect(page.locator("input[name=password]")).toBeFocused();
  await page.locator("input[name=password]").fill(PASSWORD);
  await page
    .getByRole("button", { name: ENGLISH.signIn.continue })
    .press("Enter");
  await page
    .getByRole("button", { name: ENGLISH.signIn.submit })
    .press("Enter");
  await expect(page.getByText(ENGLISH.signIn.missingCode)).toBeVisible();
  await expect(page.locator("input[name=code]")).toBeFocused();
  expect(apiRequests.length).toBe(before);
});

for (const { language, browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test(`the sign-in screen shows only strings of the ${language} locale`, async ({
      page,
    }) => {
      await page.goto("/");
      await expect(page.locator("html")).toHaveAttribute("lang", language);
      await page.locator("input[name=password]").press("Enter");
      await expect(page.locator(".provatia-field-error")).toHaveCount(2);
      expect(await stringsOutsideLocale(page, strings)).toEqual([]);
      const emailAddress = uniqueEmailAddress();
      await page.locator("input[name=email_address]").fill(emailAddress);
      await page.locator("input[name=password]").fill(PASSWORD);
      await page.locator("input[name=password]").press("Enter");
      await page.locator("input[name=code]").press("Enter");
      await expect(page.locator(".provatia-field-error")).toHaveCount(1);
      expect(await stringsOutsideLocale(page, strings, [emailAddress])).toEqual(
        [],
      );
    });
  });
}

test("the sign-in screen and its refusal meet WCAG 2.2 level AA in each variant", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.signIn.title,
  );
  expect(await wcagFailures(page)).toEqual({});
  await page.locator("input[name=email_address]").fill(uniqueEmailAddress());
  await page.locator("input[name=password]").fill(PASSWORD);
  await page.locator("input[name=password]").press("Enter");
  await expect(page.locator("input[name=code]")).toBeVisible();
  expect(await wcagFailures(page)).toEqual({});
  await page.locator("input[name=code]").fill("000000");
  await expect(page.getByRole("alert")).toBeVisible();
  expect(await wcagFailures(page)).toEqual({});
});

test("the sign-in screen does not scroll horizontally 320 CSS pixels wide", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto("/");
  await page.locator("input[name=password]").press("Enter");
  await expect(page.locator(".provatia-field-error")).toHaveCount(2);
  expect(await layoutFailures(page)).toEqual([]);
});
