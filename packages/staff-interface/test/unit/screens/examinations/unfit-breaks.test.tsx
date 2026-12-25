import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { shownEnd } from "../../../../src/language/time.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../support.tsx";

const WORDS = EXAMINATIONS.examinations;

const END = "2047-01-11T11:00:00Z";
const LATER = "2047-01-11T11:15:00Z";

/** A draft without a common end, and with nothing known of its breaks. */
const ENDLESS: ExaminationInFull = {
  id: "exm_1",
  title: "UTBK",
  test: "tst_1",
  test_version: 1,
  opens_at: "2047-01-11T08:00:00Z",
  closes_at: "2047-01-11T09:00:00Z",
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
  shared_items: [],
};

/** The draft that ends at 11:00, before the breaks of 1 entry may be over. */
const DRAFT: ExaminationInFull = {
  ...ENDLESS,
  ends_at: END,
  break_minutes: 15,
  unfit_breaks: { entries: 1, finishes_at: LATER },
};

/** The page of the examination `read` gives, told whether it was changed. */
function shown(read: (isChanged: boolean) => ExaminationInFull) {
  const changes: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined && path === "/v1/examinations/exm_1") {
      changes.push(JSON.parse(body));
    }
    return read(changes.length > 0);
  });
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  return { host, changes };
}

/** platform/staff-interface#Later end taken */
test("staff told of a break that may not fit take the later end offered, and are told no more", async () => {
  const { host, changes } = shown((isChanged) =>
    isChanged
      ? { ...DRAFT, ends_at: LATER, unfit_breaks: { entries: 0 } }
      : DRAFT,
  );
  const told = WORDS.breaksUnfit(1, shownEnd(END, "en"));
  const later = shownEnd(LATER, "en");
  await expect.poll(() => host.textContent).toContain(told);
  expect(host.textContent).toContain(WORDS.breaksFitBy(later));

  press(buttonOf(host, WORDS.endLater(later)));

  await expect.poll(() => host.textContent).not.toContain(told);
  expect(changes).toEqual([{ ends_at: "2047-01-11T11:15:00.000Z" }]);
});

test("an end within a minute is offered as the minute after it", async () => {
  const { host } = shown(() => ({
    ...DRAFT,
    unfit_breaks: { entries: 1, finishes_at: "2047-01-11T11:14:30Z" },
  }));
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.breaksFitBy(shownEnd(LATER, "en")));
});

test("breaks without a limit are told without an end that would do, and with the way to limit them", async () => {
  const { host } = shown(() => ({
    ...ENDLESS,
    ends_at: END,
    unfit_breaks: { entries: 2 },
  }));
  await expect.poll(() => host.textContent).toContain(WORDS.breaksWithoutEnd);
  expect(host.querySelector('a[href$="/exm_1/settings"]')).not.toBeNull();
});

test("a draft whose breaks could not be checked says so, and one without an end says nothing of them", async () => {
  const { host } = shown(() => ({ ...ENDLESS, ends_at: END }));
  await expect.poll(() => host.textContent).toContain(WORDS.breaksUnchecked);

  const other = shown(() => ENDLESS);
  await expect
    .poll(() => other.host.textContent)
    .toContain(WORDS.publicationPurpose);
  expect(other.host.textContent).not.toContain(WORDS.breaksUnchecked);
});
