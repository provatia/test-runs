import type { ReactNode } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as NEEDS } from "../../../src/locales/access-needs/english.ts";
import { ENGLISH as CANDIDATES } from "../../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../src/locales/item-bank/english.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { CandidateRecordScreen } from "../../../src/screens/candidates/candidate-record.tsx";
import { ExaminationResults } from "../../../src/screens/examinations/results/examination-results.tsx";
import { ItemEntry } from "../../../src/screens/item-bank/assembly/item.tsx";
import { ItemBank } from "../../../src/screens/item-bank/list.tsx";
import { PreviewScreen } from "../../../src/screens/item-bank/preview.tsx";
import { PhotoSettings } from "../../../src/screens/settings/photos.tsx";
import { StaffMemberScreen } from "../../../src/screens/settings/staff-members/staff-member.tsx";
import { shownTime } from "../../../src/time/shown.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  refused,
  settle,
  shownButton,
  showScreen,
} from "../../support.tsx";

/** Ani, who prepares the examination `exm_1`. */
const MEMBER = {
  id: "stf_ani",
  email_address: "ani@example.org",
  display_name: "Ani",
  roles: ["invigilator"],
  active: true,
  enrolled: true,
  sign_in_link: null,
  assignments: [{ examination: "exm_1", room: null }],
  created_at: "2027-01-11T08:00:00Z",
};

/** A candidate with a photo and a PNP document. */
const RECORD = {
  id: "cnd_budi",
  candidate: "budi",
  reference: "2027-0042",
  name: "Budi",
  has_photo: true,
  pnp_document: "<access-for-all-pnp/>",
  access_needs: {
    breaks: true,
    interface_languages: [],
    active: [],
    offered: [],
  },
  other_needs: { stated: [], prohibited: [] },
  created_at: "2027-01-11T08:00:00Z",
};

/** Shows `content` where the shell does. */
function showMain(content: ReactNode): HTMLElement {
  return showScreen(<main>{content}</main>).host;
}

/** Presses the button named `name` once it is shown, as a keyboard does. */
async function pressFocused(host: HTMLElement, name: string): Promise<void> {
  const button = await shownButton(host, name);
  button.focus();
  press(button);
}

/** Presses the button of `name` and the one of the dialog that confirms it. */
async function confirm(host: HTMLElement, name: string): Promise<void> {
  await pressFocused(host, name);
  await expect.poll(() => document.querySelector("dialog")).not.toBeNull();
  // The dialog leaves out a press that comes as it opens.
  await drawn();
  settle();
  await pressFocused(document.querySelector("dialog") ?? host, name);
}

/** What has the focus: its tag and its text. */
const focused = () =>
  `${document.activeElement?.tagName ?? ""} ${document.activeElement?.textContent ?? ""}`;

test("turning photos off gives the focus to the heading", async () => {
  let retention: number | null = 30;
  const words = SETTINGS.photos;
  answerRequests(() => ({ photo_retention_days: retention }));
  const host = showMain(
    <PhotoSettings
      me={{ photos_held: true } as never}
      onMeChanged={() => undefined}
    />,
  );
  await shownButton(host, words.turnOff);
  retention = null;
  await confirm(host, words.turnOff);
  await expect.poll(() => host.textContent).toContain(words.notHeld);
  await expect.poll(focused).toBe(`H1 ${words.title}`);
});

test("removing a candidate's photo or access needs gives the focus to the heading", async () => {
  const words = CANDIDATES;
  let record: object = RECORD;
  answerRequests(() => record);
  const host = showMain(
    <CandidateRecordScreen
      id="cnd_budi"
      scopes={["candidates:write"]}
      arePhotosHeld
    />,
  );
  await shownButton(host, words.removePhoto);
  record = { ...RECORD, has_photo: false };
  await confirm(host, words.removePhoto);
  await expect.poll(() => host.textContent).toContain(words.noPhoto);
  await expect.poll(focused).toBe("H1 Budi");

  record = {
    ...RECORD,
    has_photo: false,
    pnp_document: null,
    access_needs: { ...RECORD.access_needs, breaks: false },
  };
  await pressFocused(host, NEEDS.remove);
  await expect.poll(() => host.textContent).toContain(NEEDS.none);
  await expect.poll(focused).toBe("H1 Budi");
});

