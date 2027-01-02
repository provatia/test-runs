import type {
  EndedRescoring,
  Me,
  RescoredWith,
  RescoringChange,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { MeContext } from "../../../../../src/api/staff-session.ts";
import { ENGLISH } from "../../../../../src/locales/examinations/english.ts";
import { RescoringChanges } from "../../../../../src/screens/examinations/results/rescoring-changes.tsx";
import { readWorkbook } from "../../../../../src/spreadsheets/workbook.ts";
import { shownMoment } from "../../../../../src/time/shown.ts";
import {
  answerRequests,
  buttonOf,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

const WORDS = ENGLISH.results;

/** An administrator, who reads the names of those who act. */
const ANI: Me = {
  id: "stf_ani",
  email_address: "ani@example.org",
  display_name: "Ani Wijaya",
  roles: ["administrator"],
  scopes: ["results:read"],
  locale: null,
  photos_held: false,
  assignments: [],
};

/** Those who act: the name of the last is removed. */
const MEMBERS = [
  { id: "stf_citra", display_name: "Citra Dewi" },
  { id: "stf_rina", display_name: "Rina Halim" },
  { id: "stf_gone7k3m" },
];

/** One question corrected, which moved one score and two ranks. */
const LAST = {
  rescored_with: [
    {
      id: "itm_1",
      kind: "item",
      title: "Public policy cycle",
      version: 3,
      reason: "C is right, and not B",
      asked_at: "2027-01-09T07:10:00Z",
      asked_by: "stf_citra",
    },
  ],
  ended_at: "2027-01-09T07:10:04Z",
  scores_changed: 1,
  ranks_changed: 2,
  passes_lost: 0,
  passes_gained: 0,
  no_longer_listed: 0,
} satisfies EndedRescoring;

/** The score `before`, and `after`. */
const scores = (before: number, after: number): RescoringChange["scores"] => [
  {
    identifier: "SCORE",
    before: { base: { float: before } },
    after: { base: { float: after } },
  },
];

const FITRI: RescoringChange = {
  entry: "ent_1",
  name: "Fitri Handayani",
  reference: "P008",
  attempt: "att_1",
  cancelled: false,
  scores: scores(3, 4),
  rank: { before: 2, after: 1 },
  changed_since: false,
};

const RINA: RescoringChange = {
  entry: "ent_2",
  name: "Rina Wijaya",
  reference: "P021",
  attempt: "att_2",
  cancelled: false,
  scores: scores(3, 3),
  rank: { before: 2, after: 3 },
  changed_since: false,
};

/**
 * The page of an examination whose last rescoring made `changes`, in pages as
 * long as the API gives them, and which differs from the usual one in
 * `members`, as `me` reads it.
 */
async function shown(
  changes: readonly RescoringChange[],
  members: object = {},
  me: Me = ANI,
): Promise<HTMLElement> {
  answerRequests((path) => {
    const { pathname, searchParams: asked } = new URL(path, location.href);
    if (!pathname.startsWith("/v1/examinations/")) {
      return { data: pathname === "/v1/staff-members" ? MEMBERS : [] };
    }
    const to =
      Number(asked.get("cursor") ?? 0) + Number(asked.get("limit") ?? 50);
    expect(Number(asked.get("limit"))).toBeLessThanOrEqual(100);
    return path.includes("/rescoring/changes")
      ? {
          data: changes.slice(Number(asked.get("cursor") ?? 0), to),
          ...(changes.length > to ? { next_cursor: String(to) } : {}),
        }
      : {
          id: "exm_1",
          title: "Tryout SKB 3",
          candidates_read: "score",
          rank: { outcomes: ["SCORE"], shown_to_candidates: true },
          last_rescoring: LAST,
          ...members,
        };
  });
  const { host } = showScreen(
    <MeContext value={me}>
      <RescoringChanges id="exm_1" />
    </MeContext>,
  );
  await expect.poll(() => host.querySelector("h1")).not.toBeNull();
  return host;
}

/** What each row of `host` says: the name, the note, and the value. */
function rowsOf(host: HTMLElement): readonly (readonly string[])[] {
  return [...host.querySelectorAll(".provatia-row")].map((row) =>
    [".provatia-row-title a", ".provatia-row-note", ".provatia-row-value"].map(
      (part) => row.querySelector(part)?.textContent ?? "",
    ),
  );
}

/** platform/staff-interface/results#Scores and ranks after a corrected key */
test("each score and rank that changed is listed before and after, under what the examination was rescored with", async () => {
  const host = await shown([FITRI, RINA]);
  expect(host.querySelector("h1")?.textContent).toBe(
    "1 score and 2 ranks changed",
  );
  await expect
    .poll(() => host.querySelector(".staff-lead")?.textContent)
    .toContain(
      `The question “Public policy cycle” was rescored with version 3 by Citra Dewi, ${shownMoment(LAST.rescored_with[0]?.asked_at ?? "", "en")}: “C is right, and not B”.`,
    );
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      ["Fitri Handayani", "P008, rank 2 to 1", "3 to 4"],
      ["Rina Wijaya", "P021, rank 2 to 3", "Still 3"],
    ]);
  expect(
    [...host.querySelectorAll(".provatia-row a")].map((link) =>
      link.getAttribute("href"),
    ),
  ).toEqual([
    "/examinations/exm_1/results/att_1",
    "/examinations/exm_1/results/att_2",
  ]);
});

