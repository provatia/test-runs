import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationCandidates } from "../../../../src/screens/examinations/candidates.tsx";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import type { Reach } from "../../../../src/screens/examinations/reach.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  showScreen,
} from "../../../support.tsx";
import { DRAFT, roomWith, titledTest } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/**
 * An examination of 30 entries in "Lab 2" and "Lab 3", whose page reads
 * nothing else, since its candidates see no solutions.
 */
const IN_ROOMS: ExaminationInFull = {
  ...DRAFT,
  admitted_by: "invigilator",
  candidates_read: "score",
  results_released: "by_staff",
  entries: 30,
  rooms: [roomWith("Lab 2", 20)],
};

/** What reaches every room, as its page names it in either state. */
const OF_THE_WHOLE = [
  WORDS.settings,
  WORDS.publish(30),
  WORDS.close,
  WORDS.delete,
];

/** An invigilator with an assignment to each of `rooms`, `null` for all. */
function assignedTo(...rooms: readonly (string | null)[]): Reach {
  return {
    assignments: rooms.map((room) => ({ examination: "exm_1", room })),
    roles: ["invigilator"],
    scopes: [
      "candidates:read",
      "examinations:read",
      "examinations:write",
      "entries:write",
      "invigilation:read",
    ],
  };
}

/** The links and buttons of the page of the examination in `state`, to `me`. */
async function offered(
  state: "draft" | "published",
  me: Reach,
  has: Partial<ExaminationInFull> = {},
): Promise<(string | null)[]> {
  answerRequests(() => ({ ...IN_ROOMS, state, ...has }));
  const { host } = showScreen(<ExaminationScreen id="exm_1" me={me} />);
  await expect.poll(() => host.textContent).toContain(ENGLISH.areas.candidates);
  press(buttonOf(host, ENGLISH.more));
  await drawn();
  return [...host.querySelectorAll("a, button")].map(
    ({ textContent }) => textContent,
  );
}

/** platform/staff-interface/navigation#Examination of someone assigned to one room */
test.for(["draft", "published"] as const)(
  "someone assigned to one room is offered nothing that reaches every room of a %s examination",
  async (state) => {
    const texts = await offered(state, assignedTo("Lab 2"), {
      covers_every_entry: false,
    });

    expect(texts).toContain(WORDS.makeLike);
    expect(texts.filter((text) => OF_THE_WHOLE.includes(text ?? ""))).toEqual(
      [],
    );
    expect(texts.includes(WORDS.accessCodes)).toBe(state === "published");
  },
);

/**
 * platform/staff-interface/examinations#Invigilator of no room of it
 * platform/staff-interface/examinations#Invigilator of an empty room
 */
test.for([
  ["no room of it", [], EXAMINATIONS.invigilation.askForRoom, false],
  ["an empty room", ["Lab 9"], WORDS.nobodyInRoom, true],
] as const)(
  "whoever is assigned to %s is told why they see no candidate of an examination",
  async ([, rooms, said, adds]) => {
    const examination = {
      ...IN_ROOMS,
      state: "published",
      covers_every_entry: false,
      entries: 0,
      rooms: [],
      codes_used: true,
    };
    answerRequests((path) =>
      path === "/v1/examinations/exm_1" ? examination : { data: [] },
    );
    const me = assignedTo(...rooms);
    const page = showScreen(<ExaminationScreen id="exm_1" me={me} />);
    await expect.poll(() => page.host.textContent).toContain(said);
    const filled = [...page.host.querySelectorAll('[data-variant="primary"]')];
    expect(filled.map(({ textContent }) => textContent)).toEqual(
      adds ? [WORDS.addCandidates] : [],
    );
    const row = page.host.querySelector('li:has(a[href$="/candidates"])');
    expect(row?.textContent.endsWith("0")).toBe(adds);
    page.show(null);

    const { host } = showScreen(<ExaminationCandidates id="exm_1" me={me} />);
    await expect.poll(() => host.querySelector("h1")).not.toBeNull();
    expect(host.textContent.includes(said)).toBe(!adds);
    expect(host.querySelector("input[type=search]") !== null).toBe(adds);
    expect(host.textContent).not.toContain(WORDS.nobodyEntered);
  },
);

/**
 * platform/staff-interface/examinations#Annulled question seen from one room
 * platform/staff-interface/examinations#Draw seen from one room
 */
