import { expect } from "@playwright/test";
import { codeAfter, stepAt } from "@provatia/platform-testing/authenticator";
import {
  type Enrolled,
  enrolledAdministrator,
  PASSWORD,
} from "@provatia/platform-testing/staff-members";
import { signIn } from "@provatia/platform-testing/staff-screens";
import { staffSessionCookie } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import {
  DISPLAY_NAME,
  handsOn,
  LANGUAGES,
  test,
  toastOf,
  uniqueEmailAddress,
  uniqueMark,
} from "./support.ts";

/** An administrator that no other test signs in. */
function administrator(): Promise<Enrolled> {
  return enrolledAdministrator(uniqueEmailAddress(), DISPLAY_NAME);
}

// Each sign-in and each confirmation takes a code of a later step of 30 s.
test.setTimeout(240_000);

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/actions#Colleague entered before the question */
    test("a colleague is added once the administrator confirms who they are, with the keyboard alone", async ({
      page,
    }) => {
      const enrolled = await administrator();
      const signedIn = await signIn(page, enrolled, enrolled.step);
      const words = strings.staffMembers;
      const name = `Budi Santoso ${uniqueMark()}`;
      const { heading, press, type, check } = handsOn(page, strings, [
        words.addTitle(name),
      ]);
      // The platform asks 10 minutes after the sign-in, which no test waits
      // for: the first answer is what it then gives.
      const sent: (string | null)[] = [];
      await page.route("**/v1/staff-members", async (route) => {
        const request = route.request();
        if (request.method() !== "POST") {
          return route.fallback();
        }
        sent.push(request.postData());
        return sent.length === 1
          ? route.fulfill({
              status: 403,
              contentType: "application/problem+json",
              body: JSON.stringify({
                type: "about:blank",
                title: "Forbidden",
                status: 403,
                code: "confirmation_required",
                detail: "the staff member has not said who they are",
              }),
            })
          : route.fallback();
      });
      await page.goto("/settings/staff-members/new");
      await type(words.name, name);
      await type(words.emailAddress, uniqueEmailAddress());
      await page
        .getByRole("checkbox", { name: strings.roleNames.marker })
        .press(" ");
      await press(words.submit);

      const dialog = page.getByRole("dialog", { name: words.addTitle(name) });
      await expect(dialog).toBeVisible();
      await check();
      await press(strings.identity.confirm);
      await expect(dialog.locator(".provatia-field-error")).toHaveText([
        strings.signIn.missingPassword,
        strings.signIn.missingCode,
      ]);
      await check();
      const { code } = await codeAfter(enrolled.key, signedIn);
      await page.keyboard.type(PASSWORD);
      await page.keyboard.press("Tab");
      await page.keyboard.type(code);

      await expect(heading).toHaveText(words.addedTitle(name));
      await expect(page.locator("code")).toContainText("/invitation#");
      expect(sent).toEqual([sent[0], sent[0]]);
    });
  });
}

test("one's own staff sessions are listed with their browsers, and ended one by one and all together", async ({
  page,
  baseURL,
}) => {
  const enrolled = await administrator();
  let { step } = enrolled;
  for (let others = 0; others < 2; others += 1) {
    await staffSessionCookie(baseURL ?? "", { ...enrolled, step });
    // No code of a step before this one is taken again.
    step = stepAt(Date.now());
  }
  await signIn(page, enrolled, step);
  const words = ENGLISH.ownSessions;
  await page.goto("/account");
  const rows = page
    .getByRole("list", { name: words.heading })
    .getByRole("listitem");
  await expect(rows).toHaveCount(3);
  await expect(rows.first()).toContainText(words.current);
  await expect(rows.first()).toContainText("Chrome");
  await rows
    .nth(1)
    .getByRole("button", { name: words.endOf(words.unknown) })
    .press("Enter");
  await expect(rows).toHaveCount(2);
  await expect(page.getByRole("heading", { level: 1 })).toBeFocused();
  await page.getByRole("button", { name: words.endOthers }).press("Enter");
  await expect(rows).toHaveCount(1);
  await expect(toastOf(page)).toContainText(words.ended(1));
});
