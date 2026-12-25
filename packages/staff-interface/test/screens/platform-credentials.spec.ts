import { expect } from "@playwright/test";
import { reach } from "@provatia/platform-testing/screen-check";
import { clockTime, fillTime } from "@provatia/platform-testing/staff-screens";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import {
  checkScreen,
  DATA,
  LANGUAGES,
  administratorTest as test,
} from "./support.ts";

/** The secret of a platform credential. */
const SECRET = /^ppk_org_[0-9a-z]{26}_[0-9a-f]{64}$/;

/** A name no other test gives a platform credential. */
function uniqueName(): string {
  return `Proctoring ${crypto.randomUUID().slice(0, 8)}`;
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a platform credential is issued, read, and revoked with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      const words = strings.platformCredentials;
      const name = uniqueName();
      const data = [SECRET, ...Object.values(DATA)];
      await page.goto("/settings/platform-credentials");
      const heading = page.getByRole("heading", { level: 1 });
      await expect(heading).toHaveText(words.title);
      await reach(page, page.getByRole("link", { name: words.issue }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(words.issue);
      await checkScreen(page, strings, data);

      await reach(
        page,
        page.getByRole("button", { name: words.submit, exact: true }),
      );
      await page.keyboard.press("Enter");
      await expect(page.locator(".provatia-field-error")).toHaveText([
        words.rules["/name"],
        words.rules["/scopes"],
      ]);
      await expect(
        page.getByRole("textbox", { name: words.name }),
      ).toBeFocused();
      await checkScreen(page, strings, data);
      await page.keyboard.type(name);
      await reach(
        page,
        page.getByRole("checkbox", {
          name: words.scopeDescriptions["examinations:read"],
        }),
      );
      await page.keyboard.press(" ");
      await reach(
        page,
        page.getByRole("checkbox", {
          name: words.scopeDescriptions["admission:write"],
        }),
      );
      await page.keyboard.press(" ");
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(words.issuedTitle(name));
      await expect(heading).toBeFocused();
      await checkScreen(page, strings, data);

      await reach(page, page.getByRole("link", { name: words.toList }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(words.title);
      await expect(page.getByRole("list", { name: words.title })).toBeVisible();
      await checkScreen(page, strings, data);
      await reach(page, page.getByRole("link", { name }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(name);
      await checkScreen(page, strings, data);

      await reach(page, page.getByRole("button", { name: words.revoke }));
      await page.keyboard.press("Enter");
      const dialog = page.getByRole("alertdialog");
      await expect(dialog).toHaveAccessibleName(words.revokeTitle(name));
      await checkScreen(page, strings, data);
      await reach(page, dialog.getByRole("button", { name: words.revoke }));
      await page.keyboard.press("Enter");
      await expect(page.getByText(words.revokedNow(name))).toBeVisible();
      await expect(heading).toBeFocused();
      await expect(
        page.getByRole("button", { name: words.revoke }),
      ).toHaveCount(0);
      await checkScreen(page, strings, data);
    });
  });
}

/** platform/staff-interface/settings#Platform credential issued */
test("a secret copied when its credential is issued is on no screen afterwards", async ({
  page,
  context,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const name = uniqueName();
  await page.goto("/settings/platform-credentials/new");
  await page
    .getByRole("textbox", { name: SETTINGS.platformCredentials.name })
    .fill(name);
  await page
    .getByRole("checkbox", {
      name: SETTINGS.platformCredentials.scopeDescriptions["results:read"],
    })
    .press(" ");
  await page
    .getByRole("button", { name: SETTINGS.platformCredentials.submit })
    .press("Enter");
  await expect(page.getByText(ENGLISH.handover.shownOnce)).toBeVisible();
  const secret = (await page.locator("code").textContent()) ?? "";
  expect(secret).toMatch(SECRET);
  await page
    .getByRole("button", { name: ENGLISH.handover.copySecret })
    .press("Enter");
  await expect(
    page.getByRole("status").filter({ hasText: ENGLISH.handover.copied }),
  ).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(
    secret,
  );

  await page
    .getByRole("link", { name: SETTINGS.platformCredentials.toList })
    .click();
  const row = page.getByRole("listitem").filter({ hasText: name });
  await expect(row).toContainText("results:read");
  expect(await page.content()).not.toContain(secret);
  await row.getByRole("link", { name }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(name);
  expect(await page.content()).not.toContain(secret);
  // Going back shows the form again, not what it disclosed.
  await page.goBack();
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    SETTINGS.platformCredentials.issue,
  );
  expect(await page.content()).not.toContain(secret);
});

test.describe("in a browser in Asia/Jakarta", () => {
  test.use({ timezoneId: "Asia/Jakarta" });

  test("an expiry half entered or gone by is refused beside the field, and one to come is kept", async ({
    page,
    apiRequests,
  }) => {
    await page.goto("/settings/platform-credentials/new");
    await page
      .getByRole("textbox", { name: SETTINGS.platformCredentials.name })
      .fill(uniqueName());
    await page
      .getByRole("checkbox", {
        name: SETTINGS.platformCredentials.scopeDescriptions["events:read"],
      })
      .press(" ");
    const expiry = page.getByRole("group", {
      name: SETTINGS.platformCredentials.expiresAt,
    });
    const refused = expiry.getByText(
      SETTINGS.platformCredentials.rules["/expires_at"],
    );
    await expiry.getByLabel(ENGLISH.time.parts.day).fill("11");
    await page
      .getByRole("button", { name: SETTINGS.platformCredentials.submit })
      .press("Enter");
    await expect(refused).toBeVisible();
    await expect(expiry.getByLabel(ENGLISH.time.parts.day)).toBeFocused();
    expect(apiRequests.filter((made) => made.method === "POST")).toEqual([]);

    await fillTime(
      page,
      SETTINGS.platformCredentials.expiresAt,
      clockTime(new Date("2020-01-01T00:00:00Z"), "Asia/Jakarta"),
    );
    const answered = page.waitForResponse(
      (response) => response.request().method() === "POST",
    );
    await page
      .getByRole("button", { name: SETTINGS.platformCredentials.submit })
      .press("Enter");
    expect((await answered).status()).toBe(422);
    await expect(expiry.getByLabel(ENGLISH.time.parts.day)).toBeFocused();
    await expect(refused).toBeVisible();

    await fillTime(
      page,
      SETTINGS.platformCredentials.expiresAt,
      clockTime(new Date("2099-01-11T08:00:00Z"), "Asia/Jakarta"),
    );
    await page
      .getByRole("button", { name: SETTINGS.platformCredentials.submit })
      .press("Enter");
    await page
      .getByRole("link", { name: SETTINGS.platformCredentials.toList })
      .click();
    await expect(
      page
        .getByText(
          SETTINGS.platformCredentials.validUntil("Sun, 11 Jan 2099, 15:00"),
        )
        .first(),
    ).toBeVisible();
  });
});

test("the parts of a date and a time stand on one line, also 320 CSS pixels wide", async ({
  page,
}) => {
  await page.goto("/settings/platform-credentials/new");
  const parts = page
    .getByRole("group", { name: SETTINGS.platformCredentials.expiresAt })
    .getByRole("textbox");
  await expect(parts).toHaveCount(5);
  for (const width of [1280, 320]) {
    await page.setViewportSize({ width, height: 720 });
    const tops = await parts.evaluateAll((fields: Element[]) =>
      fields.map((field) => field.getBoundingClientRect().top),
    );
    expect(new Set(tops).size).toBe(1);
  }
});
