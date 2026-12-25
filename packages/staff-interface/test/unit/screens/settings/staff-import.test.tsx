import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as SETTINGS } from "../../../../src/locales/settings/english.ts";
import { IdentityAsking } from "../../../../src/screens/identity/asking.tsx";
import { ImportStaffMembers } from "../../../../src/screens/settings/staff-members/import.tsx";
import {
  answerRequests,
  buttonOf,
  chooseFile,
  showScreen,
} from "../../../support.tsx";

const WORDS = SETTINGS.staffImport;

test("new links are asked for once, an import that gives none saves no file, and one that asks who imports says what for", async () => {
  const saving = vi.spyOn(HTMLAnchorElement.prototype, "click");
  onTestFinished(() => {
    saving.mockRestore();
  });
  const refused = Response.json(
    {
      type: "about:blank",
      title: "",
      status: 403,
      code: "confirmation_required",
    },
    { status: 403, headers: { "Content-Type": "application/problem+json" } },
  );
  const answers = [
    ...Array.from(
      { length: 2 },
      () =>
        new Response(
          "name,email_address,roles,examination,room,invitation_link,expires_at\r\n",
        ),
    ),
    refused,
  ];
  const requests = answerRequests(() => answers.shift());
  const { host } = showScreen(
    <main>
      <ImportStaffMembers />
      <IdentityAsking />
    </main>,
  );
  const submit = buttonOf(host, ENGLISH.files.import);
  const newLinks = host.querySelector<HTMLInputElement>("[type=checkbox]");
  newLinks?.click();
  await chooseFile(submit, "staff.csv");
  await userEvent.click(submit);
  await expect.poll(() => host.textContent).toContain(WORDS.noLinks);
  expect(newLinks?.checked).toBe(false);
  await chooseFile(submit, "staff.csv");
  await userEvent.click(submit);
  await expect
    .poll(requests)
    .toEqual([
      "/v1/staff-members/import?new_links=true",
      "/v1/staff-members/import",
    ]);
  await expect.poll(() => host.textContent).toContain(WORDS.noLinks);
  expect(saving).not.toHaveBeenCalled();

  await chooseFile(submit, "staff.csv");
  await userEvent.click(submit);
  await expect
    .poll(() => document.querySelector("dialog:modal")?.textContent)
    .toContain(WORDS.confirmTitle);
});
