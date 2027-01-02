import { expect, type Locator, type Page } from "@playwright/test";
import type {
  CandidateRecord,
  InvitedStaffMember,
  IssuedCredential,
} from "@provatia/platform-client";
import {
  answerAndEnd,
  enter,
  ESSAY,
  start,
} from "@provatia/platform-testing/candidates";
import { reach } from "@provatia/platform-testing/screen-check";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH as CANDIDATES } from "../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import { ENGLISH as ITEM_BANK } from "../../src/locales/item-bank/english.ts";
import { ENGLISH as SETTINGS } from "../../src/locales/settings/english.ts";
import {
  importMarkedPackage,
  markedDraft,
  publishedExamination,
  sitExamination,
  administratorTest as test,
  testTitled,
  toastOf,
  uniqueEmailAddress,
  uniqueMark,
  untilCompleted,
} from "./support.ts";

/** An action that cannot be undone, on something made for the test. */
interface Action {
  /** The screen that offers it. */
  readonly screen: string;
  /** What its button shows. */
  readonly label: string;
  /** Whether the button stands among what is seldom done. */
  readonly isSeldom?: boolean;
  /** What the dialog is called, which names the action and its object. */
  readonly title: string;
  /** What the dialog says the action does. */
  readonly consequences: string;
  /** What the field of the dialog that asks for a reason is called. */
  readonly reason?: string;
  /** The request that carries it out. */
  readonly request: {
    readonly method: "DELETE" | "POST";
    readonly path: string;
  };
}

/** A name of its own, of those the screen checks of the lists know. */
function uniqueName(): string {
  return `Citra Lestari ${uniqueMark()}`;
}

/**
 * Each action the requirement names, prepared through the API, by the name
 * of its test. `publicUrl` is where a candidate enters.
 */
const ACTIONS: Readonly<
  Record<string, (publicUrl: string) => Promise<Action>>
> = {
  "ending a candidate's attempt": async (publicUrl) => {
    const { id, codes } = await publishedExamination(
      await importMarkedPackage(),
      1,
    );
    const [code] = codes;
    const entry = `/v1/examinations/${id}/entries/${code?.entry ?? ""}`;
    const token = await enter(publicUrl, code?.access_code ?? "");
    await asStaff("POST", `${entry}/admission`);
    await start(publicUrl, token);
    const words = EXAMINATIONS.invigilation;
    return {
      screen: `/examinations/${id}/invigilation/${code?.entry ?? ""}`,
      label: words.end,
      title: words.endTitle(code?.name ?? ""),
      consequences: words.endConsequences,
      reason: EXAMINATIONS.moves.reason,
      request: { method: "POST", path: `${entry}/termination` },
    };
  },
  "closing an examination": async () => {
    const { id, title } = await publishedExamination(
      await importMarkedPackage(),
      1,
    );
    const words = EXAMINATIONS.examinations;
    return {
      screen: `/examinations/${id}`,
      label: words.close,
      isSeldom: true,
      title: words.closeTitle(title),
      consequences: words.closeConsequences,
      request: { method: "POST", path: `/v1/examinations/${id}/close` },
    };
  },
  "releasing results": async (publicUrl) => {
    const { id, title, codes } = await publishedExamination(
      await importMarkedPackage(),
      1,
    );
    const path = `/v1/examinations/${id}`;
    await sitExamination(publicUrl, id, codes[0], {});
    await untilCompleted(id, 1);
    await asStaff("POST", `${path}/close`);
    const words = EXAMINATIONS.results;
    return {
      screen: `/examinations/${id}/results`,
      label: words.release(1),
      title: words.releaseTitle(1, title),
      consequences: words.releaseConsequences(0, 0),
      request: { method: "POST", path: `${path}/release` },
    };
  },
  "erasing a candidate record": async () => {
    const name = uniqueName();
    const reference = uniqueMark();
    const { id } = await asStaff<CandidateRecord>(
      "POST",
      "/v1/candidate-records",
      { name, reference },
    );
    const words = CANDIDATES;
    return {
      screen: `/candidates/${id}`,
      label: words.erase,
      isSeldom: true,
      title: words.eraseTitle(name, reference),
      consequences: words.eraseConsequences,
      request: { method: "DELETE", path: `/v1/candidate-records/${id}` },
    };
  },
  "deleting an examination": async () => {
    const mark = await importMarkedPackage();
    const { id, title } = await markedDraft(mark);
    const words = EXAMINATIONS.examinations;
    return {
      screen: `/examinations/${id}`,
      label: words.delete,
      isSeldom: true,
      title: words.deleteTitle(title),
      consequences: words.deleteDraftConsequences(0),
      request: { method: "DELETE", path: `/v1/examinations/${id}` },
    };
  },
  "deleting content": async () => {
    const title = `${await importMarkedPackage()} Mars examination`;
    const { id, version } = await testTitled(title);
    const words = ITEM_BANK.itemBank;
    return {
      screen: `/item-bank/${id}`,
      label: words.delete,
      isSeldom: true,
      title: words.deleteTitle(title),
      consequences: words.deleteConsequences(version),
      request: { method: "DELETE", path: `/v1/content/${id}` },
    };
  },
  "deactivating a staff member": async () => {
    const name = uniqueName();
    const { staff_member: member } = await asStaff<InvitedStaffMember>(
      "POST",
      "/v1/staff-members",
      {
        display_name: name,
        email_address: uniqueEmailAddress(),
        roles: ["marker"],
      },
    );
    const words = SETTINGS.staffMembers;
    return {
      screen: `/settings/staff-members/${member.id}`,
      label: words.deactivate,
      title: words.deactivateTitle(name),
      consequences: words.deactivateConsequences,
      request: {
        method: "POST",
        path: `/v1/staff-members/${member.id}/deactivation`,
      },
    };
  },
  "revoking a platform credential": async () => {
    const name = uniqueName();
    const { platform_credential: credential } = await asStaff<IssuedCredential>(
      "POST",
      "/v1/platform-credentials",
      {
        name,
        scopes: ["events:read"],
      },
    );
    const words = SETTINGS.platformCredentials;
    return {
      screen: `/settings/platform-credentials/${credential.id}`,
      label: words.revoke,
      title: words.revokeTitle(name),
      consequences: words.revokeConsequences,
      request: {
        method: "POST",
        path: `/v1/platform-credentials/${credential.id}/revocation`,
      },
    };
  },
};

