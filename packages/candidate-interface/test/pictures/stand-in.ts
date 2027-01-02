/**
 * What the pages of the gallery are answered with: the files of the build,
 * and the answers of the assessment platform and of the kernel that lead to
 * a page. No service runs, so each page shows the same on any machine.
 */
import type { Page } from "@playwright/test";
import type {
  AttemptId,
  AttemptReview,
  AttemptStatus,
  CandidateSession,
  ItemKey,
  ItemView,
  ResponseId,
} from "@provatia/kernel-client";
import type {
  AttemptAccess,
  CandidateEntry,
  CandidateResult,
  CandidateResults,
  EndedEntryToken,
  Entered,
  LookedUpReport,
  ScoreBoard,
} from "@provatia/platform-client";
import {
  answerWith as answerPage,
  type Answers,
  refusal,
} from "@provatia/platform-testing/stand-in";

import { REFUSED as ENDED, WAITING as ENTRY } from "../entry.ts";

/** The build of the candidate pages. */
export const BUILD = new URL("../../dist/", import.meta.url);

/** The address of the kernel, which the stand-in answers for. */
const KERNEL = "https://kernel.gallery.invalid";

/** An entry that waits for an invigilator. */
export const WAITING: CandidateEntry = {
  ...ENTRY,
  examination_title: "Physics, first sitting",
  interface_languages: [],
};

/** What its entry token reads once it is refused. */
export const REFUSED: EndedEntryToken = { ...ENDED, interface_languages: [] };

/** An entry whose candidate may start. */
export const ADMITTED: CandidateEntry = { ...WAITING, state: "admitted" };

/** The title of the examination that an entry was moved to. */
export const MOVED_TO = "Physics, make-up sitting";

/** An entry whose score board is on. */
export const ON_BOARD = {
  entry_number: 4817,
  score_board: "exm_06hzp1s9q4d4m8qz7v3d5r8tvw",
} as const;

/** The outcomes of a test with three sections. */
export const OUTCOMES: CandidateResult["outcomes"] = (
  [
    ["SCORE", "Total", 412, 550],
    ["TWK", "Tes Wawasan Kebangsaan (TWK)", 95, 150],
    ["TIU", "Tes Intelegensia Umum (TIU)", 115, 175],
    ["TKP", "Tes Karakteristik Pribadi (TKP)", 202, 225],
  ] as const
).map(([identifier, label, value, maximum]) => ({
  identifier,
  label,
  value: { base: { float: value } },
  maximum,
}));

/** The same, where each section asks for a least value. */
export const WITH_LEAST_VALUES = OUTCOMES.map((outcome) => {
  const least = new Map([
    ["TWK", 65],
    ["TIU", 80],
    ["TKP", 166],
  ]).get(outcome.identifier);
  return least === undefined ? outcome : { ...outcome, pass_score: least };
});

/** A final result with the outcomes of three sections. */
export const RESULT: CandidateResult = {
  attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvw",
  examination_title: "Physics, first sitting",
  completed_at: "2027-01-11T02:41:07Z",
  status: "final",
  cut_short: false,
  terminated: false,
  outcomes: OUTCOMES,
};

/** The result of an essay that awaits a mark, of one outcome. */
export const AWAITING_MARK: CandidateResult = {
  ...RESULT,
  status: "awaiting_marking",
  outcomes: [{ identifier: "SCORE", maximum: 40 }],
};

/** The outcomes whose total rests on a score still awaited. */
const WITHOUT_TOTAL = OUTCOMES.map(({ value, ...outcome }) =>
  value && outcome.identifier !== "SCORE" ? { ...outcome, value } : outcome,
);

/** A result whose total adds the score of an interview not held yet. */
export const AWAITING_INTERVIEW: CandidateResult = {
  ...RESULT,
  status: "awaiting_outcome",
  outcomes: [
    ...WITHOUT_TOTAL,
    { identifier: "INTERVIEW", label: "Wawancara", maximum: 100 },
  ],
};

/** A result whose total rests on cohort scores that are computed again. */
export const COMPUTED_AGAIN: CandidateResult = {
  ...RESULT,
  status: "awaiting_cohort_scores",
  outcomes: WITHOUT_TOTAL,
};

/** The result of two essays whose candidate reads their markers' comments. */
export const COMMENTED: CandidateResult = {
  ...RESULT,
  outcomes: [
    {
      identifier: "SCORE",
      value: { base: { float: 7 } },
      maximum: 10,
    },
  ],
  marker_comments: [
    {
      number: 3,
      comments: ["Use <b>more</b> detail\nSee line 2."],
      score_corrected: false,
    },
    {
      number: 4,
      comments: [
        "You answer the question in the first paragraph and give two reasons for it. The second reason repeats the first in other words, so the essay ends where it began. Name one thing that would change your mind.",
        "Clear and well ordered. A third reason would carry it further.",
      ],
      score_corrected: true,
    },
  ],
};

