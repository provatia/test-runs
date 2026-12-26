import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import type { Reach } from "../../../../src/screens/examinations/reach.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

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
  rooms: [{ name: "Lab 2", entries: 20 }],
};

/** What reaches every room, as its page names it in either state. */
const OF_THE_WHOLE = [
  WORDS.settings,
  WORDS.publish(30),
  WORDS.close,
  WORDS.delete,
];

/** An invigilator with an assignment to `room`; to every room without one. */
function assignedTo(room: string | null): Reach {
  return {
    assignments: [{ examination: "exm_1", room }],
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
): Promise<(string | null)[]> {
  answerRequests(() => ({ ...IN_ROOMS, state }));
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
    const texts = await offered(state, assignedTo("Lab 2"));

    expect(texts).toContain(WORDS.makeLike);
    expect(texts.filter((text) => OF_THE_WHOLE.includes(text ?? ""))).toEqual(
      [],
    );
    expect(texts.includes(WORDS.accessCodes)).toBe(state === "published");
  },
);

/** platform/staff-interface/examinations#Examination of multiple choice alone */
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
  const rowsOf = async (has: Partial<ExaminationInFull>) => {
    answerRequests((path) =>
      path === "/v1/examinations/exm_1"
        ? { ...IN_ROOMS, rooms: [], state: "published", ...has }
        : { data: [] },
    );
    const { host } = showScreen(<ExaminationScreen id="exm_1" me={me} />);
    await expect.poll(() => host.querySelector("li")).not.toBeNull();
    return [...host.querySelectorAll("li")].map(
      ({ textContent }) => textContent,
    );
  };
  const marking = `${EXAMINATIONS.marking.title}4`;

  const without = await rowsOf({ responses_to_mark: 0, cohort_scores: [] });
  expect(without).toEqual([
    EXAMINATIONS.rooms.title,
    WORDS.accessCodes,
    EXAMINATIONS.results.title,
    WORDS.settings,
  ]);
  const held = await rowsOf({
    // A room that nobody sits in yet.
    room_hours: [
      {
        room: "Lab 3",
        opens_at: IN_ROOMS.opens_at,
        closes_at: IN_ROOMS.closes_at,
      },
    ],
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
});

/** platform/staff-interface/navigation#Examination of one's own with its first room */
test("someone assigned to the whole examination is offered its settings and its publication", async () => {
  const texts = await offered("draft", assignedTo(null));

  expect(texts).toContain(WORDS.settings);
  expect(texts).toContain(WORDS.publish(30));
  expect(texts).toContain(WORDS.delete);
});