/** platform/staff-interface/results#Cancelled result among those that changed */
test("a result that its candidate cancelled says so, with its score before and after", async () => {
  const host = await shown([
    {
      entry: "ent_3",
      name: "Budi Santoso",
      reference: "P033",
      attempt: "att_3",
      cancelled: true,
      scores: scores(3, 4),
      changed_since: false,
    },
    RINA,
  ]);
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      ["Budi Santoso", `P033${WORDS.statuses.cancelled}`, "3 to 4"],
      ["Rina Wijaya", "P021, rank 2 to 3", "Still 3"],
    ]);
});

/** platform/staff-interface/results#Points of a faulty question for everyone */
test("a question whose points everyone was given is named with the reason", async () => {
  const annulled: RescoredWith = {
    id: "itm_1",
    kind: "item",
    title: "Public policy cycle",
    reason: "B and C are both right",
    asked_at: "2027-01-09T07:10:00Z",
    asked_by: "stf_rina",
  };
  const host = await shown([FITRI], {
    last_rescoring: { ...LAST, rescored_with: [annulled] },
  });
  await expect
    .poll(() => host.querySelector(".staff-lead")?.textContent)
    .toContain(
      `Everyone who got the question “Public policy cycle” was given its points by Rina Halim, ${shownMoment(annulled.asked_at, "en")}: “B and C are both right”.`,
    );
});

test("a score or a rank held only before or only after is said, and each further score that changed", async () => {
  const of = (identifier: string, before: number, after: number) =>
    scores(before, after).map((score) => ({ ...score, identifier }));
  const host = await shown([
    {
      ...FITRI,
      attempt_number: 2,
      scores: [
        { identifier: "SCORE", before: { base: { float: 1310.5 } } },
        ...of("TWK", 3, 4).map((score) => ({ ...score, label: "Civics" })),
        ...of("TIU", 65, 65),
        {
          identifier: "PASS",
          before: { base: { boolean: true } },
          after: { base: { boolean: false } },
        },
      ],
      rank: { before: 1041 },
    },
    { ...RINA, rank: { after: 3 } },
  ]);
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [
        "Fitri Handayani",
        "P008, attempt 2, rank 1,041, none nowCivics: 3 to 4Passed: Yes to No",
        "1,310.5, none now",
      ],
      ["Rina Wijaya", "P021, rank 3, none before", "Still 3"],
    ]);
});

/** platform/staff-interface/results#Rescored test without a total */
test("a score that is not the total is named, also where it is the first of its row", async () => {
  const [change] = scores(612, 640);
  const host = await shown([
    {
      ...FITRI,
      scores: change === undefined ? [] : [{ ...change, identifier: "TPS" }],
    },
  ]);
  await expect
    .poll(() => rowsOf(host))
    .toEqual([["Fitri Handayani", "P008, rank 2 to 1TPS: 612 to 640", ""]]);
});

/** platform/staff-interface/results#Cohort scores computed again after a rescoring */
test("the total that candidates read by a name is named, and a row that has changed again says so", async () => {
  const of = (label: string, identifier: string, before: number, after = 0) =>
    scores(before, after).map((score) => ({ ...score, identifier, label }));
  const host = await shown([
    {
      ...FITRI,
      scores: [
        ...of("Points", "SCORE", 8, 9),
        ...of("Standard score", "STD", 548.51, 569.08),
      ],
      changed_since: true,
    },
    { ...RINA, scores: of("Points", "SCORE", 3, 3) },
  ]);
  await expect
    .poll(() => rowsOf(host))
    .toEqual([
      [
        "Fitri Handayani",
        "P008, rank 2 to 1Changed again sinceStandard score: 548.51 to 569.08",
        "Points: 8 to 9",
      ],
      ["Rina Wijaya", "P021, rank 2 to 3", "Points: still 3"],
    ]);
});

