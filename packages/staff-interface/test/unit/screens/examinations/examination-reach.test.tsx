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

const WORDS = EXAMINATIONS.examinations;

/** An examination of 30 entries in "Lab 2" and "Lab 3". */
const IN_ROOMS: ExaminationInFull = {
  id: "exm_2",
  title: "UTBK, afternoon",
  test: "tst_1",
  test_version: 2,
  opens_at: "2047-01-11T13:00:00Z",
  closes_at: "2047-01-11T15:00:00Z",
  attempt_limit: 1,
  offered_needs: [],
  other_offered: [],
  candidates_read: "score",
  admitted_by: "invigilator",
  device_check: "none",
  end_waits_for_answers: false,
  answers_final_when_chosen: false,
  time_warning_minutes: 5,
  results_released: "by_staff",
  candidates_may_cancel: false,
  score_board: false,
  score_reports: false,
  marker_comments_shown: false,
  safe_exam_browser: false,
  marking: { markers: 1 },
  state: "draft",
  created_at: "2046-12-01T08:00:00Z",
  entries: 30,
  rooms: ["Lab 2"],
  entries_waiting: 0,
  replacements: [],
  shared_items: [],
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
    assignments: [{ examination: "exm_2", room }],
    roles: ["invigilator"],
    scopes: [
      "candidates:read",
      "examinations:read",
      "examinations:write",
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
  const { host } = showScreen(<ExaminationScreen id="exm_2" me={me} />);
  await expect.poll(() => host.textContent).toContain(ENGLISH.areas.candidates);
  press(buttonOf(host, ENGLISH.more));
  await drawn();
  return [...host.querySelectorAll("a, button")].map(
    ({ textContent }) => textContent,
  );
}

/** platform/staff-interface#Examination of someone assigned to one room */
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

test("someone assigned to the whole examination is offered its settings and its publication", async () => {
  const texts = await offered("draft", assignedTo(null));

  expect(texts).toContain(WORDS.settings);
  expect(texts).toContain(WORDS.publish(30));
  expect(texts).toContain(WORDS.delete);
});
