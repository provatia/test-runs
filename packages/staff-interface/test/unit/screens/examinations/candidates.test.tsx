import { pressEnterAt } from "@provatia/browser-testing/keys";
import type { Entry, ExaminationInFull } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as CANDIDATES } from "../../../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationCandidates } from "../../../../src/screens/examinations/candidates.tsx";
import { NewExamination } from "../../../../src/screens/examinations/new.tsx";
import { Toasts } from "../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  groupOfOtherRooms,
  press,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The entry of `name` in `state`, admitted to `attempts` attempts. */
function entryOf(name: string, state: Entry["state"], attempts = 0): Entry {
  return {
    id: name,
    candidate_record: name,
    name,
    reference: name,
    state,
    attempt_count: attempts,
    attempt_open: false,
    room: null,
    created_at: "2027-01-11T08:00:00Z",
  };
}

/** platform/staff-interface/examinations#Score, part, and room of one candidate */
test("a row leads to the screen of its candidate, and says their room, the parts they chose, and the score the test needs, or that they have none", async () => {
  answerRequests((path) =>
    path.includes("/entries")
      ? {
          data: [
            {
              ...entryOf("Ani", "absent"),
              room: "Sabtu pagi",
              context_values: { CHOSEN: { list: { identifier: ["PSI"] } } },
              outcomes: { SKD: 412.5 },
            },
            entryOf("Budi", "absent"),
            { ...entryOf("Citra", "absent"), outcomes: { SKD: null } },
            entryOf("Dian", "withdrawn"),
          ],
        }
      : path.includes("/groups")
        ? { data: [] }
        : {
            ...DRAFT,
            state: "published",
            entries: 4,
            candidate_needs: {
              scores: [
                { identifier: "SKD", label: "Nilai SKD", number_type: "float" },
              ],
              parts: [
                { identifier: "PSI", title: "Psikotes", variable: "CHOSEN" },
              ],
            },
          },
  );
  const { host } = showScreen(
    <ExaminationCandidates id="exm_1" scopes={["examinations:write"]} />,
  );
  const rows = () => [...host.querySelectorAll("li")];
  await expect.poll(() => rows().length).toBe(4);
  expect(rows().map((row) => row.textContent)).toEqual([
    "AniAni, Sabtu pagi, Psikotes, not here yetNilai SKD: 412.5",
    `BudiBudi, not here yetNilai SKD: ${WORDS.noScoreYet}`,
    `CitraCitra, not here yetNilai SKD: ${WORDS.goesWithout}`,
    `DianDian, withdrawnNilai SKD: ${WORDS.noScoreYet}`,
  ]);
  // One who is out of the examination needs nobody.
  expect(rows().map((row) => row.querySelector("mark") !== null)).toEqual([
    false,
    true,
    false,
    false,
  ]);
  expect(rows()[0]?.querySelector("a")?.pathname).toBe(
    "/examinations/exm_1/candidates/Ani",
  );
});

/** platform/staff-interface/examinations#Candidate who never came */
test("a candidate who never came is said to be still to come only until the close", async () => {
  let state = "published";
  answerRequests((path) =>
    path.includes("/entries")
      ? { data: [entryOf("Ani", "absent"), entryOf("Budi", "completed", 1)] }
      : path.includes("/groups")
        ? { data: [] }
        : { ...DRAFT, state, entries: 2 },
  );
  const shown = () => {
    const { host } = showScreen(
      <ExaminationCandidates id="exm_1" scopes={["examinations:write"]} />,
    );
    return () => [...host.querySelectorAll("li")].map((row) => row.textContent);
  };

  await expect
    .poll(shown())
    .toEqual(["AniAni, not here yet", "BudiBudi, finished"]);
  state = "closed";
  await expect.poll(shown()).toEqual(["AniAni, absent", "BudiBudi, finished"]);
});