/** A final rank of {@link RESULT}, 2 of 119, in place of which `more` stands. */
export function rankOf(
  more: Partial<NonNullable<CandidateResults["rank"]>> = {},
): NonNullable<CandidateResults["rank"]> {
  return {
    rank: 2,
    ranked: 119,
    attempt: RESULT.attempt,
    final: true,
    to_rank: 0,
    ...more,
  };
}

/** The label of the cut of a rank. */
export const CUT_LABEL = "3 times the 40 places";

/** What the candidate of an entry reads, whose results are `results`. */
export function read(
  results: readonly CandidateResult[],
  more: Partial<CandidateResults> = {},
): CandidateResults {
  return {
    reviewable: false,
    solutions_readable: false,
    attempts_left: 0,
    rank_to_come: false,
    results: [...results],
    ...more,
  };
}

/** What the first of three attempts at a practice test still open reads. */
export const PRACTISED = read([RESULT], {
  reviewable: true,
  solutions_readable: true,
  attempts_left: 2,
  ranked_attempt: "first",
  rank: rankOf({ rank: 3, ranked: 812, final: false, to_rank: 4 }),
  closes_at: "2027-03-31T16:59:00Z",
});

/** The score report of {@link RESULT}, as anyone looks it up. */
export const REPORT = {
  number: "7K3M9QX2T4HW8RNC",
  state: "issued",
  organization_name: "Example School",
  examination_title: "Physics, first sitting",
  name: "Ani Wulandari",
  entry_number: ON_BOARD.entry_number,
  completed_at: RESULT.completed_at,
  outcomes: OUTCOMES,
  issued_at: "2027-01-12T01:00:00Z",
} satisfies LookedUpReport;

/** The report that it took the place of, where a state has one. */
export const REPLACED = {
  number: "4HW8RNC7K3M9QX2T",
  withdrawn_at: "2027-01-12T01:00:00Z",
} satisfies CandidateResult["report_replaces"];

/** The request of the document of that report. */
export const REPORT_DOCUMENT = `POST /v1/entry/reports/${REPORT.number}/document`;

/**
 * A score board with a page of `rows` rows, of which the last
 * `awaiting_score` have no total.
 */
export function board(
  rows: number,
  more: Partial<ScoreBoard> = {},
): ScoreBoard {
  return {
    title: "Physics, first sitting",
    closed: false,
    outcomes: OUTCOMES.map(({ identifier, label = "", maximum = 0 }) => ({
      identifier,
      label,
      maximum,
    })),
    rows: Array.from({ length: rows }, (_, index) => ({
      number: ON_BOARD.entry_number + 97 * index,
      values: [412, 95, 115, 202].map((value, outcome) =>
        outcome === 0 && index >= rows - (more.awaiting_score ?? 0)
          ? null
          : { base: { float: value - index } },
      ),
    })),
    awaiting_score: 0,
    page: 1,
    pages: 1,
    ...more,
  };
}

/** What the platform answers an access code with, whose entry is `entry`. */
export function entered(entry: CandidateEntry): Entered {
  return { entry_token: "ent_gallery", candidate_entry: entry };
}

/** What the player opens an attempt with, from the stand-in. */
const ACCESS: AttemptAccess = {
  kernel_url: `${KERNEL}/`,
  attempt: RESULT.attempt,
  candidate_session_token: "cst_gallery",
};

/** The one item of the attempts. */
const ITEM = "I1" as ItemKey;

/** What {@link ITEM} shows. */
export const ITEM_TEXT = [
  "Red planet",
  "Which planet is known as the red planet?",
  "Venus",
  "Mars",
];

/** The markup of {@link ITEM}. */
const MARKUP = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="red-planet" title="Red planet" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is known as the red planet?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/** An attempt in progress at {@link ITEM}. */
const TAKEN: AttemptStatus = {
  attempt: ACCESS.attempt as AttemptId,
  state: "in_progress",
  version: 1,
  position: ITEM,
  position_change: "started",
  awaiting_stage: false,
  remaining_times: [],
  time_warning_minutes: 5,
};

/** That attempt once `change` has completed it. */
function completedBy(change: AttemptStatus["position_change"]): AttemptStatus {
  return { ...TAKEN, state: "completed", version: 2, position_change: change };
}