/** The requests of `page` that change something, as they are made. */
function changes(page: Page): string[] {
  const made: string[] = [];
  page.on("request", (request) => {
    if (
      ["DELETE", "PATCH", "POST", "PUT"].includes(request.method()) &&
      new URL(request.url()).pathname.startsWith("/v1/")
    ) {
      made.push(`${request.method()} ${new URL(request.url()).pathname}`);
    }
  });
  return made;
}

for (const [name, prepare] of Object.entries(ACTIONS)) {
  test(`${name} names what it does and to what, and waits for a second choice`, async ({
    page,
    baseURL,
  }) => {
    const { screen, label, isSeldom, title, consequences, reason, request } =
      await prepare(baseURL ?? "");
    const made = changes(page);
    await page.goto(screen);
    const button = page.getByRole("button", { name: label, exact: true });
    const dialog = page.getByRole("alertdialog");
    const more = page.getByRole("button", { name: ENGLISH.more, exact: true });
    const press = async (control: Locator) => {
      await reach(page, control);
      await page.keyboard.press("Enter");
    };
    const ask = async () => {
      if (isSeldom === true) {
        await press(more);
      }
      await press(button);
    };

    await ask();
    await expect(dialog).toHaveAccessibleName(title);
    await expect(dialog).toContainText(consequences);
    await press(dialog.getByRole("button", { name: ENGLISH.cancel }));
    await expect(dialog).toHaveCount(0);
    expect(made).toEqual([]);
    // The focus is back on what the staff member pressed.
    await expect(isSeldom === true ? more : button).toBeFocused();

    await ask();
    if (reason !== undefined) {
      await reach(page, dialog.getByLabel(reason));
      await page.keyboard.type("A second telephone on the desk");
    }
    const carriedOut = page.waitForResponse(
      (response) =>
        response.request().method() === request.method &&
        new URL(response.url()).pathname === request.path,
    );
    expect(made).toEqual([]);
    await press(dialog.getByRole("button", { name: label, exact: true }));
    expect((await carriedOut).ok()).toBe(true);
    expect(made).toEqual([`${request.method} ${request.path}`]);
  });
}

/** platform/staff-interface/actions#Releasing results */
test("a release of 29 final results of 30 states that 29 are released, that 1 is not, and that it cannot be withdrawn", async ({
  page,
  baseURL,
}) => {
  const publicUrl = baseURL ?? "";
  const { id, title, codes } = await publishedExamination(
    await importMarkedPackage(),
    30,
  );
  const path = `/v1/examinations/${id}`;
  const tokens = await Promise.all(
    codes.map((code) => enter(publicUrl, code.access_code)),
  );
  await asStaff("POST", `${path}/admission`);
  // The essay of the first awaits its mark; the others leave none.
  await Promise.all(
    tokens.map((token, index) =>
      answerAndEnd(publicUrl, token, index === 0 ? ESSAY : {}),
    ),
  );
  await untilCompleted(id, codes.length);
  await asStaff("POST", `${path}/close`);
  const words = EXAMINATIONS.results;
  await page.goto(`/examinations/${id}/results`);
  const release = words.release(29);
  await page.getByRole("button", { name: release }).press("Enter");

  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toHaveAccessibleName(`Release 29 results of ${title}?`);
  await expect(dialog).toContainText(
    "Candidates see their results at once, and a release cannot be taken back. 1 will not be released.",
  );
  await dialog.getByRole("button", { name: release }).press("Enter");
  await expect(toastOf(page)).toContainText(words.releasedNow(29));
  const { data } = await asStaff<{
    readonly data: readonly { readonly released_at?: string }[];
  }>("GET", `${path}/results`);
  expect(data.filter((entry) => entry.released_at !== undefined)).toHaveLength(
    29,
  );
});