/** The candidates of a draft that says `says` of itself, with one entry. */
function draftOf(
  answer: (path: string, body?: string) => unknown,
  says: Partial<ExaminationInFull> = {},
) {
  answerRequests(
    (path, body) =>
      answer(path, body) ??
      (path.includes("/groups") || path.includes("/tests")
        ? { data: [] }
        : { ...DRAFT, entries: 1, ...says }),
  );
  return showScreen(
    <Toasts>
      <ExaminationCandidates id="exm_1" scopes={["examinations:write"]} />
    </Toasts>,
  );
}

const YEAR_12 = { id: "grp_1", name: "Year 12" };

test("Enter pressed twice at once on the choice of a group adds none", async () => {
  const sent: string[] = [];
  const { host } = draftOf((path, body) => {
    if (body !== undefined) {
      sent.push(path);
    }
    return path.startsWith("/v1/groups")
      ? { data: [YEAR_12] }
      : path.includes("/entries")
        ? { data: [], added: [] }
        : undefined;
  });
  const opener = await shownButton(host, WORDS.addGroup);
  // The groups are there at once from the second time on.
  opener.click();
  await shownButton(host, YEAR_12.name);
  await userEvent.keyboard("{Escape}");
  opener.focus();
  const start = performance.now();
  pressEnterAt(start);
  await expect
    .poll(() => document.activeElement?.closest(":popover-open"))
    .not.toBeNull();
  pressEnterAt(start);
  await drawn();
  expect(sent).toEqual([]);
});

test("the groups are read once their choice is opened, and asked for again there once they were refused", async () => {
  let isBusy = true;
  const asked: string[] = [];
  const { host } = draftOf((path) => {
    asked.push(path);
    return !path.startsWith("/v1/groups")
      ? path.includes("/entries")
        ? { data: [entryOf("Ani", "absent")] }
        : undefined
      : isBusy
        ? Response.json(
            { status: 503, code: "temporarily_unavailable", detail: "busy" },
            {
              status: 503,
              headers: { "Content-Type": "application/problem+json" },
            },
          )
        : { data: [YEAR_12] };
  });
  await expect.poll(() => host.querySelector("li")).not.toBeNull();
  expect(asked.filter((path) => path.startsWith("/v1/groups"))).toEqual([]);

  press(await shownButton(host, WORDS.addGroup));
  const again = await shownButton(host, ENGLISH.retry);
  isBusy = false;
  press(again);
  const group = await shownButton(host, YEAR_12.name);
  expect(group.closest(":popover-open")).not.toBeNull();
});

/** platform/staff-interface/actions#Group of another room's candidates */
test("a group refused for its candidates of other rooms says so, and whom to ask", async () => {
  const { host } = draftOf((path, body) =>
    path.startsWith("/v1/groups")
      ? { data: [YEAR_12] }
      : path.endsWith("/entries") && body !== undefined
        ? groupOfOtherRooms()
        : path.includes("/entries")
          ? { data: [] }
          : undefined,
  );
  press(await shownButton(host, WORDS.addGroup));
  press(await shownButton(host, YEAR_12.name));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.groupOfOtherRooms);
});

/** platform/staff-interface/actions#Group of another room's candidates */
test.for([
  [
    "for its candidates of other rooms",
    "tst_1",
    groupOfOtherRooms,
    WORDS.notEnteredOfOtherRooms(YEAR_12.name),
  ],
  [
    "since the platform is out of reach",
    "tst_2",
    () => Promise.reject(new TypeError("Failed to fetch")),
    WORDS.notEntered(YEAR_12.name),
  ],
] as const)(
  "a group not entered as its examination is created, %s, is said there",
  async ([, chosen, answer, said]) => {
    answerRequests((path, body) =>
      path.endsWith("/entries")
        ? answer()
        : body !== undefined
          ? { id: "exm_1", title: "Mars", state: "draft" }
          : path === `/v1/tests/${chosen}`
            ? { id: chosen, title: "Mars", version: 1, parts: [] }
            : { data: path.startsWith("/v1/groups") ? [YEAR_12] : [] },
    );
    window.history.replaceState(null, "", `/examinations/new?test=${chosen}`);
    onTestFinished(() => window.history.replaceState(null, "", "/"));
    const { host } = showScreen(
      <Toasts>
        <NewExamination scopes={["examinations:write"]} />
      </Toasts>,
    );
    press(await shownButton(host, WORDS.whom));
    await userEvent.click(page.getByRole("checkbox", { name: YEAR_12.name }));
    press(buttonOf(host, WORDS.submitCreate));
    await expect.poll(() => host.textContent).toContain(said);
    expect(window.location.pathname).toBe("/examinations/exm_1");
  },
);