/** platform/staff-interface/accessibility#Results released with the keyboard */
test("releasing the last results of an examination gives the focus to the heading", async () => {
  const words = EXAMINATIONS.results;
  let ready = ["ent_1", "ent_2"];
  answerRequests((path, body) => {
    if (body !== undefined) {
      const released = ready;
      ready = [];
      return { released };
    }
    return path.includes("/results")
      ? { data: [] }
      : path.endsWith("/release")
        ? {
            releasable: ready.length,
            releasable_entries: ready,
            not_final: 0,
            released: 2 - ready.length,
            results: 2,
            not_rescored: 0,
            keys_to_check: [],
            keys_unchecked: [],
            keys_counted: true,
            wrong_options_lead: false,
          }
        : { id: "exm_1", title: "Mars", state: "closed", replacements: [] };
  });
  const host = showMain(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  await confirm(host, words.release(2));
  await expect.poll(() => host.textContent).not.toContain(words.release(2));
  await expect.poll(focused).toBe(`H1 ${words.title}`);
});

test("removing an assignment of a staff member gives the focus to the heading, and keeps the room typed for another", async () => {
  const words = SETTINGS.staffMembers;
  let member: object = MEMBER;
  const mars = {
    id: "exm_1",
    title: "Mars",
    opens_at: "2027-01-11T02:00:00Z",
  };
  answerRequests((path) =>
    path.endsWith("/examinations/exm_1")
      ? { ...mars, rooms: [] }
      : path.includes("/examinations")
        ? { data: path.includes("draft") ? [mars] : [] }
        : member,
  );
  const host = showMain(
    <StaffMemberScreen
      id="stf_ani"
      me={{ id: "stf_budi" } as never}
      onMeChanged={() => undefined}
    />,
  );
  // Examinations of one title are told apart by when they open.
  const name = words.unassignOf(
    `${words.assignment("Mars", words.everyRoom)}, ${shownTime("2027-01-11T02:00:00Z", "en")}`,
  );
  await shownButton(host, name);
  const examination = host.querySelector("select");
  if (examination === null) {
    throw new Error("no choice of an examination");
  }
  await expect.poll(() => examination.textContent).toContain("Mars");
  await userEvent.selectOptions(examination, "exm_1");
  const typed = () =>
    [...host.querySelectorAll("input")].find(
      ({ labels }) => labels?.[0]?.textContent === words.room,
    );
  await expect.poll(typed).toBeDefined();
  const room = typed();
  if (room === undefined) {
    throw new Error("no field takes a room");
  }
  await userEvent.fill(room, "Lab 2");
  member = { ...MEMBER, assignments: [] };
  await pressFocused(host, name);
  await expect.poll(() => host.textContent).toContain(words.noAssignments);
  await expect.poll(focused).toBe("H1 Ani");
  expect(room.value).toBe("Lab 2");
});

test("ending the choice of items to export gives the focus to the heading", async () => {
  answerRequests((path) =>
    path.includes("kind=item")
      ? {
          data: [
            {
              id: "itm_1",
              kind: "item",
              qti_identifier: "mars",
              title: "Mars",
              version: 1,
              created_at: "2027-01-11T08:00:00Z",
            },
          ],
        }
      : { data: [] },
  );
  const host = showMain(<ItemBank />);
  await pressFocused(host, ENGLISH.more);
  await pressFocused(host, ITEM_BANK.itemBank.exportSome);
  await pressFocused(host, ENGLISH.cancel);
  await expect.poll(focused).toBe(`H1 ${ENGLISH.areas.itemBank}`);
});

test("an item moves to a section that is no question set, and giving up its move gives the focus back to the button that began it", async () => {
  const words = ITEM_BANK.assembly;
  const host = showMain(
    <ItemEntry
      item={{ key: "key", item: "itm_1", version: undefined }}
      placeOf={() => ({ section: 0, item: 0 })}
      content={undefined}
      name="Mars"
      sectionNames={[
        { name: "Planets", isQuestionSet: false },
        { name: "Words of the week", isQuestionSet: true },
        { name: "Moons", isQuestionSet: false },
      ]}
      isOfMany={false}
      members={[]}
      onChange={() => undefined}
      onMoved={() => undefined}
      onRemove={() => undefined}
    />,
  );
  const opener = words.moveItem(words.toSection, "Mars");
  await pressFocused(host, opener);
  expect(
    [...host.querySelectorAll("form option")].map((option) => [
      option.getAttribute("value"),
      option.textContent,
    ]),
  ).toEqual([
    ["0", "Planets"],
    ["2", "Moons"],
  ]);
  await pressFocused(host, ENGLISH.cancel);
  await expect.poll(() => host.querySelector("form")).toBeNull();
  expect(document.activeElement).toBe(buttonOf(host, opener));
});

test("a preview started again with its options and refused gives the focus to the heading", async () => {
  const words = ITEM_BANK.itemBank;
  let isRefused = false;
  answerRequests((path) =>
    path.endsWith("/description")
      ? { title: "Mars", declares_context: true }
      : isRefused
        ? refused(422, "content_not_deliverable")
        : { id: "prv_1", kernel_url: window.location.origin },
  );
  const host = showMain(<PreviewScreen id="itm_1" version={1} />);
  const player = () => host.querySelector(".staff-player");
  await expect.poll(player).not.toBeNull();
  press(buttonOf(host, words.previewOptions));
  await shownButton(host, words.previewStart);
  const environment = host.querySelector("[name=environment_identifier]");
  if (environment === null) {
    throw new Error("no field takes an environment identifier");
  }
  await userEvent.fill(environment, "room");
  press(buttonOf(host, words.previewStart));
  await expect.poll(player).not.toBeNull();
  isRefused = true;
  await pressFocused(host, words.previewAgain);
  await shownButton(host, words.previewStart);
  await expect.poll(focused).toBe(`H1 ${words.previewTitle("Mars")}`);
});
