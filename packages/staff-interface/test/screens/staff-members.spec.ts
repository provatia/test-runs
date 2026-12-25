import { expect, type Page } from "@playwright/test";
import type {
  InvitedStaffMember,
  StaffMember,
} from "@provatia/platform-client";
import { reach } from "@provatia/platform-testing/screen-check";
import { enrollWithLink } from "@provatia/platform-testing/staff-members";
import { asStaff } from "@provatia/platform-testing/staff-session";
import { readFile } from "node:fs/promises";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import {
  checkScreen,
  DATA,
  importMarkedPackage,
  LANGUAGES,
  publishedExamination,
  administratorTest as test,
  toastOf,
  uniqueEmailAddress,
} from "./support.ts";

/** The link of a page of sign-in links, whose fragment is its secret. */
const SIGN_IN_LINK = /^http:\/\/127\.0\.0\.1:\d+\/(invitation|reset)#org_\S+$/;

/** The English words of the staff members' screens. */
const WORDS = SETTINGS.staffMembers;

/** A name no other test gives a staff member. */
function uniqueName(): string {
  return `Budi Santoso ${crypto.randomUUID().slice(0, 8)}`;
}

/** Adds the marker `name` on the form at `/settings/staff-members/new`. */
async function addMarker(page: Page, name: string): Promise<void> {
  await page.goto("/settings/staff-members/new");
  await page.getByRole("textbox", { name: WORDS.name }).fill(name);
  await page
    .getByRole("textbox", { name: WORDS.emailAddress })
    .fill(uniqueEmailAddress());
  await page
    .getByRole("checkbox", { name: ENGLISH.roleNames.marker })
    .press(" ");
  await page.getByRole("button", { name: WORDS.submit }).press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    WORDS.addedTitle(name),
  );
}

