import { expect, test } from "@playwright/test";
import { requiredEnvironmentVariable } from "@provatia/kernel-testing/environment";

import { joinStaff } from "../steps/staff.ts";

/** platform/operations#First run */
test("the administrator of the printed invitation link sets a password, enrols, and finds the sample content in the item bank", async ({
  browser,
}) => {
  const link = new URL(
    requiredEnvironmentVariable(
      "PROVATIA_INVITATION_LINK",
      "the administrator's invitation link the local start prints",
    ),
  );
  const emailAddress = requiredEnvironmentVariable(
    "PROVATIA_ADMINISTRATOR",
    "the administrator's email address the local start prints",
  );
  const page = await (
    await browser.newContext({ baseURL: link.origin })
  ).newPage();

  await joinStaff(page, { link: link.href, emailAddress });

  await page.goto("/item-bank");
  await expect(
    page.getByRole("link", { name: "Every interaction", exact: true }),
  ).toBeVisible();
});
