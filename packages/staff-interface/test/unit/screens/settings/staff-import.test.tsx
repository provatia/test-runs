/** Entering staff members from a list, and the links it gives. */
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as SETTINGS } from "../../../../src/locales/settings/english.ts";
import { IdentityAsking } from "../../../../src/screens/identity/asking.tsx";
import { ImportStaffMembers } from "../../../../src/screens/settings/staff-members/import.tsx";
import {
  answerRequests,
  buttonOf,
  giveList,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const WORDS = SETTINGS.staffImport;

/** The screen, once a list of one person is chosen on it. */
async function withList() {
  const { host } = showScreen(
    <main>
      <ImportStaffMembers />
      <IdentityAsking />
    </main>,
  );
  giveList(
    host,
    'Name;Email address;Roles\nBudi Santoso;budi@example.org;"Marker; author"\n',
    "staff.csv",
  );
  await shownButton(host, WORDS.import(1));
  return host;
}

test("roles are taken by their names, new links are asked for, and an import that gives none saves no file", async () => {
  const saving = vi.spyOn(HTMLAnchorElement.prototype, "click");
  onTestFinished(() => saving.mockRestore());
  const requests = answerRequests(
    () =>
      new Response(
        "name,email_address,roles,examination,room,invitation_link,expires_at\r\n",
      ),
  );
  const host = await withList();
  host.querySelector<HTMLInputElement>("[type=checkbox]")?.click();
  await userEvent.click(buttonOf(host, WORDS.import(1)));
  await expect.poll(() => host.textContent).toContain(WORDS.noLinks);
  expect(saving).not.toHaveBeenCalled();
  const sent = vi.mocked(window).fetch.mock.calls[0]?.[1]?.body as Blob;
  expect(await sent.text()).toBe(
    "name,email_address,roles,examination,room\r\nBudi Santoso,budi@example.org,marker;author,,\r\n",
  );
  expect(requests()).toEqual(["/v1/staff-members/import?new_links=true"]);
});

test("an import that asks who enters the list says what for", async () => {
  answerRequests(() =>
    Response.json(
      { status: 403, code: "confirmation_required" },
      { status: 403, headers: { "Content-Type": "application/problem+json" } },
    ),
  );
  const host = await withList();
  await userEvent.click(buttonOf(host, WORDS.import(1)));
  await expect
    .poll(() => document.querySelector("dialog:modal")?.textContent)
    .toContain(WORDS.confirmTitle);
});