/** platform/staff-interface/results#Results that no longer pass */
test.for([
  [
    8,
    2,
    "8 results that passed before and do not now, then 2 results that did not pass before and do now.",
  ],
  [1, 0, "1 result that passed before and does not now."],
  [0, 0, undefined],
] as const)(
  "the page says that %i results no longer pass and %i now do, where any do",
  async ([lost, gained, said]) => {
    const host = await shown([FITRI], {
      last_rescoring: { ...LAST, passes_lost: lost, passes_gained: gained },
    });
    const { textContent: text } = host;
    expect(text.includes("First in the list")).toBe(said !== undefined);
    expect(text).toContain(said ?? "");
  },
);

/** platform/staff-interface/results#Candidate withdrawn after a rescoring */
test("the page says how many of the results that changed it no longer lists", async () => {
  const lead = async (gone: number) => {
    const last = { ...LAST, no_longer_listed: gone };
    const host = await shown([FITRI], { last_rescoring: last });
    return host.querySelector(".staff-lead")?.textContent;
  };
  expect(await lead(0)).not.toContain("no longer listed");
  expect(await lead(1)).toContain(
    "1 of these results is no longer listed: the candidate has been withdrawn or erased since.",
  );
});

/** platform/staff-interface/results#Rescoring that a former staff member asked for */
test("a rescoring is named with who asked for it, though their name is removed since", async () => {
  const rescored_with = LAST.rescored_with.map((asked) => ({
    ...asked,
    asked_by: "stf_gone7k3m",
  }));
  const host = await shown([FITRI], {
    last_rescoring: { ...LAST, rescored_with },
  });
  await expect
    .poll(() => host.querySelector(".staff-lead")?.textContent)
    .toContain("was rescored with version 3 by Former staff member 7k3m, ");
});

/** platform/staff-interface/results#Rescored again while the page is open */
test("while the scores are computed again the page says so, and then lists what has changed", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  const members = {
    first_released_at: "2027-01-08T02:00:00Z",
    rescoring: {
      attempts_rescored: 3,
      attempts_remaining: 37,
      attempts_skipped: 0,
    },
  };
  const changes = [{ ...FITRI, changed_since: true }];
  const host = await shown(changes, members);
  const lead = () => host.querySelector(".staff-lead")?.textContent;
  const { ofBefore, seen } = WORDS.changed;
  expect(
    lead()?.startsWith(
      `${WORDS.rescoringProgress(3, 40, 0)} ${WORDS.untilRescored} ${ofBefore} The question “Public policy cycle”`,
    ),
  ).toBe(true);
  expect(lead()).not.toContain(seen);

  Object.assign(members, {
    rescoring: undefined,
    cohort_scoring: { computing: true },
    last_rescoring: undefined,
  });
  await vi.advanceTimersByTimeAsync(2000);
  await expect.poll(lead).toBe(WORDS.computingCohortScores);

  Object.assign(members, {
    cohort_scoring: { computing: false },
    last_rescoring: { ...LAST, scores_changed: 2 },
  });
  changes.splice(0, 1, RINA);
  await vi.advanceTimersByTimeAsync(2000);
  await expect.poll(lead).toContain(seen);
  await expect
    .poll(() => rowsOf(host).map(([name]) => name))
    .toEqual(["Rina Wijaya"]);
});

/** What the page of `members` says under its heading. */
const leadWith = async (members: object, me: Me = ANI) =>
  (await shown([FITRI], members, me)).querySelector(".staff-lead")?.textContent;

const {
  seen: SEEN,
  unseen: UNSEEN,
  readToChoose: TO_CHOOSE,
  cancelled: CANCELLED,
} = WORDS.changed;
const RELEASED = { first_released_at: "2027-01-09T03:00:00Z" };
const BY_STAFF = { results_released: "by_staff" };
const MAY_CANCEL = { candidates_may_cancel: true };

/**
 * platform/staff-interface/results#Results not released
 * platform/staff-interface/results#Results released by staff
 * platform/staff-interface/results#Results released at completion
 * platform/staff-interface/results#Score read before the choice
 * platform/staff-interface/results#Result cancelled on the old score
 */
test.each([
  ["nobody, before a release", BY_STAFF, [UNSEEN]],
  ["whoever staff released it to", { ...BY_STAFF, ...RELEASED }, [SEEN]],
  [
    "whoever has ended, where that releases it",
    { results_released: "at_completion", ...RELEASED },
    [SEEN],
  ],
  [
    "whoever chose on it",
    { ...BY_STAFF, ...MAY_CANCEL },
    [TO_CHOOSE, CANCELLED],
  ],
  [
    "whoever staff released it to after the choice",
    { ...BY_STAFF, ...MAY_CANCEL, ...RELEASED },
    [SEEN, CANCELLED],
  ],
  ["nobody at all", { ...RELEASED, candidates_read: "nothing" }, []],
])("who may have read a score: %s", async (_, members, said) => {
  const lead = await leadWith(members);
  expect(
    [SEEN, UNSEEN, TO_CHOOSE, CANCELLED].filter((one) => lead?.includes(one)),
  ).toEqual(said);
});