/** platform/staff-interface/examinations#Test that needs the score of an earlier stage */
test("the test chosen for a new examination says what it needs of each candidate", async () => {
  answerRequests((path) =>
    path === "/v1/tests/tst_3"
      ? {
          id: "tst_3",
          title: "SKB",
          version: 1,
          parts: [],
          candidate_needs: {
            scores: [
              {
                identifier: "SKD",
                label: "Nilai SKD",
                number_type: "float",
                minimum: 0,
                maximum: 550,
              },
            ],
            parts: [
              { identifier: "PSI", title: "Psikotes", variable: "CHOSEN" },
            ],
          },
        }
      : { data: [] },
  );
  window.history.replaceState(null, "", "/examinations/new?test=tst_3");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const { host } = showScreen(
    <NewExamination scopes={["examinations:write"]} />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(
      "Each candidate needs Nilai SKD, from 0 to 550. Each candidate chooses the parts they take.",
    );
});

/** platform/staff-interface/examinations#Group and one more in a room */
test("a group and one candidate are entered in the first room of an examination, typed once", async () => {
  const sent: unknown[] = [];
  const { host } = draftOf((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
    }
    return path.startsWith("/v1/groups")
      ? { data: [YEAR_12] }
      : path.startsWith("/v1/candidate-records")
        ? { data: [{ id: "rec_1", name: "Budi", reference: "P002" }] }
        : path.includes("/entries")
          ? { data: [], added: [] }
          : sent.length === 0
            ? undefined
            : { ...DRAFT, rooms: [{ name: "Lab 2", entries: 20 }] };
  });
  press(await shownButton(host, WORDS.addGroup));
  await page.getByLabelText(WORDS.room).fill("Lab 2");
  press(await shownButton(host, YEAR_12.name));
  await expect.poll(() => sent).toEqual([{ group: "grp_1", room: "Lab 2" }]);

  await userEvent.keyboard("{Escape}");
  await page.getByRole("searchbox").fill("Bu");
  await expect
    .element(page.getByRole("combobox", { name: WORDS.room }))
    .toHaveDisplayValue("Lab 2");
  press(await shownButton(host, CANDIDATES.addMember("Budi")));
  await expect
    .poll(() => sent.at(-1))
    .toEqual({ candidate_records: ["rec_1"], room: "Lab 2" });
});

/** platform/staff-interface/examinations#Another room without its name */
test("a group is entered in a room of the examination that is chosen, and in none while another is chosen and not typed", async () => {
  const sent: unknown[] = [];
  const { host } = draftOf(
    (path, body) => {
      if (body !== undefined) {
        sent.push(JSON.parse(body));
      }
      return path.startsWith("/v1/groups")
        ? { data: [YEAR_12] }
        : path.includes("/entries")
          ? { data: [], added: [] }
          : undefined;
    },
    { rooms: [{ name: "Lab 2", entries: 20 }] },
  );
  press(await shownButton(host, WORDS.addGroup));
  const room = page.getByRole("combobox", { name: WORDS.room });
  await room.selectOptions(WORDS.otherRoom);
  const group = await shownButton(host, YEAR_12.name);
  press(group);
  const other = page.getByRole("textbox", { name: WORDS.otherRoom });
  await expect.element(other).toHaveAttribute("aria-invalid", "true");
  expect(sent).toEqual([]);

  await room.selectOptions("Lab 2");
  press(group);
  await expect.poll(() => sent).toEqual([{ group: "grp_1", room: "Lab 2" }]);
});