for (const { browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a staff member is added, changed, reset, deactivated, and activated with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      const words = strings.staffMembers;
      const names = strings.roleNames;
      const name = uniqueName();
      const data = [
        ...Object.values(DATA),
        SIGN_IN_LINK,
        // Names of roles, joined.
        new RegExp(`^(${Object.values(names).join("|")})(, .+)?$`),
      ];
      await page.goto("/settings/staff-members");
      const heading = page.getByRole("heading", { level: 1 });
      await expect(heading).toHaveText(words.title);
      await expect(page.getByRole("list", { name: words.title })).toBeVisible();
      await checkScreen(page, strings, data);

      await reach(page, page.getByRole("link", { name: words.add }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(words.add);
      await expect(heading).toBeFocused();
      await reach(page, page.getByRole("button", { name: words.submit }));
      await page.keyboard.press("Enter");
      // Nothing is entered, so every field is refused, and the first has
      // the focus.
      await expect(page.locator(".provatia-field-error")).toHaveText([
        words.rules["/display_name"],
        words.rules["/email_address"],
        words.rules["/roles"],
      ]);
      await expect(
        page.getByRole("textbox", { name: words.name }),
      ).toBeFocused();
      await checkScreen(page, strings, data);

      await page.keyboard.type(name);
      await page.keyboard.press("Tab");
      await page.keyboard.type(uniqueEmailAddress());
      await reach(page, page.getByRole("checkbox", { name: names.marker }));
      await page.keyboard.press(" ");
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(words.addedTitle(name));
      await expect(heading).toBeFocused();
      await checkScreen(page, strings, data);

      await reach(
        page,
        page.getByRole("main").getByRole("link", { name: words.title }),
      );
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(words.title);
      await reach(page, page.getByRole("link", { name }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(name);
      await checkScreen(page, strings, data);

      await reach(page, page.getByRole("textbox", { name: words.name }));
      await page.keyboard.press("ArrowRight");
      await page.keyboard.type(" baru");
      await reach(page, page.getByRole("checkbox", { name: names.author }));
      await page.keyboard.press(" ");
      await reach(page, page.getByRole("button", { name: strings.save }));
      await page.keyboard.press("Enter");
      await expect(toastOf(page)).toContainText(strings.saved);
      await expect(heading).toHaveText(`${name} baru`);

      await reach(page, page.getByRole("button", { name: words.reset }));
      await page.keyboard.press("Enter");
      const dialog = page.getByRole("alertdialog");
      await expect(dialog).toHaveAccessibleName(
        words.resetTitle(`${name} baru`),
      );
      await checkScreen(page, strings, data);
      await reach(page, dialog.getByRole("button", { name: words.reset }));
      await page.keyboard.press("Enter");
      await expect(
        page.getByRole("group", { name: words.resetLink }).locator("code"),
      ).toHaveText(SIGN_IN_LINK);
      await checkScreen(page, strings, data);

      await reach(page, page.getByRole("button", { name: words.deactivate }));
      await page.keyboard.press("Enter");
      await reach(page, dialog.getByRole("button", { name: words.deactivate }));
      await page.keyboard.press("Enter");
      await expect(
        page.getByText(words.signInDeactivated, { exact: true }),
      ).toBeVisible();
      await checkScreen(page, strings, data);
      // The button that deactivated them, which keeps the focus.
      const activate = page.getByRole("button", { name: words.activate });
      await expect(activate).toBeFocused();
      await reach(page, activate);
      await page.keyboard.press("Enter");
      await expect(
        page.getByRole("button", { name: words.deactivate }),
      ).toBeVisible();
    });

    /** platform/staff-interface/settings#Staff members imported */
    test("staff members are imported, and their links saved twice, with the keyboard alone, passing the screen check", async ({
      page,
    }) => {
      const { staffImport: words, csvImport } = strings;
      await page.goto("/settings/staff-members");
      await reach(page, page.getByRole("link", { name: csvImport.title }));
      await page.keyboard.press("Enter");
      const heading = page.getByRole("heading", { level: 1 });
      await expect(heading).toHaveText(csvImport.title);
      const example = await page.locator(".staff-document").textContent();
      const data = [
        ...Object.values(DATA),
        (example ?? "").trim(),
        "staff.csv",
        // The words of the file, and the API's of a fault.
        /^[a-z]+$/,
        /^must name one or more of /,
      ];
      /** Chooses a file of `rows` in the file chooser, and sends it. */
      const send = async (...rows: readonly string[]) => {
        await reach(
          page,
          page.getByRole("button", { name: strings.files.choose }),
        );
        const chooser = page.waitForEvent("filechooser");
        await page.keyboard.press("Enter");
        const lines = ["name,email_address,roles,examination,room", ...rows];
        await (
          await chooser
        ).setFiles({
          name: "staff.csv",
          mimeType: "text/csv",
          buffer: Buffer.from(lines.join("\n")),
        });
        await reach(
          page,
          page.getByRole("button", { name: strings.files.import, exact: true }),
        );
        await page.keyboard.press("Enter");
      };
      const rows = Array.from(
        { length: 3 },
        () => `${uniqueName()},${uniqueEmailAddress()},marker,,`,
      );

      await send(...rows, `${uniqueName()},${uniqueEmailAddress()},proctor,,`);
      const faults = page.getByRole("table", { name: csvImport.faults });
      await expect(faults.getByRole("row").nth(1)).toContainText(/^4roles/);
      await checkScreen(page, strings, data);

      const saved = page.waitForEvent("download");
      // Two rows of one person, who has one link.
      await send(...rows, rows[0] ?? "");
      const file = await saved;
      expect(file.suggestedFilename()).toBe(`${words.linksFile}.csv`);
      const text = await readFile(await file.path(), "utf8");
      const links = text.match(/http:[^,]+/g) ?? [];
      expect(links).toHaveLength(4);
      for (const link of links) {
        expect(link).toMatch(SIGN_IN_LINK);
      }
      const notice = page.getByRole("status").filter({ hasText: /\b3\b/ });
      await expect(notice).toBeVisible();
      await checkScreen(page, strings, data);

      const again = page.getByRole("button", { name: words.saveAgain });
      const savedAgain = page.waitForEvent("download");
      await reach(page, again);
      await page.keyboard.press("Enter");
      expect(await readFile(await (await savedAgain).path(), "utf8")).toBe(
        text,
      );

      await reach(page, page.getByRole("link", { name: words.toList }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(strings.staffMembers.title);
      await page.goBack();
      await expect(heading).toHaveText(csvImport.title);
      await expect(again).toHaveCount(0);
    });

    /**
     * platform/staff-interface/actions#Removing the name of someone who left
     * platform/staff-interface/settings#Former staff member in the audit trail
     */
    test("the name and address of a staff member who left are removed with the keyboard alone, and every screen then names them alike and offers no change", async ({
      page,
    }) => {
      const { staffMembers: words, auditTrail } = strings;
      const name = uniqueName();
      const address = uniqueEmailAddress();
      const invited = await asStaff<InvitedStaffMember>(
        "POST",
        "/v1/staff-members",
        { email_address: address, display_name: name, roles: ["marker"] },
      );
      const { id } = invited.staff_member;
      // What they did themselves, which the trail tells of.
      await enrollWithLink(new URL(invited.invitation_link ?? ""), address);
      await asStaff("POST", `/v1/staff-members/${id}/deactivation`);
      const former = strings.formerStaffMember(id.slice(-4));
      const data = Object.values(DATA);
      const heading = page.getByRole("heading", { level: 1 });
      const dialog = page.getByRole("alertdialog");
      const ask = async () => {
        await reach(page, page.getByRole("button", { name: words.removeName }));
        await page.keyboard.press("Enter");
        await expect(dialog).toHaveAccessibleName(words.removeNameTitle(name));
      };

      const rows = page
        .getByRole("list", { name: auditTrail.title })
        .getByRole("listitem");
      const actors = rows.getByRole("link");

      await page.goto(`/settings/audit-trail?actor=${id}`);
      await expect(actors).toHaveText([name, name, name, name]);
      await reach(page, actors.first());
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(name);
      await ask();
      await expect(dialog).toContainText(words.removeNameConsequences(former));
      await checkScreen(page, strings, data);
      await reach(page, dialog.getByRole("button", { name: strings.cancel }));
      await page.keyboard.press("Enter");
      await expect(dialog).toHaveCount(0);
      const kept = await asStaff<StaffMember>("GET", `/v1/staff-members/${id}`);
      expect(kept.display_name).toBe(name);

      await ask();
      await reach(page, dialog.getByRole("button", { name: words.removeName }));
      await page.keyboard.press("Enter");
      await expect(toastOf(page)).toContainText(words.nameRemoved);
      await expect(heading).toHaveText(former);
      await expect(heading).toBeFocused();
      const main = page.getByRole("main");
      await expect(main).toContainText(words.signInFormer);
      await expect(main).not.toContainText(address);
      await expect(main.getByRole("textbox")).toHaveCount(0);
      const more = main.getByRole("button");
      await expect(more).toHaveText([strings.more]);
      await checkScreen(page, strings, data);

      await reach(page, more);
      await page.keyboard.press("Enter");
      await reach(page, page.getByRole("link", { name: auditTrail.ofActor }));
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(auditTrail.title);
      await expect(rows).toContainText([
        auditTrail.actions["staff.set_password"],
        auditTrail.actions["staff.start_enrollment"],
        auditTrail.actions["staff.enroll"],
        auditTrail.actions["staff.sign_in"],
      ]);
      await expect(actors).toHaveText([former, former, former, former]);
      await reach(page, actors.first());
      await page.keyboard.press("Enter");
      await expect(heading).toHaveText(former);

      await page.goto("/settings/staff-members");
      await expect(page.getByRole("link", { name: former })).toBeVisible();
    });
  });
}

test("a staff member's email address in use is refused, and what was entered stays", async ({
  page,
}) => {
  const emailAddress = uniqueEmailAddress();
  for (const name of ["Budi Santoso", "Citra Lestari"]) {
    await page.goto("/settings/staff-members/new");
    await page.getByRole("textbox", { name: WORDS.name }).fill(name);
    await page
      .getByRole("textbox", { name: WORDS.emailAddress })
      .fill(emailAddress);
    await page
      .getByRole("checkbox", { name: ENGLISH.roleNames.author })
      .press(" ");
    await page.getByRole("button", { name: WORDS.submit }).press("Enter");
    if (name === "Budi Santoso") {
      await expect(page.getByRole("heading", { level: 1 })).toHaveText(
        WORDS.addedTitle(name),
      );
    }
  }
  await expect(
    page.getByRole("textbox", { name: WORDS.emailAddress }),
  ).toHaveAccessibleDescription(ENGLISH.problems.email_address_in_use);
  await expect(page.getByRole("textbox", { name: WORDS.name })).toHaveValue(
    "Citra Lestari",
  );
  await expect(
    page.getByRole("checkbox", { name: ENGLISH.roleNames.author }),
  ).toBeChecked();
});

test("a request whose answer is lost is repeated under its idempotency key, and the screen says the link is", async ({
  page,
}) => {
  const name = uniqueName();
  const keys: (string | undefined)[] = [];
  await page.route("**/v1/staff-members", async (route) => {
    if (route.request().method() !== "POST") {
      await route.fallback();
      return;
    }
    keys.push(route.request().headers()["idempotency-key"]);
    if (keys.length === 1) {
      // The platform carries the request out, and its answer is lost.
      await route.fetch();
      await route.abort();
    } else {
      await route.fallback();
    }
  });
  await page.goto("/settings/staff-members/new");
  await page.getByRole("textbox", { name: WORDS.name }).fill(name);
  await page
    .getByRole("textbox", { name: WORDS.emailAddress })
    .fill(uniqueEmailAddress());
  await page
    .getByRole("checkbox", { name: ENGLISH.roleNames.marker })
    .press(" ");
  await page.getByRole("button", { name: WORDS.submit }).press("Enter");
  await expect(page.getByRole("alert")).toHaveText(ENGLISH.unavailable);
  await page.getByRole("button", { name: WORDS.submit }).press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    WORDS.addedTitle(name),
  );
  await expect(page.getByRole("alert")).toHaveText(WORDS.invitationLost);
  expect(keys[0]).toBeDefined();
  expect(keys).toEqual([keys[0], keys[0]]);
});

test("the invitation link is copied whole, and no screen shows it once the administrator leaves", async ({
  page,
  context,
}) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const name = uniqueName();
  await addMarker(page, name);
  const link = (await page.locator("code").textContent()) ?? "";
  expect(link).toMatch(SIGN_IN_LINK);
  await page
    .getByRole("button", { name: ENGLISH.handover.copyLink })
    .press("Enter");
  await expect(
    page.getByRole("status").filter({ hasText: ENGLISH.handover.copied }),
  ).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(link);

  const secret = link.split("#")[1] ?? "";
  await page.getByRole("main").getByRole("link", { name: WORDS.title }).click();
  await page.getByRole("link", { name }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(name);
  expect(await page.content()).not.toContain(secret);
  await page.goBack();
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(WORDS.add);
  expect(await page.content()).not.toContain(secret);
});

test("an assignment to a closed examination is named by its title, and the screen reads no closed examination else", async ({
  page,
}) => {
  const { id, title } = await publishedExamination(
    await importMarkedPackage(),
    1,
  );
  await asStaff("POST", `/v1/examinations/${id}/close`);
  const { staff_member: member } = await asStaff<InvitedStaffMember>(
    "POST",
    "/v1/staff-members",
    {
      email_address: uniqueEmailAddress(),
      display_name: uniqueName(),
      roles: ["invigilator"],
    },
  );
  await asStaff("PATCH", `/v1/staff-members/${member.id}`, {
    assignments: [{ examination: id, room: null }],
  });
  const lists: string[] = [];
  page.on("request", (request) => {
    const { pathname, search } = new URL(request.url());
    if (pathname === "/v1/examinations") {
      lists.push(search);
    }
  });

  await page.goto(`/settings/staff-members/${member.id}`);
  const words = SETTINGS.staffMembers;
  await expect(
    page.getByText(words.assignment(title, words.everyRoom), { exact: true }),
  ).toBeVisible();
  expect(lists.toSorted()).toEqual(["?state=draft", "?state=published"]);
});

/** platform/staff-interface/candidates#Mistyped address of a staff member */
test("the email address of a staff member is changed beside their name", async ({
  page,
}) => {
  const name = uniqueName();
  await addMarker(page, name);
  await page.goto("/settings/staff-members");
  await page.getByRole("link", { name }).press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(name);
  const address = uniqueEmailAddress();
  const field = page.getByRole("textbox", { name: WORDS.emailAddress });
  await field.fill("ani");
  await field.press("Enter");
  await expect(page.locator(".provatia-field-error")).toHaveText([
    WORDS.rules["/email_address"],
  ]);
  await field.fill(address);
  await field.press("Enter");
  await expect(toastOf(page)).toContainText(ENGLISH.saved);
  await expect(page.getByText(address, { exact: true })).toBeVisible();
});
