import { expect, test } from "vitest";

import { ENGLISH } from "../../../src/locales/english.ts";

import PLATFORM from "../../../../../docs/platform-api/openapi.json" with { type: "json" };

/** The problems whose words the one screen that meets them holds. */
const OF_ONE_SCREEN = [
  "attempt_changed",
  "configuration_not_served",
  "confirmation_required",
  "former_staff_member",
  "mark_stands",
  "no_quit_password",
  "question_not_editable",
  "questions_not_exchangeable",
  "reports_off",
  "result_not_final",
  "room_not_finished",
  "sign_in_failed",
  "staff_member_active",
  "start_code_closed",
  "start_code_not_released",
  "test_changed",
  "too_few_entries",
  "too_many_reports",
];

/** The problems of requests that candidates make. */
const OF_CANDIDATES = [
  "attempt_limit_reached",
  "attempt_not_reviewable",
  "attempt_not_started",
  "attempt_terminated",
  "choice_closed",
  "entry_not_admitted",
  "entry_withdrawn",
  "examination_not_open",
  "examination_settings_refused",
  "examination_suspended",
  "result_chosen",
  "results_not_released",
  "safe_exam_browser_required",
  "start_code_wrong",
  "unknown_access_code",
];

/**
 * The problems that a program alone meets, by a request that no screen sends,
 * or by one that a screen sends only after another: the enrolment after the
 * password, and its confirmation after both.
 */
const OF_PROGRAMS = [
  "enrollment_not_started",
  "idempotency_key_reused",
  "malformed_request",
  "method_not_allowed",
  "no_cohort_scores",
  "password_not_set",
  "position_expired",
  "staff_member_required",
  "test_assembled",
  "unsupported_media_type",
];

test("each problem that staff meet has words of the interface", () => {
  expect(
    [
      ...Object.keys(ENGLISH.problems),
      ...OF_ONE_SCREEN,
      ...OF_CANDIDATES,
      ...OF_PROGRAMS,
    ].sort(),
  ).toEqual(PLATFORM.components.schemas.ProblemCode.enum.toSorted());
});
