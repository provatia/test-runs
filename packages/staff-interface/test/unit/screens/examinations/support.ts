/** What the tests of an examination's screens share. */
import type {
  Entry,
  ExaminationInFull,
  ExaminationRoom,
  ListedExamination,
  Me,
  ObservationCounts,
  ObservedEntry,
  Test,
} from "@provatia/platform-client";
import { onTestFinished, vi } from "vitest";

import type { Read } from "../../../../src/api/operation.ts";

/**
 * Holds the clock until the test finishes on the morning of 4 January 2027,
 * when none of the examinations below has opened.
 */
export function holdClock(): void {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2027, 0, 4, 8) });
  onTestFinished(() => {
    vi.useRealTimers();
  });
}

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
  covers_every_entry: true,
  entries_not_taken: 0,
  codes_used: false,
  entries_waiting: 0,
  replacements: [],
  rooms: [],
  without_room: { entries: 0, without_attempt: 0 },
};

/** The test `id` titled `title`, which declares no score of its own. */
export function titledTest(
  id: string,
  title: string,
  of: Partial<Test> = {},
): Test {
  return {
    id,
    title,
    version: 1,
    outcomes: [],
    parts: [],
    timed_units: [],
    candidate_needs: { parts: [], scores: [] },
    device_check: "none",
    shows_solutions: false,
    draws_items: false,
    created_at: "2027-01-02T07:05:00Z",
    ...of,
  };
}

/** What is answered at `path`: the test of a draft, or else a list of nothing. */
export function testOrNothing(path: string): object {
  return path.startsWith("/v1/tests/")
    ? titledTest("tst_1", "Mars")
    : { data: [] };
}

/** What a test reads that changes nothing of it. */
export const READ_ONCE: Read = { tag: '"1"', renew: () => Promise.resolve() };

/** The candidate `name`, who writes, and of whom nothing was heard `since`. */
export function cutOffEntry(name: string, since: string): ObservedEntry {
  return {
    id: `ent_${name}`,
    candidate_record: `cnd_${name}`,
    name,
    room: null,
    state: "admitted",
    attempt: {
      id: `att_${name}`,
      state: "in_progress",
      break_held: false,
      cut_short: false,
      items_presented: 3,
      items_responded: 2,
      remaining_times: [],
      last_heard_at: since,
    },
  };
}

/** As {@link cutOffEntry}, of one who is paused. */
export function pausedSince(name: string, since: string): ObservedEntry {
  const { attempt, ...entry } = cutOffEntry(name, since);
  return attempt === undefined
    ? entry
    : { ...entry, attempt: { ...attempt, state: "suspended" } };
}

/** The counts of a room in which nobody is. */
export const EMPTY_ROOM: ObservationCounts = {
  waiting: 0,
  waiting_to_go_on: 0,
  suspended: 0,
  on_break: 0,
  cut_off: 0,
  awaiting_engine: 0,
  writing: 0,
  not_started: 0,
  absent: 0,
  still_to_come: 0,
  refused: 0,
  completed: 0,
  may_start_again: 0,
  may_cancel_result: 0,
  withdrawn: 0,
  examination_suspended: false,
  cut_short: 0,
  timed_units: [],
};

/**
 * The room `name` of an examination, with `entries` that have not begun, and
 * the `hours` of its own if given.
 */
export function roomWith(
  name: string,
  entries: number,
  hours: Pick<ExaminationRoom, "opens_at" | "closes_at"> = {},
): ExaminationRoom {
  return { name, ...hours, entries, without_attempt: entries };
}

/** A coordinator, of an organisation that holds no photos. */
export const COORDINATOR = {
  assignments: [],
  photos_held: false,
  roles: ["coordinator"],
  scopes: [
    "candidates:read",
    "examinations:read",
    "examinations:write",
    "entries:write",
    "invigilation:read",
  ],
} satisfies Partial<Me> as unknown as Me;

/**
 * An invigilator who is assigned to "Lab 2" of {@link DRAFT} alone, and who
 * enters candidates.
 */
export const INVIGILATOR_OF_LAB_2: Me = {
  ...COORDINATOR,
  assignments: [{ examination: DRAFT.id, room: "Lab 2" }],
  roles: ["invigilator"],
  scopes: ["candidates:write", "entries:write"],
};

/**
 * A listed examination of the title `title`, open on the morning of `day`
 * January 2027 wherever the test runs.
 */
export function listed(
  title: string,
  day: number,
  of: Partial<ListedExamination> = {},
): ListedExamination {
  return {
    ...DRAFT,
    id: `exm_${title}`,
    title,
    state: "published",
    opens_at: new Date(2027, 0, day, 8).toISOString(),
    closes_at: new Date(2027, 0, day, 10).toISOString(),
    ...of,
  };
}

/** The entry of the candidate `name`, who never entered their code. */
export function absentEntry(name: string, of: Partial<Entry> = {}): Entry {
  return {
    id: `ent_${name}`,
    candidate_record: `cnd_${name}`,
    name,
    reference: `2027-${name}`,
    state: "absent",
    attempt_count: 0,
    attempt_open: false,
    context_values: {},
    room: null,
    created_at: "2026-12-01T08:00:00Z",
    ...of,
  };
}

/** The access code `code` of an entry just added, with its link. */
export function issued(code: string): Pick<Entry, "access_code" | "entry_url"> {
  return {
    access_code: code,
    entry_url: `https://platform.example/candidate/#${code}`,
  };
}

/** A refusal of the status `status`, for the fields of `errors`. */
export function refusal(
  status: number,
  code: string,
  errors: readonly object[] = [],
): readonly [object, object] {
  return [
    { type: "about:blank", title: "", status, code, detail: "", errors },
    { status, headers: { "Content-Type": "application/problem+json" } },
  ];
}

/** Chooses the option `value` of the select of `host` labelled `label`. */
export function choose(host: HTMLElement, label: string, value: string): void {
  const select = [...host.querySelectorAll("select")].find(
    ({ labels }) => labels[0]?.textContent === label,
  );
  if (select === undefined) {
    throw new Error(`no select is labelled ${label}`);
  }
  select.value = value;
  select.dispatchEvent(new Event("change", { bubbles: true }));
}

/**
 * The draft of the afternoon examination, of 30 entries, which shares 2
 * questions with the morning examination.
 */
export const AFTERNOON: ExaminationInFull = {
  ...DRAFT,
  id: "exm_2",
  title: "UTBK, afternoon",
  entries: 30,
  shared_items: [
    {
      examination: "exm_1",
      title: "UTBK, morning",
      opens_at: "2027-01-10T02:00:00Z",
      same_test: false,
      items: 2,
      titles: ["Kinship", "Tides"],
    },
  ],
};
