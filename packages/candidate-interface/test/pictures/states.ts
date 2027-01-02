/**
 * The pages of the candidate interface in each of their states, and how each
 * is reached: what the stand-in answers, and what the candidate does.
 */
import { expect, type Page } from "@playwright/test";
import type { LookedUpReport } from "@provatia/platform-client";
import { type Answers, refusal } from "@provatia/platform-testing/stand-in";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { COMMENT_STRINGS } from "../../src/locales/comments.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { CHOICE_LABELS, LANGUAGE_NAMES } from "../../src/locales/languages.ts";
import type { Language, Strings } from "../../src/locales/locale.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { SCORE_STRINGS } from "../../src/locales/score.ts";
import { NOT_FOUND_STRINGS } from "../../src/locales/not-found.ts";
import { grouped } from "../../src/page/symbols.ts";
import { PRODUCT } from "../../src/page/title.ts";
import { PAGES } from "../page.ts";
import { addressOfReport, NOT_KEPT } from "./signed-report.ts";
import {
  ADMITTED,
  admitted,
  answerWith,
  AWAITING_INTERVIEW,
  AWAITING_MARK,
  board,
  CHOICE,
  COMMENTED,
  COMPLETED,
  COMPUTED_AGAIN,
  CUT_LABEL,
  endedBy,
  entered,
  ITEM_TEXT,
  MOVED_TO,
  OFFERED,
  ON_BOARD,
  PRACTISED,
  rankOf,
  read,
  REFUSED,
  released,
  REPLACED,
  REPORT,
  REPORT_DOCUMENT,
  RESULT,
  REVIEW_TOKEN,
  REVIEWED,
  WAITING,
  WITH_LEAST_VALUES,
} from "./stand-in.ts";

/** Every word of the pages in `language`, whose first and later ones `pages` are. */
const wordsIn = (language: Language, pages: Strings) => ({
  pages,
  attempt: ATTEMPT_STRINGS[language],
  board: BOARD_STRINGS[language],
  comments: COMMENT_STRINGS[language],
  report: REPORT_STRINGS[language],
  notFound: NOT_FOUND_STRINGS[language],
  score: SCORE_STRINGS[language],
  choice: CHOICE_LABELS[language],
  languages: LANGUAGE_NAMES,
  product: PRODUCT,
});

/** The words of the pages, by language. */
export const WORDS = {
  en: wordsIn("en", ENGLISH),
  id: wordsIn("id", INDONESIAN),
};

/** The words of the pages in one language. */
type Words = ReturnType<typeof wordsIn>;

/** What the pages show of the answers besides their strings. */
export const DATA = [
  WAITING.examination_title,
  WAITING.name,
  WAITING.reference,
  WAITING.organization_name,
  MOVED_TO,
  REPORT.organization_name,
  ...AWAITING_INTERVIEW.outcomes.map(({ label = "" }) => label),
  CUT_LABEL,
  ...ITEM_TEXT,
  ...(COMMENTED.marker_comments ?? []).flatMap(({ comments }) => comments),
  // Numbers, a report's in groups, times, the address of the score board, and
  // what stands after a rank or for a value that is not there.
  /^\d+%?$/,
  /^\w{4}( \w{4}){3}$/,
  /^(\w+ \d+, 2\d{3}|\d+ \w+ 2\d{3}).*$/,
  /^https:\/\/school\.example\/candidate\/board\.html#exm_\w+$/,
  /^[:–]$/,
];

/** The access code of an entry. */
export const CODE = "7K3M9QX2T4HW";

/** The address with an access code, as a QR code opens it. */
export const WITH_CODE = `${PAGES}#${CODE}`;

/** The examination that an entry was moved to. */
const MOVED = { title: MOVED_TO, opens_at: "2027-01-18T01:00:00Z" } as const;

/** When each page is shown: the day before the examination. */
const DAY_BEFORE = "2027-01-10T02:00:00Z";

