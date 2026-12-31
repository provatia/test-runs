/** The list of staff members, and what the page of one asks before a change. */
import type { Me, StaffMember } from "@provatia/platform-client";
import { expect, test } from "vitest";
import { page } from "vitest/browser";

import { ENGLISH as SETTINGS } from "../../../../src/locales/settings/english.ts";
import { IdentityAsking } from "../../../../src/screens/identity/asking.tsx";
import { StaffMembers } from "../../../../src/screens/settings/staff-members/list.tsx";
import { StaffMemberScreen } from "../../../../src/screens/settings/staff-members/staff-member.tsx";
import {
  answerRequests,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { roomWith } from "../examinations/support.ts";

const WORDS = SETTINGS.staffMembers;

/** A staff member who left. */
const SITI: StaffMember = {
  id: "stf_2",
  display_name: "Siti Aminah",
  email_address: "siti@example.org",
  roles: ["marker"],
  assignments: [],
  active: false,
  enrolled: true,
  sign_in_link: null,
  created_at: "2026-12-01T00:00:00Z",
};

/** The administrator who reads the pages. */
const ANI = {
  id: "stf_1",
  scopes: ["staff:write"],
} as unknown as Me;

/** platform/staff-interface/settings#Staff member of a large organisation */
test("a staff member is sought by the start of their name or address, and the list says when nobody's is", async () => {
  const asked = answerRequests((path) => ({
    data: path.includes("starts_with=sit") ? [SITI] : [],
  }));
  const { host } = showScreen(<StaffMembers />);
  const field = page.getByRole("searchbox", { name: WORDS.startsWith });
  await field.fill(" sit ");
  await expect.poll(() => host.textContent).toContain(SITI.display_name);
  expect(asked().at(-1)).toContain("/v1/staff-members?starts_with=sit");

  await field.fill("x");
  await expect.poll(() => host.textContent).toContain(WORDS.noMatch);
  expect(host.textContent).not.toContain(SITI.display_name);
});

test("an activation that asks who the administrator is says whom it activates", async () => {
  answerRequests((path) =>
    path.endsWith("/activation")
      ? refused(403, "confirmation_required")
      : path === `/v1/staff-members/${SITI.id}`
        ? SITI
        : { data: [] },
  );
  const { host } = showScreen(
    <main>
      <StaffMemberScreen id={SITI.id} me={ANI} onMeChanged={() => undefined} />
      <IdentityAsking />
    </main>,
  );
  press(await shownButton(host, WORDS.activate));
  await expect
    .poll(() => document.querySelector("dialog:modal")?.textContent)
    .toContain(WORDS.activateTitle("Siti Aminah"));
});

/** platform/staff-interface/examinations#Room of an assignment */
test("a room of an assignment is chosen among those of the examination, and another left empty is refused, since it would assign every room", async () => {
  const mars = {
    id: "exm_1",
    title: "Mars",
    opens_at: "2027-01-11T02:00:00Z",
    rooms: [roomWith("Lab 2", 20), roomWith("Lab 3", 20)],
  };
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
    }
    return path.endsWith("/examinations/exm_1")
      ? mars
      : path.includes("/examinations")
        ? { data: path.includes("draft") ? [mars] : [] }
        : { ...SITI, active: true };
  });
  const { host } = showScreen(
    <main>
      <StaffMemberScreen id={SITI.id} me={ANI} onMeChanged={() => undefined} />
    </main>,
  );
  const select = (label: string) => page.getByRole("combobox", { name: label });
  const optionsOf = (label: string) =>
    [...(select(label).element() as HTMLSelectElement).options].map(
      ({ text }) => text,
    );
  await expect.poll(() => optionsOf(WORDS.examination)).toHaveLength(2);
  await select(WORDS.examination).selectOptions("exm_1");
  await expect
    .poll(() => optionsOf(WORDS.room))
    .toEqual([WORDS.wholeExamination, "Lab 2", "Lab 3", WORDS.otherRoom]);
  await select(WORDS.room).selectOptions(WORDS.otherRoom);
  press(await shownButton(host, WORDS.assign));
  await expect.poll(() => host.textContent).toContain(WORDS.otherRoomRule);
  expect(sent).toEqual([]);
  await select(WORDS.room).selectOptions("Lab 3");
  press(await shownButton(host, WORDS.assign));
  await expect
    .poll(() => sent)
    .toEqual([{ assignments: [{ examination: "exm_1", room: "Lab 3" }] }]);
});
