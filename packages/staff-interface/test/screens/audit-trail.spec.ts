import { expect } from "@playwright/test";
import { ESSAY } from "@provatia/platform-testing/candidates";
import { reach } from "@provatia/platform-testing/screen-check";
import {
  type ClockTime,
  clockTime,
  fillTime,
} from "@provatia/platform-testing/staff-screens";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import {
  checkScreen,
  DATA,
  importMarkedPackage,
  LANGUAGES,
  publishedExamination,
  sitExamination,
  administratorTest as test,
  uniqueEmailAddress,
} from "./support.ts";

/** The time zone the browsers of the tests are in. */
const TIME_ZONE = "Asia/Jakarta";

/** Issues a platform credential, and returns its name, which no other has. */
async function issueCredential(): Promise<string> {
  const name = `Audited ${crypto.randomUUID().slice(0, 8)}`;
  await asStaff("POST", "/v1/platform-credentials", {
    name,
    scopes: ["events:read"],
  });
  return name;
}

test.use({ timezoneId: TIME_ZONE });

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("the audit trail is limited and followed to a resource with the keyboard alone, passing the screen check", async ({
      page,
    }) => {
      const words = strings.auditTrail;
      const name = await issueCredential();
      const data = Object.values(DATA);
      await page.goto("/settings/audit-trail");
      const list = page.getByRole("list", { name: words.title });
      await expect(list).toBeVisible();
      await expect(page.getByRole("alert")).toHaveCount(0);
      await checkScreen(page, strings, data);

      await reach(page, page.getByRole("combobox", { name: words.action }));
      // Typing the start of a choice of a select chooses it.
      await page.keyboard.type(words.actions["platform_credential.issue"]);
      await expect(
        page.getByRole("combobox", { name: words.action }),
      ).toHaveValue("platform_credential.issue");
      const row = list.getByRole("listitem").filter({ hasText: name });
      await expect(row).toContainText(
        words.actions["platform_credential.issue"],
      );
      await checkScreen(page, strings, data);

      await reach(page, row.getByRole("link", { name }));
      await page.keyboard.press("Enter");
      await expect(page.getByRole("heading", { level: 1 })).toHaveText(name);
    });
  });
}

test("the trail of an actor is limited to some days, kept when the page is read again", async ({
  page,
}) => {
  const words = SETTINGS.auditTrail;
  const name = await issueCredential();
  const me = await asStaff<{ id: string }>("GET", "/v1/me");
  await page.goto(
    `/settings/audit-trail?actor=${me.id}&action=platform_credential.issue`,
  );
  const row = page
    .getByRole("list", { name: words.title })
    .getByRole("listitem")
    .filter({ hasText: name });
  await expect(row).toBeVisible();

  const dayOf = (instant: number) => {
    const { day, month, year } = clockTime(new Date(instant), TIME_ZONE);
    return { day, month, year };
  };
  const today = dayOf(Date.now());
  const limitTo = async (label: string, day: Partial<ClockTime>) => {
    await fillTime(page, label, day);
    await page.keyboard.press("Enter");
  };
  await limitTo(words.until, dayOf(Date.now() - 86_400_000));
  await expect(page.getByText(words.none)).toBeVisible();
  await page.reload();
  await expect(page.getByText(words.none)).toBeVisible();
  await limitTo(words.until, today);
  await expect(row).toBeVisible();
  await limitTo(words.from, today);
  await expect(row).toBeVisible();
});

/** platform/staff-interface/settings#Audit trail of the day */
test("the audit trail shows what happened on the day, and nothing older, in the first view, on a laptop and on a phone", async ({
  page,
}) => {
  await issueCredential();
  for (const viewport of [
    { width: 1280, height: 720 },
    { width: 390, height: 844 },
  ]) {
    await page.setViewportSize(viewport);
    await page.goto("/settings/audit-trail");
    const rows = page
      .getByRole("list", { name: SETTINGS.auditTrail.title })
      .getByRole("listitem");
    const third = await rows.nth(2).boundingBox();
    expect((third?.y ?? Infinity) + (third?.height ?? 0)).toBeLessThan(
      viewport.height,
    );
  }

  // By a platform whose clock shows the next day, none of it is of the day.
  const tomorrow = new Date(Date.now() + 86_400_000);
  await page.route("**/v1/**", async (route) => {
    const response = await route.fetch();
    const headers = { ...response.headers(), date: tomorrow.toUTCString() };
    await route.fulfill({ response, headers });
  });
  await page.goto("/settings/audit-trail");
  await expect(page.getByText(SETTINGS.auditTrail.none)).toBeVisible();
});

/** platform/staff-interface/accessibility#Audit trail on a computer a day ahead */
test("the audit trail shows the day of the platform on a computer whose clock is a day ahead", async ({
  page,
}) => {
  await issueCredential();
  await page.clock.setFixedTime(new Date(Date.now() + 86_400_000));
  await page.goto("/settings/audit-trail");
  await expect(
    page
      .getByRole("list", { name: SETTINGS.auditTrail.title })
      .getByRole("listitem")
      .first(),
  ).toBeVisible();
});