/** How a page is reached, beyond opening its address. */
export interface Shown {
  readonly at?: string;
  readonly answers?: Answers;
  /** Whether the browser is Safe Exam Browser, which gives a page an API. */
  readonly isInSafeExamBrowser?: boolean;
  /** What the candidate does there, until the page is in its state. */
  readonly then?: (page: Page) => Promise<void>;
}

/** Presses the button `name` of `page`. */
const press = (name: string) => async (page: Page) => {
  await page.getByRole("button", { name, exact: true }).click();
};

/** Waits for `text` on `page`. */
const see = (text: string) => async (page: Page) => {
  await expect(page.getByText(text).first()).toBeVisible();
};

/** Expects no button `name` on `page`. */
const lack = (name: string) => async (page: Page) => {
  await expect(page.getByRole("button", { name, exact: true })).toHaveCount(0);
};

/** Takes each of `steps` on `page`. */
const each =
  (...steps: readonly ((page: Page) => Promise<void>)[]) =>
  async (page: Page) => {
    for (const step of steps) {
      await step(page);
    }
  };

/**
 * Each page in each of its states, by the name of its screenshots, reached
 * by the words of the pages in one language.
 */
export const statesIn = ({
  pages,
  report,
  notFound,
}: Words): Readonly<Record<string, Shown>> => ({
  entry: { at: "/candidate/" },
  "entry, the code not known": {
    answers: { "POST /v1/entry": refusal(422, "unknown_access_code") },
    then: see(pages.entry.unknownCode),
  },
  // platform/candidate-interface#Too early
  "entry, too early": {
    answers: {
      "POST /v1/entry": refusal(409, "examination_not_open", {
        opens_at: "2027-01-11T01:00:00Z",
      }),
    },
    then: see(pages.entry.retry),
  },
  "entry, in Safe Exam Browser alone": {
    answers: {
      "POST /v1/entry": refusal(403, "safe_exam_browser_required", {
        configuration: "https://school.example/examination.seb",
      }),
    },
    then: see(pages.entry.openSafeExamBrowser),
  },
  waiting: { answers: { "POST /v1/entry": entered(WAITING) } },
  // platform/candidate-interface#Refused while waiting
  "waiting, not let in": {
    answers: { "POST /v1/entry": entered(WAITING), "GET /v1/entry": REFUSED },
    then: see(pages.refused.title),
  },
  // platform/candidate-interface#Code opened in the tab of an entry
  "waiting, another code opened": {
    answers: { "POST /v1/entry": entered(WAITING), "GET /v1/entry": "never" },
    then: each(async (page) => {
      await page.goto(`${PAGES}#0000AAAA0000`);
    }, see(pages.otherCode.explanation)),
  },
  start: { answers: admitted() },
  "start, with a score board and an earlier result": {
    answers: {
      ...admitted({
        ...ON_BOARD,
        results_readable: true,
        to_pass: WITH_LEAST_VALUES.slice(1),
        penalty: {
          wrong_answer: "points",
          sections: [],
          no_answer: "nothing",
        },
      }),
      "GET /v1/entry/results": read([RESULT], { reviewable: true }),
    },
  },
  "start, pressed": {
    answers: { ...admitted(), "POST /v1/entry/attempts": "never" },
    then: each(press(pages.start.start), see(pages.reading)),
  },
  "start, the start code wrong": {
    answers: {
      ...admitted({ start_code: true }),
      "POST /v1/entry/attempts": refusal(422, "start_code_wrong"),
    },
    then: each(
      async (page) => {
        await page.getByLabel(pages.start.startCode).fill("4F7K");
      },
      press(pages.start.start),
      see(pages.start.startCodeWrong),
    ),
  },
  "start, suspended": {
    answers: admitted({ examination_suspended: true }),
    then: see(pages.start.suspended),
  },
  "start, the device to check": {
    answers: admitted({ device_check: "sound" }),
  },
  "start, the sound played": {
    answers: admitted({ device_check: "sound" }),
    then: each(
      press(pages.deviceCheck.play),
      see(pages.deviceCheck.soundQuestion),
    ),
  },
  "start, the device check failed": {
    answers: admitted({ device_check: "sound" }),
    then: each(
      press(pages.deviceCheck.play),
      press(pages.deviceCheck.notHeard),
    ),
  },
  "start, the device check passed": {
    answers: admitted({ device_check: "sound" }),
    then: each(press(pages.deviceCheck.play), press(pages.deviceCheck.heard)),
  },
  end: {
    answers: { ...admitted(), ...endedBy("ended") },
    then: each(
      press(pages.start.start),
      see(pages.end.allSaved(pages.end.ended)),
    ),
  },
  "end, terminated": {
    answers: { ...admitted(), ...endedBy("terminated") },
    then: each(press(pages.start.start), see(pages.end.askWhy)),
  },
  "end, the result to keep or cancel": { answers: OFFERED },
  "end, the cancel to confirm": {
    answers: OFFERED,
    then: press(pages.choice.cancel),
  },
  "end, the result cancelled": {
    answers: OFFERED,
    then: each(
      press(pages.choice.cancel),
      press(pages.choice.confirm),
      see(pages.choice.cancelled),
    ),
  },
  // platform/candidate-interface#Cancelled result whose score a rescoring corrected
  "end, a cancelled result whose score changed": {
    answers: {
      ...OFFERED,
      "POST /v1/entry": entered({ ...COMPLETED, result_choice: "reopened" }),
    },
  },
  "result, of one outcome, a mark awaited": {
    answers: released([AWAITING_MARK]),
  },
  // platform/candidate-interface#Interview still to come
  "result, an interview still to come": {
    answers: released([AWAITING_INTERVIEW]),
  },
  // platform/candidate-interface#Scores computed again
  "result, its scores computed again": {
    answers: released([COMPUTED_AGAIN]),
  },
  // platform/results-release#Score corrected after release
  // platform/candidate-interface#Section scores and rank
  // platform/candidate-interface#Four outcomes on a small screen
  // platform/ranks#Cut read by a candidate
  "result, with a rank, a review, and a score report": {
    answers: released(
      [
        {
          ...RESULT,
          outcomes: WITH_LEAST_VALUES,
          corrected_at: "2027-02-03T10:00:00Z",
          report_number: REPORT.number,
        },
      ],
      {
        reviewable: true,
        cut_label: CUT_LABEL,
        rank: rankOf({
          cut: { entries_within: 120, within: true, eligible: true },
        }),
      },
    ),
  },
  // platform/candidate-interface#Rank read before the last mark
  "result, a rank that is not final": {
    answers: released([RESULT], {
      cut_label: CUT_LABEL,
      rank: rankOf({ rank: 1, ranked: 28, final: false, to_rank: 1 }),
    }),
  },
  // platform/candidate-interface#Practice test read at its end
  "result, of the first of three attempts at a practice test": {
    answers: { ...released([RESULT]), "GET /v1/entry/results": PRACTISED },
  },
  "result, with the comments of its markers": {
    answers: released([COMMENTED]),
  },
  // platform/candidate-interface#Result without a score
  "result, without a score": {
    answers: released([
      {
        ...RESULT,
        outcomes: RESULT.outcomes
          .slice(0, 1)
          .map((outcome) => ({ ...outcome, value: { base: null } })),
        report_absence: "no_score",
      },
    ]),
    then: see(pages.result.withoutScore),
  },
  // platform/score-reports#Terminated attempt
  // platform/score-reports#Result before its report
  "result, of two attempts": {
    answers: released([
      {
        ...RESULT,
        attempt: "att_first",
        completed_at: "2027-01-10T02:41:07Z",
        terminated: true,
        report_absence: "terminated",
      },
      { ...RESULT, report_absence: "pending" },
    ]),
  },
  review: {
    answers: { ...released([RESULT], { reviewable: true }), ...REVIEWED },
    then: each(press(pages.result.review), see("Which planet")),
  },
  // platform/candidate-interface#Closed without an attempt
  closed: {
    answers: {
      "POST /v1/entry": entered({
        ...WAITING,
        state: "absent",
        examination_state: "closed",
      }),
    },
    then: see(pages.closed.notTaken),
  },
  // platform/score-board#Board in Indonesian
  "score board": {
    at: "/candidate/board.html#exm_1",
    answers: {
      "GET /v1/score-boards/exm_1": board(4, { awaiting_score: 1, pages: 3 }),
    },
  },
  "score board, closed and empty": {
    at: "/candidate/board.html#exm_1",
    answers: { "GET /v1/score-boards/exm_1": board(0, { closed: true }) },
  },
  "score board, off": {
    at: "/candidate/board.html#exm_1",
    answers: { "GET /v1/score-boards/exm_1": refusal(404, "not_found") },
  },
  lookup: { at: "/reports/" },
  "lookup, a report issued": {
    at: `/reports/${REPORT.number}`,
    answers: { [`GET /v1/reports/${REPORT.number}`]: REPORT },
    then: see(report.lookUp.isIssued),
  },
  "lookup, no report": {
    at: `/reports/${REPORT.number}`,
    answers: {
      [`GET /v1/reports/${REPORT.number}`]: refusal(404, "not_found"),
    },
    then: see(notFound.unknown),
  },
  "lookup, a report not kept": {
    at: addressOfReport(),
    answers: NOT_KEPT,
    then: see(notFound.signed()),
  },
});

