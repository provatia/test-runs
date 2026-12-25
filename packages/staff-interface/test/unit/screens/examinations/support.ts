/** What the tests of an examination's screens share. */
import type { ExaminationInFull } from "@provatia/platform-client";

/**
 * A draft whose results and solutions its candidates read as each attempt
 * ends.
 */
export const DRAFT: ExaminationInFull = {
  id: "exm_1",
  title: "Mars",
  test: "tst_1",
  test_version: 1,
  opens_at: "2027-01-11T08:00:00Z",
  closes_at: "2027-01-11T10:00:00Z",
  attempt_limit: 1,
  offered_needs: [],
  other_offered: [],
  candidates_read: "score_responses_and_solutions",
  admitted_by: "automatic",
  device_check: "none",
  end_waits_for_answers: false,
  answers_final_when_chosen: false,
  time_warning_minutes: 5,
  results_released: "at_completion",
  solutions_shown: "at_completion",
  candidates_may_cancel: false,
  score_board: false,
  safe_exam_browser: false,
  score_reports: false,
  marker_comments_shown: false,
  marking: { markers: 1 },
  state: "draft",
  created_at: "2026-12-01T08:00:00Z",
  entries: 0,
  entries_waiting: 0,
  replacements: [],
  rooms: [],
};

/** A refusal of the status `status`. */
export function refusal(
  status: number,
  code: string,
): readonly [object, object] {
  return [
    { type: "about:blank", title: "", status, code, detail: "" },
    { status, headers: { "Content-Type": "application/problem+json" } },
  ];
}