test.each([
  ["whoever may change it", true],
  ["someone assigned to one room", false],
])(
  "a draft tells %s what to do before its publication: %s",
  async (_, isTold) => {
    const said = async (has: Partial<ExaminationInFull>) => {
      const asked = answerRequests((path) =>
        path.startsWith("/v1/tests/")
          ? titledTest("tst_1", "Mars", { draws_items: true })
          : {
              ...IN_ROOMS,
              state: "draft",
              covers_every_entry: isTold,
              ends_at: "2027-01-11T11:00:00Z",
              rank: {
                by: [{ outcome: "SCORE", descending: true }],
                shown_to_candidates: false,
              },
              ...has,
            },
      );
      const { host, show } = showScreen(
        <ExaminationScreen
          id="exm_1"
          me={assignedTo(isTold ? null : "Lab 2")}
        />,
      );
      await expect
        .poll(() => asked().some((path) => path.startsWith("/v1/tests/")))
        .toBe(true);
      await drawn();
      const text = host.textContent;
      show(null);
      return text;
    };

    const checked = await said({
      shared_items: [
        {
          examination: "exm_0",
          title: "Session A",
          opens_at: "2027-01-11T09:00:00Z",
          same_test: true,
          items: 20,
          annulled: 1,
        },
      ],
      cut_short: { entries: 0 },
    });
    expect(checked).toContain(WORDS.annulledThere(1));
    expect(checked.includes(WORDS.annulledConsequences)).toBe(isTold);
    expect(checked.includes(ENGLISH.unequalPapers.drawnApart)).toBe(isTold);

    const unchecked = await said({});
    expect(unchecked.includes(WORDS.sharedUnchecked)).toBe(isTold);
    expect(unchecked.includes(WORDS.cutShortUnchecked)).toBe(isTold);
  },
);

/**
 * platform/staff-interface/examinations#Examination of multiple choice alone
 * platform/staff-interface/examinations#Markers compared before the release
 */
test("an examination leads to its marking and its cohort scores where it has any", async () => {
  const me: Reach = {
    assignments: [],
    roles: ["administrator"],
    scopes: [
      "content:read",
      "examinations:read",
      "examinations:write",
      "entries:write",
      "marks:write",
      "results:read",
    ],
  };
  const rowsOf = async (has: Partial<ExaminationInFull>, reader = me) => {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? { ...IN_ROOMS, rooms: [], state: "published", ...has }
        : { data: [] },
    );
    const { host } = showScreen(<ExaminationScreen id="exm_1" me={reader} />);
    await expect.poll(() => host.querySelector("li")).not.toBeNull();
    return [...host.querySelectorAll("li")].map(
      ({ textContent }) => textContent,
    );
  };
  const marking = `${EXAMINATIONS.marking.title}4`;

  const without = await rowsOf({
    responses_to_mark: 0,
    marked: false,
    cohort_scores: [],
  });
  expect(without).toEqual([
    EXAMINATIONS.rooms.title,
    WORDS.accessCodes,
    EXAMINATIONS.results.title,
    WORDS.settings,
  ]);
  const held = await rowsOf({
    rooms: [roomWith("Lab 3", 0)],
    responses_to_mark: 4,
    cohort_scores: [
      {
        method: "standardised",
        source: "SCORE",
        target: "SCALED",
        mean: 500,
        standard_deviation: 100,
      },
    ],
  });
  expect(held).toEqual([
    `${EXAMINATIONS.rooms.title}1`,
    WORDS.accessCodes,
    marking,
    EXAMINATIONS.results.title,
    WORDS.cohortScores,
    WORDS.settings,
  ]);

  const marked = {
    state: "closed",
    responses_to_mark: 0,
    marked: true,
  } as const;
  expect(await rowsOf(marked)).toContain(EXAMINATIONS.marking.title);
  const marker: Reach = { ...me, roles: ["marker", "results"] };
  expect(await rowsOf(marked, marker)).not.toContain(
    EXAMINATIONS.marking.title,
  );
});

/** platform/staff-interface/navigation#Examination of one's own with its first room */
test("someone assigned to the whole examination is offered its settings and its publication", async () => {
  const texts = await offered("draft", assignedTo(null));

  expect(texts).toContain(WORDS.settings);
  expect(texts).toContain(WORDS.publish(30));
  expect(texts).toContain(WORDS.delete);
});