/** What `sentence`, a string about one piece of data, says before it. */
export const opening = (sentence: (data: string) => string) =>
  sentence("\n").split("\n")[0] ?? "";

/**
 * The states that differ from {@link statesIn} in their words alone, which
 * need no screenshot.
 */
export const saidIn = ({
  pages,
  report,
}: Words): Readonly<Record<string, Shown>> => ({
  // platform/candidate-interface#Moved to another examination
  "entry, moved to another examination": {
    answers: {
      "POST /v1/entry": refusal(409, "entry_moved", {
        examination_title: MOVED.title,
        opens_at: MOVED.opens_at,
      }),
    },
    then: see(MOVED_TO),
  },
  // platform/candidate-interface#Moved to another examination during the attempt
  "end, moved to another examination": {
    answers: {
      "POST /v1/entry": entered(WAITING),
      "GET /v1/entry": {
        ...REFUSED,
        ended: "completed",
        safe_exam_browser: true,
        moved_to: MOVED,
      },
    },
    then: each(
      see(pages.end.moved),
      see(MOVED_TO),
      see(pages.end.savedKept),
      see(pages.end.quitSafeExamBrowser),
    ),
  },
  "entry, no attempt left": {
    answers: { "POST /v1/entry": refusal(409, "attempt_limit_reached") },
    then: see(pages.entry.noAttemptLeft),
  },
  "entry, not answered": {
    answers: { "POST /v1/entry": refusal(503, "temporarily_unavailable") },
    then: see(pages.entry.unavailable),
  },
  // platform/candidate-interface#After the end of admission
  "admission over": {
    answers: {
      "POST /v1/entry": entered({
        ...WAITING,
        state: "absent",
        admission_closed: true,
      }),
    },
    then: see(pages.admissionOver.explanation),
  },
  // platform/candidate-interface#Code entered in another tab
  "waiting, the code entered in another tab": {
    answers: {
      "POST /v1/entry": entered(WAITING),
      "GET /v1/entry": { ...REFUSED, ended: "replaced" },
    },
    then: see(pages.waitingElsewhere.explanation),
  },
  // platform/candidate-interface#Waiting without a connection
  "waiting, without a connection": {
    answers: {
      "POST /v1/entry": entered(WAITING),
      "GET /v1/entry": refusal(503, "temporarily_unavailable"),
    },
    then: see(pages.waiting.offline().replace(/\..*/, "")),
  },
  // platform/candidate-interface#Entry of an examination that admits automatically
  "start, admitted by the code": {
    answers: admitted({ admitted_by: "automatic" }),
    then: see(pages.start.automatic.identity(WAITING.name, WAITING.reference)),
  },
  "start, not answered": {
    answers: {
      ...admitted(),
      "POST /v1/entry/attempts": refusal(503, "temporarily_unavailable"),
      "GET /v1/entry": ADMITTED,
    },
    then: each(press(pages.start.start), see(pages.unanswered.explanation)),
  },
  "start, the service suspended": {
    answers: {
      ...admitted(),
      "POST /v1/entry/attempts": refusal(403, "organization_suspended"),
    },
    then: each(
      press(pages.start.start),
      see(pages.serviceSuspended.explanation),
    ),
  },
  // platform/candidate-interface#Microphone refused by the browser
  "start, the microphone refused": {
    answers: admitted({ device_check: "sound_and_microphone" }),
    then: each(
      press(pages.deviceCheck.play),
      press(pages.deviceCheck.heard),
      press(pages.deviceCheck.record),
      see(pages.deviceCheck.refused),
    ),
  },
  "end, the result kept": {
    answers: {
      ...OFFERED,
      [CHOICE]: { attempt: RESULT.attempt, choice: "kept" },
    },
    then: each(press(pages.choice.keep), see(pages.choice.kept)),
  },
  "result, of a test that names none": {
    answers: released([{ ...RESULT, outcomes: [] }]),
    then: see(opening(pages.result.completedAt)),
  },
  "result, not answered": {
    answers: {
      ...released([RESULT]),
      "GET /v1/entry/results": refusal(503, "temporarily_unavailable"),
    },
    then: see(pages.unanswered.explanation),
  },
  "result, the service suspended": {
    answers: {
      ...released([RESULT]),
      "GET /v1/entry/results": refusal(403, "organization_suspended"),
    },
    then: see(pages.serviceSuspended.explanation),
  },
  "result, outside the cut": {
    answers: released([RESULT], {
      cut_label: CUT_LABEL,
      rank: rankOf({
        rank: 121,
        ranked: 1190,
        cut: { entries_within: 120, within: false, eligible: true },
      }),
    }),
    then: see(pages.result.outsideCut),
  },
  // platform/candidate-interface#Place changed by the mark of another
  "result, a final rank that changed": {
    answers: released([RESULT], {
      cut_label: CUT_LABEL,
      rank: rankOf({
        rank: 121,
        ranked: 1190,
        cut: { entries_within: 120, within: false, eligible: true },
        changed_at: "2027-02-05T03:00:00Z",
      }),
    }),
    then: see(pages.result.outsideCut),
  },
  "result, whose review does not open": {
    answers: {
      ...released([RESULT], { reviewable: true }),
      ...REVIEWED,
      [REVIEW_TOKEN]: refusal(503, "temporarily_unavailable"),
    },
    then: each(press(pages.result.review), see(pages.result.unavailable)),
  },
  "result, whose score report is awaited": {
    answers: {
      ...released([{ ...RESULT, report_number: REPORT.number }]),
      [REPORT_DOCUMENT]: "never",
    },
    then: each(press(pages.result.report), see(pages.reading)),
  },
  "result, whose score report does not download": {
    answers: {
      ...released([{ ...RESULT, report_number: REPORT.number }]),
      [REPORT_DOCUMENT]: refusal(503, "temporarily_unavailable"),
    },
    then: each(press(pages.result.report), see(pages.result.reportFailed)),
  },
  // platform/score-reports#Mark given again alike
  "result, whose score report replaces another": {
    answers: released([
      {
        ...RESULT,
        report_number: REPORT.number,
        report_replaces: REPLACED,
      },
    ]),
    then: each(
      see(
        opening((time) =>
          pages.result.reportReplaces(grouped(REPLACED.number), time),
        ),
      ),
      see(pages.result.report),
    ),
  },
  // platform/score-reports#Report in Safe Exam Browser
  "result, with a score report, in Safe Exam Browser": {
    answers: {
      ...released([{ ...RESULT, report_number: REPORT.number }]),
      "POST /v1/entry": entered({
        ...WAITING,
        state: "completed",
        examination_state: "closed",
        results_readable: true,
        safe_exam_browser: true,
      }),
    },
    isInSafeExamBrowser: true,
    then: each(
      see(pages.result.reportElsewhere),
      see(pages.end.quitSafeExamBrowser),
      lack(pages.result.report),
    ),
  },
  // platform/candidate-interface#Result not released
  "closed, not released": {
    answers: {
      "POST /v1/entry": entered({
        ...WAITING,
        state: "completed",
        examination_state: "closed",
        attempts: 1,
      }),
    },
    then: see(pages.closed.notReleased),
  },
  // platform/candidate-interface#Examination whose candidates read nothing
  "closed, nothing to read": {
    answers: {
      "POST /v1/entry": entered({
        ...WAITING,
        state: "completed",
        examination_state: "closed",
        attempts: 1,
        candidates_read: "nothing",
      }),
    },
    then: see(pages.closed.notShown),
  },
  // platform/score-reports#Withdrawn report
  "lookup, a report withdrawn": {
    at: `/reports/${REPORT.number}`,
    answers: {
      [`GET /v1/reports/${REPORT.number}`]: {
        number: REPORT.number,
        state: "withdrawn",
        withdrawn_at: "2027-02-03T10:00:00Z",
        replaced: true,
      } satisfies LookedUpReport,
    },
    then: each(
      see(opening(report.lookUp.withdrawn)),
      see(report.lookUp.isReplaced),
    ),
  },
  // platform/score-reports#Lookup in Indonesian
  "lookup, a report signed again": {
    at: `/reports/${REPORT.number}`,
    answers: {
      [`GET /v1/reports/${REPORT.number}`]: {
        ...REPORT,
        signed_again_at: "2027-02-03T10:00:00Z",
        replaces: REPLACED,
      } satisfies LookedUpReport,
    },
    then: see(opening(report.lookUp.signedAgain)),
  },
  "lookup, not answered": {
    at: `/reports/${REPORT.number}`,
    answers: {
      [`GET /v1/reports/${REPORT.number}`]: refusal(
        503,
        "temporarily_unavailable",
      ),
    },
    then: see(report.lookUp.unavailable),
  },
});

/**
 * Leads `page` to the state `name` of the pages in `words`, whose title ends
 * with who holds the examination once its access code is accepted.
 */
export async function show(
  page: Page,
  name: string,
  words: Words = WORDS.en,
): Promise<void> {
  const states = { ...statesIn(words), ...saidIn(words) };
  const {
    at = WITH_CODE,
    answers = {},
    isInSafeExamBrowser = false,
    then,
  } = states[name] ?? {};
  await page.clock.setFixedTime(DAY_BEFORE);
  if (isInSafeExamBrowser) {
    await page.addInitScript(() => {
      Object.assign(globalThis, { SafeExamBrowser: { security: {} } });
    });
  }
  await answerWith(page, answers);
  await page.goto(at);
  const isAccepted = at === WITH_CODE && !name.startsWith("entry");
  if (isAccepted) {
    await expect(page.getByLabel(words.pages.entry.accessCode)).toHaveCount(0);
  }
  // platform/candidate-interface#Name of the organisation
  const holder = isAccepted ? WAITING.organization_name : PRODUCT;
  await expect(page).toHaveTitle(new RegExp(` – ${holder}$`));
  // A page that loads what it shows has no heading yet.
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await then?.(page);
}
