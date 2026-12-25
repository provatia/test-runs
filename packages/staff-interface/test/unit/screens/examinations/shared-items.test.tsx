import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  settle,
  showScreen,
} from "../../../support.tsx";

const WORDS = EXAMINATIONS.examinations;

/**
 * The draft of the afternoon examination, of 30 entries, which shares 2
 * questions it does not share on purpose with the morning examination.
 */
const AFTERNOON: ExaminationInFull = {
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
  rooms: [],
  entries_waiting: 0,
  replacements: [],
  shared_items: [
    {
      examination: "exm_1",
      title: "UTBK, morning",
      items: 2,
      qti_identifiers: ["q1", "q7"],
    },
  ],
};

/** platform/staff-interface#Afternoon examination about to be published */
test("the page of a draft and the confirmation of its publication name each examination it shares questions with", async () => {
  const asked = answerRequests(() => AFTERNOON);
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_2"
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  const named = WORDS.sharedWith("UTBK, morning", 2);
  await expect.poll(() => host.textContent).toContain(named);

  press(buttonOf(host, WORDS.publish(30)));
  await drawn();

  const dialog = document.querySelector("dialog");
  expect(dialog?.textContent).toContain(`${named}: q1 q7`);
  expect(asked().filter((path) => path.endsWith("/publication"))).toEqual([]);
  settle();
  press(buttonOf(dialog ?? host, WORDS.publish(30)));
  await expect
    .poll(() => asked().filter((path) => path.endsWith("/publication")))
    .toEqual(["/v1/examinations/exm_2/publication"]);
});

test("a draft whose shared questions could not be checked says so", async () => {
  answerRequests(() => ({ ...AFTERNOON, shared_items: undefined }));
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_2"
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.sharedUnchecked);
});
