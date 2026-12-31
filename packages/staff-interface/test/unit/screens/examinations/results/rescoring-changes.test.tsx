import type {
  EndedRescoring,
  RescoredWith,
  RescoringChange,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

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
      asked_by: "Citra Dewi",
    },
  ],
  ended_at: "2027-01-09T07:10:04Z",
  scores_changed: 1,
  ranks_changed: 2,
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
};

const RINA: RescoringChange = {
  entry: "ent_2",
  name: "Rina Wijaya",
  reference: "P021",
  attempt: "att_2",
  cancelled: false,
  scores: scores(3, 3),
  rank: { before: 2, after: 3 },
};

/**
 * The page of an examination whose last rescoring made `changes`, in pages as
 * long as the API gives them, and which differs from the usual one in
 * `members`.
 */
async function shown(
  changes: readonly RescoringChange[],
  members: object = {},
): Promise<HTMLElement> {
  answerRequests((path) => {
    const { searchParams: asked } = new URL(path, location.href);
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
  const { host } = showScreen(<RescoringChanges id="exm_1" />);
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
  expect(host.querySelector(".staff-lead")?.textContent).toContain(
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
    asked_by: "Rina Halim",
  };
  const host = await shown([FITRI], {
    last_rescoring: { ...LAST, rescored_with: [annulled] },
  });
  expect(host.querySelector(".staff-lead")?.textContent).toContain(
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
          identifier: "PASSED",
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
        "P008, attempt 2, rank 1,041, none nowCivics: 3 to 4PASSED: Yes to No",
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

/** platform/staff-interface/results#Results not released */
test("the page says whether a candidate has seen a score", async () => {
  const lead = (host: HTMLElement) =>
    host.querySelector(".staff-lead")?.textContent;
  expect(lead(await shown([FITRI]))).toContain(WORDS.changed.unseen);
  const released = { first_released_at: "2027-01-09T03:00:00Z" };
  expect(lead(await shown([FITRI], released))).toContain(WORDS.changed.seen);
  const unread = { ...released, candidates_read: "nothing" } as const;
  const said = lead(await shown([FITRI], unread));
  expect(said).not.toContain(WORDS.changed.seen);
  expect(said).not.toContain(WORDS.changed.unseen);
});

/** platform/staff-interface/results#Rescoring that changed nothing */
test("a rescoring that changed nothing says so, and offers no list", async () => {
  const none = { ...LAST, scores_changed: 0, ranks_changed: 0 };
  const host = await shown([], { last_rescoring: none });
  expect(host.querySelector("h1")?.textContent).toBe(
    "No score and no rank changed",
  );
  expect(host.querySelector("button")).toBeNull();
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
        },
      ],
    },
  });
  const lead = host.querySelector(".staff-lead")?.textContent;
  expect(lead).toContain("version 3 by Citra Dewi, ");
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
    "Attempt",
    "Total before",
    "Total after",
    "Rank before",
    "Rank after",
  ]);
  expect(rows[1]?.cells.slice(0, 3)).toEqual([
    "P000",
    "Fitri Handayani",
    "Yes",
  ]);
  expect(rows[250]?.cells).toEqual([
    "P249",
    "Fitri Handayani",
    "No",
    "1",
    "3",
    "4",
    "2",
    "1",
  ]);
});