const VIEW: ItemView = {
  ...TAKEN,
  item: ITEM,
  number: 1,
  test_part_last_number: 1,
  markup: MARKUP,
  stimuli: [],
  rubric_blocks: [],
  revision: 0,
  responses: {},
  portable_custom_interactions: [],
  moves: {
    next: false,
    previous: false,
    items: [ITEM],
    first_number: 1,
    answered: [],
    chosen_labels: {},
    without_interaction: [],
    closed_unanswered: [],
    end_test_part: false,
    end_test: true,
    next_submits: false,
    next_needs_response: false,
    next_ends_test: false,
  },
  item_state: "interacting",
  submission_shows: false,
  submission_mode: "individual",
  validate_responses: false,
  test_feedback: [],
  comments_allowed: false,
  end_waits_for_answers: false,
  asset_urls_valid_seconds: 5400,
};

/** The session of the attempt `status`. */
function session(status: AttemptStatus): CandidateSession {
  return {
    ...status,
    supports: { active: [], offered: [], prohibited: [] },
  };
}

/**
 * The answers that open the attempt, also in a page loaded again, each time
 * with another candidate session token.
 */
export const OPEN_ATTEMPT: Answers = {
  "POST /v1/entry/attempts": ACCESS,
  "POST /v1/entry/candidate-session-tokens": () => ({
    ...ACCESS,
    candidate_session_token: `cst_${crypto.randomUUID()}`,
  }),
  "GET /v1/candidate-session": session(TAKEN),
  [`GET /v1/attempts/${TAKEN.attempt}/item`]: VIEW,
};

/** The answers for an attempt that `change` completes at once. */
export function endedBy(change: AttemptStatus["position_change"]): Answers {
  return {
    ...OPEN_ATTEMPT,
    [`GET /v1/attempts/${TAKEN.attempt}/state`]: completedBy(change),
  };
}

const REVIEW: AttemptReview = {
  ...completedBy("ended"),
  asset_urls_valid_seconds: 5400,
  result_status: "final",
  review_policy: "responses",
  test_feedback: [],
  not_presented: [],
  not_reviewable: [],
  items: [
    {
      item: ITEM,
      number: 1,
      markup: MARKUP,
      stimuli: [],
      portable_custom_interactions: [],
      responses: {
        ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
      },
    },
  ],
};

/** The request of a candidate session token for the review of {@link RESULT}. */
export const REVIEW_TOKEN = `POST /v1/entry/attempts/${TAKEN.attempt}/candidate-session-tokens`;

/** The answers that open the review of {@link RESULT}. */
export const REVIEWED: Answers = {
  [REVIEW_TOKEN]: ACCESS,
  "GET /v1/candidate-session": session(completedBy("ended")),
  [`GET /v1/attempts/${TAKEN.attempt}/state`]: completedBy("ended"),
  [`GET /v1/attempts/${TAKEN.attempt}/item`]: refusal(409, "attempt_open"),
  [`GET /v1/attempts/${TAKEN.attempt}/review`]: REVIEW,
};

/** Has `page` answered with the files of the build, and with `answers`. */
export async function answerWith(page: Page, answers: Answers): Promise<void> {
  await answerPage(
    page,
    (path) => {
      const [, file] = /^\/candidate\/(.*)$/.exec(path) ?? [];
      return path.startsWith("/reports/")
        ? new URL("report.html", BUILD)
        : file === undefined
          ? undefined
          : new URL(file === "" ? "index.html" : file, BUILD);
    },
    answers,
  );
}

/** The answers of an entry whose results are `results`. */
export const released = (...results: Parameters<typeof read>): Answers => ({
  "POST /v1/entry": entered({
    ...WAITING,
    state: "completed",
    examination_state: "closed",
    results_readable: true,
    ...(results[1]?.rank === undefined ? {} : ON_BOARD),
  }),
  "GET /v1/entry/results": read(...results),
});

/** The request that keeps or cancels {@link RESULT}. */
export const CHOICE = `POST /v1/entry/attempts/${RESULT.attempt}/choice`;

/** The entry of an attempt whose result its candidate may cancel. */
export const COMPLETED: CandidateEntry = {
  ...WAITING,
  state: "completed",
  candidates_may_cancel: true,
  result_choice: "open",
};

/** The answers that offer that choice. */
export const OFFERED: Answers = {
  "POST /v1/entry": entered(COMPLETED),
  "GET /v1/entry/choice": RESULT,
  [CHOICE]: { attempt: RESULT.attempt, choice: "cancelled" },
};

/** The answers of an admitted entry `more` differs in. */
export const admitted = (more: Partial<typeof ADMITTED> = {}): Answers => ({
  "POST /v1/entry": entered({ ...ADMITTED, ...more }),
});
