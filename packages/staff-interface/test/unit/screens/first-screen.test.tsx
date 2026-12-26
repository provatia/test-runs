/**
 * The focus on the screen a page loads with. The tests of a file share a page,
 * and one of a screen moved to would leave this one another page than it asks
 * for, so it stands alone.
 */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../src/locales/settings/english.ts";
import { AddStaffMember } from "../../../src/screens/settings/staff-members/add.tsx";
import { answerRequests, shownButton, showScreen } from "../../support.tsx";

test("the invitation link of a staff member added on the page's first screen takes the focus to its heading", async () => {
  const words = ENGLISH.staffMembers;
  answerRequests(() => ({
    staff_member: { id: "stf_ani", display_name: "Ani", sign_in_link: null },
    invitation_link: "https://example.org/invitation#secret",
  }));
  const { host } = showScreen(
    <main>
      <AddStaffMember />
    </main>,
  );
  const press = async (name: string) => {
    (await shownButton(host, name)).focus();
    await userEvent.keyboard("{Enter}");
  };
  const heading = () => host.querySelector("h1");
  expect(document.activeElement).toBe(document.body);

  await press(words.submit);
  await expect.poll(() => heading()?.textContent).toBe(words.addedTitle("Ani"));
  await expect.poll(() => document.activeElement).toBe(heading());

  await press(words.addAnother);
  await expect.poll(() => heading()?.textContent).toBe(words.add);
  await expect.poll(() => document.activeElement).toBe(heading());
});