/** platform/staff-interface/results#Changes read by the results role */
test("the role Results reads that a colleague asked for the rescoring", async () => {
  const me: Me = { ...ANI, id: "stf_tuti", roles: ["results"] };
  expect(await leadWith({}, me)).toContain("version 3 by A colleague, ");
});

/** platform/staff-interface/results#Everyone whose result changed is gone */
test("a list whose every candidate is gone says so once, and is not saved", async () => {
  const host = await shown([], {
    last_rescoring: { ...LAST, no_longer_listed: 2 },
  });
  await expect.poll(() => host.textContent).toContain(WORDS.changed.left);
  expect(host.textContent).not.toContain("no longer listed");
  expect(host.textContent).not.toContain(UNSEEN);
  expect(host.querySelector("button")).toBeNull();
});

/** platform/staff-interface/results#Cohort scores refused after the first rescoring */
test("a rescoring that waits for refused cohort scores leads to them", async () => {
  const waiting = {
    last_rescoring: undefined,
    state: "closed",
    ...BY_STAFF,
  };
  const refused = {
    computing: false,
    last_computation: { refusal: { code: "source_missing" } },
  };
  const host = await shown([], { ...waiting, cohort_scoring: refused });
  expect(host.textContent).toContain(WORDS.cohort.awaited);
  expect(
    host.querySelector('a[href="/examinations/exm_1/cohort-scores"]'),
  ).not.toBeNull();
  const never = await shown([], waiting);
  expect(never.textContent).not.toContain(WORDS.cohort.awaited);
});

/** platform/staff-interface/results#Rescoring that changed nothing */
test("a rescoring that changed nothing says so, and offers no list", async () => {
  const none = { ...LAST, scores_changed: 0, ranks_changed: 0 };
  const host = await shown([], { last_rescoring: none });
  expect(host.querySelector("h1")?.textContent).toBe(
    "No score and no rank changed",
  );
  expect(host.querySelector("button")).toBeNull();
  expect(host.textContent).not.toContain(UNSEEN);
  const unranked = await shown([], { last_rescoring: none, rank: undefined });
  expect(unranked.querySelector("h1")?.textContent).toBe("No score changed");
});

/** platform/staff-interface/results#Two rescorings that ran at once */
test("two rescorings that ran at once are both named, and compared as one", async () => {
  const [first] = LAST.rescored_with;
  const host = await shown([FITRI], {
    last_rescoring: {
      ...LAST,
      rescored_with: [
        ...(first === undefined ? [] : [first]),
        {
          id: "tst_1",
          kind: "test",
          title: "SKB",
          version: 2,
          reason: "The pass mark was 65",
          asked_at: "2027-01-09T07:10:02Z",
          asked_by: "crd_portal",
        },
      ],
    },
  });
  const said = () => host.querySelector(".staff-lead")?.textContent;
  await expect.poll(said).toContain("version 3 by Citra Dewi, ");
  const lead = said();
  expect(lead).toContain(
    "The test “SKB” was rescored with the scoring of version 2, ",
  );
  expect(lead).toContain(WORDS.changed.together);
});

/** platform/staff-interface/results#Changes as a workbook */
test("the whole list is saved as a workbook, each score and rank before and after as a number", async () => {
  const saved = vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:saved");
  const followed = vi
    .spyOn(HTMLAnchorElement.prototype, "click")
    .mockImplementation(() => undefined);
  onTestFinished(() => {
    saved.mockRestore();
    followed.mockRestore();
  });
  const host = await shown(
    Array.from({ length: 250 }, (_, index) => ({
      ...FITRI,
      reference: `P${String(index).padStart(3, "0")}`,
      attempt: `att_${String(index)}`,
      cancelled: index === 0,
      changed_since: index === 249,
    })),
  );
  await shownButton(host, WORDS.changed.save);
  buttonOf(host, WORDS.changed.save).click();
  await expect.poll(() => saved.mock.calls.length).toBe(1);
  const { rows } = await readWorkbook(saved.mock.calls[0]?.[0] as Blob);
  expect(rows).toHaveLength(251);
  expect(rows[0]?.cells).toEqual([
    "Number",
    "Name",
    "Cancelled by the candidate",
    "Changed again since",
    "Attempt",
    "Total before",
    "Total after",
    "Rank before",
    "Rank after",
  ]);
  expect(rows[1]?.cells.slice(0, 4)).toEqual([
    "P000",
    "Fitri Handayani",
    "Yes",
    "No",
  ]);
  expect(rows[250]?.cells).toEqual([
    "P249",
    "Fitri Handayani",
    "No",
    "Yes",
    "1",
    "3",
    "4",
    "2",
    "1",
  ]);
});