/** platform/staff-interface/settings#Examination changed by a colleague */
test("an examination, a candidate, and a staff member each lead to who changed them, and from there to the whole trail, and a result says it by itself", async ({
  page,
  baseURL,
}) => {
  const words = SETTINGS.auditTrail;
  const mark = await importMarkedPackage();
  const { id, candidates, codes } = await publishedExamination(mark, 1);
  const path = `/v1/examinations/${id}`;
  await sitExamination(baseURL ?? "", id, codes[0], ESSAY);
  const results = await asStaff<{
    data: { attempts: { attempt: string }[]; name: string }[];
  }>("GET", `${path}/results`);
  const attempt = results.data[0]?.attempts[0]?.attempt ?? "";
  const { title } = await asStaff<{ title: string }>("GET", path);
  const record = candidates[0];
  const { staff_member: member } = await asStaff<{
    staff_member: { id: string; display_name: string };
  }>("POST", "/v1/staff-members", {
    display_name: `Citra Lestari ${mark}`,
    email_address: uniqueEmailAddress(),
    roles: ["marker"],
  });
  const heading = page.getByRole("heading", { level: 1 });
  const rows = page
    .getByRole("list", { name: words.title })
    .getByRole("listitem");
  const link = page.getByRole("link", { name: ENGLISH.whoChanged });
  const more = page.getByRole("button", { name: ENGLISH.more, exact: true });

  await page.goto(`/examinations/${id}`);
  await more.press("Enter");
  await link.press("Enter");
  await expect(heading).toHaveText(words.changesTo(title));
  await expect(rows.first()).toContainText(words.actions["examination.create"]);
  await expect(
    rows.filter({ hasText: words.actions["examination.publish"] }),
  ).toHaveCount(1);
  // The records of others, such as of its candidates, are not among them.
  await expect(
    rows.filter({ hasText: words.actions["candidate.create"] }),
  ).toHaveCount(0);
  await expect(
    rows.filter({ hasText: words.actions["entry.admit"] }),
  ).toHaveCount(0);

  await page.goto(`/candidates/${record?.id ?? ""}`);
  await more.press("Enter");
  await link.press("Enter");
  await expect(heading).toHaveText(words.changesTo(record?.name ?? ""));
  await expect(rows).toHaveCount(1);

  // The result says by itself who made it what it is, and leads to what
  // happened while the candidate wrote.
  await page.goto(`/examinations/${id}/results/${attempt}`);
  await expect(heading).toHaveText(record?.name ?? "");
  await expect(link).toHaveCount(0);
  const { results: resultWords, incidents } = EXAMINATIONS;
  await expect(
    page.getByRole("list", { name: resultWords.history }),
  ).toContainText(resultWords.revisions.completion);
  await page.getByRole("link", { name: resultWords.whileWriting }).click();
  await expect(
    page.getByRole("heading", { name: incidents.entryRecord }),
  ).toBeVisible();

  await page.goto(`/settings/staff-members/${member.id}`);
  await more.press("Enter");
  await link.press("Enter");
  await expect(heading).toHaveText(words.changesTo(member.display_name));
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText(words.actions["staff.create"]);
  await page.getByRole("link", { name: words.everything }).press("Enter");
  await expect(heading).toHaveText(words.title);
  await expect(rows.nth(1)).toBeVisible();
});

test("the records of a deleted examination are still shown, under its identifier", async ({
  page,
}) => {
  const words = SETTINGS.auditTrail;
  const mark = await importMarkedPackage();
  const { id } = await publishedExamination(mark, 1);
  await asStaff("POST", `/v1/examinations/${id}/close`);
  await asStaff("DELETE", `/v1/examinations/${id}`);
  await page.goto(`/settings/audit-trail?resource=${id}`);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    words.changesTo(id),
  );
  await expect(
    page
      .getByRole("listitem")
      .filter({ hasText: words.actions["examination.delete"] }),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: ENGLISH.retry })).toHaveCount(
    0,
  );
});

test("a trail longer than a page is read a page at a time", async ({
  page,
}) => {
  const words = SETTINGS.auditTrail;
  // Each name of a group leaves a record, of which a page holds 100.
  const name = `Year 12 ${crypto.randomUUID().slice(0, 8)}`;
  const { id } = await asStaff<{ id: string }>("POST", "/v1/groups", { name });
  for (let renamed = 1; renamed <= 100; renamed += 1) {
    await asStaff("PATCH", `/v1/groups/${id}`, {
      name: `${name} ${String(renamed)}`,
    });
  }
  await page.goto(`/settings/audit-trail?resource=${id}`);
  const pages = page.getByRole("navigation", { name: "Pages of Audit trail" });
  const rows = page
    .getByRole("list", { name: words.title })
    .getByRole("listitem");
  await expect(pages.getByRole("status")).toHaveText("Page 1");
  await expect(rows).toHaveCount(100);
  await expect(rows.first()).toContainText(words.actions["group.create"]);
  await pages.getByRole("button", { name: "Next" }).press("Enter");
  await expect(pages.getByRole("status")).toHaveText("Page 2");
  await expect(rows).toHaveCount(1);
  await expect(pages.getByRole("button", { name: "Next" })).toBeFocused();
  await pages.getByRole("button", { name: "Previous" }).press("Enter");
  await expect(rows).toHaveCount(100);
});
