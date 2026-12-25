import { expect } from "@playwright/test";
import {
  recordApiRequests,
  stringsOutsideLocale,
  undescribedRequests,
} from "@provatia/platform-testing/screen-check";
import { enrolledAdministrator } from "@provatia/platform-testing/staff-members";
import { signIn } from "@provatia/platform-testing/staff-screens";

import { INDONESIAN } from "../../src/locales/indonesian.ts";
import {
  DATA,
  DISPLAY_NAME,
  LANGUAGES,
  test,
  uniqueEmailAddress,
} from "./support.ts";

test.describe("with a browser that prefers English", () => {
  test.use({ locale: "en-US" });

  /** platform/staff-interface#Staff member's choice */
  test("the language a staff member chooses is shown on another computer", async ({
    page,
    browser,
    baseURL,
  }) => {
    const enrolled = await enrolledAdministrator(
      uniqueEmailAddress(),
      DISPLAY_NAME,
    );
    const signedIn = await signIn(page, enrolled, enrolled.step);
    await page.getByRole("link", { name: DISPLAY_NAME }).click();
    await page.getByRole("combobox", { name: "Language" }).selectOption("id");
    await page
      .getByRole("button", { name: INDONESIAN.account.signOut })
      .press("Enter");
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Sign in");

    const other = await browser.newContext({
      locale: "en-US",
      ...(baseURL === undefined ? {} : { baseURL }),
    });
    const otherPage = await other.newPage();
    const requests = recordApiRequests(otherPage);
    await signIn(otherPage, enrolled, signedIn);
    await expect(otherPage.getByRole("heading", { level: 1 })).toHaveText(
      INDONESIAN.areas.examinations,
    );
    expect(
      await stringsOutsideLocale(otherPage, LANGUAGES[1].strings, [
        DISPLAY_NAME,
        ...Object.values(DATA),
      ]),
    ).toEqual([]);
    expect(undescribedRequests(requests)).toEqual([]);
    await other.close();
  });
});

test.describe("with a browser that prefers Japanese", () => {
  test.use({ locale: "ja-JP" });

  /** platform/staff-interface#Browser language without a locale */
  test("a staff member who has made no choice is shown English", async ({
    page,
  }) => {
    const enrolled = await enrolledAdministrator(
      uniqueEmailAddress(),
      DISPLAY_NAME,
    );
    await signIn(page, enrolled, enrolled.step);
    await expect(page.getByRole("heading", { level: 1 })).toHaveText(
      "Examinations",
    );
    expect(
      await stringsOutsideLocale(page, LANGUAGES[0].strings, [
        DISPLAY_NAME,
        ...Object.values(DATA),
      ]),
    ).toEqual([]);
  });
});
