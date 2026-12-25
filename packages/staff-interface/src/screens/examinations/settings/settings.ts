/**
 * The settings of an examination as they are entered, the request that
 * creates one with them, and the change that gives them to another.
 */
import type {
  Admission,
  CandidatesRead,
  CohortScore,
  DeviceCheck,
  Examination,
  Rank,
  Resolution,
  ResultsReleased,
  Scope,
  SolutionsShown,
} from "@provatia/platform-client";

import { type Members, mergePatch } from "../../../api/merge-patch.ts";
import {
  enteredSupports,
  type EnteredSupports,
  statedSupports,
} from "../../../forms/access-needs/needs.ts";
import {
  type AttemptContext,
  contextOf,
  contextValues,
  NO_CONTEXT,
} from "../../../forms/attempt-context.tsx";
import {
  enteredDecimal,
  enteredNumber,
} from "../../../language/entered-number.ts";

/** When one test part opens and closes, as it is entered. */
export interface EnteredPart {
  /** The QTI identifier of the test part. */
  readonly testPart: string;
  readonly opensAt: string;
  readonly closesAt: string;
}

/** How responses are marked, as it is entered. */
interface EnteredMarking {
  readonly markers: number;
  /** With two markers, the difference of their marks that is resolved. */
  readonly tolerance: string;
  /** With two markers, the score they give, empty while none is chosen. */
  readonly resolution: Resolution | "";
}

/** The cut of a rank, as entered. */
export interface EnteredCut {
  readonly places: string;
  readonly multiple: string;
  readonly label: string;
  /** The outcome of eligibility; empty for none. */
  readonly eligible: string;
}

/** The cut a staff member starts from. */
export const NEW_CUT: EnteredCut = {
  places: "",
  multiple: "1",
  label: "",
  eligible: "",
};

/** The settings. */
export interface Settings {
  readonly title: string;
  /** The test's identifier, empty while none is chosen. */
  readonly test: string;
  /** The version of the test, 0 while no test is chosen. */
  readonly version: number;
  /** Its times, as date and time fields give them; empty for none. */
  readonly opensAt: string;
  readonly closesAt: string;
  readonly endsAt: string;
  readonly attemptLimit: string;
  readonly reads: CandidatesRead;
  readonly admittedBy: Admission;
  /** What candidates check before Start. */
  readonly deviceCheck: DeviceCheck;
  /** Whether a candidate's end waits until every question is answered. */
  readonly endWaits: boolean;
  /** Whether the first option a candidate confirms is their final answer. */
  readonly finalWhenChosen: boolean;
  /** The minutes left when a candidate is warned, as entered. */
  readonly warningMinutes: string;
  /** The minutes the start code changes after, as entered; empty for none. */
  readonly startCodeMinutes: string;
  /** The minutes the breaks of an attempt may take, as entered; empty for no limit. */
  readonly breakMinutes: string;
  /** When each test part opens and closes, in the test's order; none when empty. */
  readonly schedule: readonly EnteredPart[];
  /** The identifiers of the items shared on purpose, as entered. */
  readonly linkingItems: string;
  /** The supports every candidate may turn on. */
  readonly supports: EnteredSupports;
  /** The PNP document that states them, if any. */
  readonly supportsDocument: string | null;
  /** What that document offers besides, by the names of its elements. */
  readonly otherSupports: readonly string[];
  /** When their results are released. */
  readonly released: ResultsReleased;
  /** When they see the solutions, where they see them. */
  readonly solutions: SolutionsShown;
  /** Whether they may cancel a result, where they read something of it. */
  readonly mayCancel: boolean;
  /** The outcomes entries are ranked by, in order; no rank when none. */
  readonly rankedBy: readonly string[];
  /** Whether candidates read their rank. */
  readonly rankShown: boolean;
  /** The cut of the rank, as entered; `undefined` for none. */
  readonly rankCut: EnteredCut | undefined;
  /** Whether its score board is on. */
  readonly scoreBoard: boolean;
  /** Whether its attempts are taken in Safe Exam Browser. */
  readonly safeExamBrowser: boolean;
  /** Its Browser Exam Keys, as entered: one a line. */
  readonly browserExamKeys: string;
  /** Whether its final results are issued as score reports. */
  readonly scoreReports: boolean;
  /** Whether candidates read the comments of their markers. */
  readonly commentsShown: boolean;
  readonly marking: EnteredMarking;
  readonly context: AttemptContext;
  /** The cohort scores it states, which a screen of their own changes. */
  readonly cohortScores: readonly CohortScore[];
}

/** The Browser Exam Keys of `entered`, one a line, blank lines left out. */
function keysOf(entered: string): string[] {
  return entered
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

/** What candidates may read once their results are released, in order. */
export const READS: readonly CandidatesRead[] = [
  "nothing",
  "score",
  "score_and_responses",
  "score_responses_and_solutions",
];

/** The settings a new examination starts with, but for its test and times. */
export const NEW_SETTINGS: Settings = {
  title: "",
  test: "",
  version: 0,
  opensAt: "",
  closesAt: "",
  endsAt: "",
  attemptLimit: "1",
  reads: "score",
  admittedBy: "invigilator",
  deviceCheck: "none",
  endWaits: false,
  finalWhenChosen: false,
  warningMinutes: "5",
  startCodeMinutes: "",
  breakMinutes: "",
  schedule: [],
  linkingItems: "",
  supports: {},
  supportsDocument: null,
  otherSupports: [],
  released: "by_staff",
  solutions: "at_close",
  mayCancel: false,
  rankedBy: [],
  rankShown: false,
  rankCut: undefined,
  scoreBoard: false,
  safeExamBrowser: false,
  browserExamKeys: "",
  scoreReports: false,
  commentsShown: false,
  marking: { markers: 1, tolerance: "", resolution: "" },
  context: NO_CONTEXT,
  cohortScores: [],
};

/**
 * An examination, with the items it shares on purpose where the staff
 * member reads them.
 */
type HeldExamination = Examination & {
  readonly linking_items?: readonly string[];
};

/** The identifiers `entered` lists, separated by spaces or commas. */
function linkingItemsOf(entered: string): string[] {
  return entered.split(/[\s,]+/u).filter((item) => item !== "");
}

/** The cut `cut` as it is entered. */
function enteredCutOf({
  places,
  multiple,
  label,
  eligible,
}: NonNullable<Rank["cut"]>): EnteredCut {
  return {
    places: String(places),
    multiple: String(multiple),
    label,
    eligible: eligible ?? "",
  };
}

/** The settings of `examination`. */
export function settingsOf(examination: HeldExamination): Settings {
  return {
    title: examination.title,
    test: examination.test,
    version: examination.test_version,
    opensAt: examination.opens_at,
    closesAt: examination.closes_at,
    endsAt: examination.ends_at ?? "",
    attemptLimit: String(examination.attempt_limit),
    reads: examination.candidates_read,
    admittedBy: examination.admitted_by,
    deviceCheck: examination.device_check,
    endWaits: examination.end_waits_for_answers,
    finalWhenChosen: examination.answers_final_when_chosen,
    warningMinutes: String(examination.time_warning_minutes),
    startCodeMinutes:
      examination.start_code_minutes === undefined
        ? ""
        : String(examination.start_code_minutes),
    breakMinutes:
      examination.break_minutes === undefined
        ? ""
        : String(examination.break_minutes),
    linkingItems: (examination.linking_items ?? []).join(" "),
    schedule: (examination.part_schedule ?? []).map(
      ({ test_part, opens_at, closes_at }) => ({
        testPart: test_part,
        opensAt: opens_at,
        closesAt: closes_at,
      }),
    ),
    supports: enteredSupports(examination.offered_needs),
    supportsDocument: examination.offered_supports ?? null,
    otherSupports: examination.other_offered,
    released: examination.results_released,
    solutions: examination.solutions_shown ?? "at_close",
    mayCancel: examination.candidates_may_cancel,
    rankedBy: examination.rank?.outcomes ?? [],
    rankShown: examination.rank?.shown_to_candidates ?? false,
    rankCut:
      examination.rank?.cut === undefined
        ? undefined
        : enteredCutOf(examination.rank.cut),
    scoreBoard: examination.score_board,
    safeExamBrowser: examination.safe_exam_browser,
    browserExamKeys: (examination.browser_exam_keys ?? []).join("\n"),
    scoreReports: examination.score_reports,
    commentsShown: examination.marker_comments_shown,
    marking: {
      markers: examination.marking.markers,
      tolerance: String(examination.marking.tolerance ?? ""),
      resolution: examination.marking.resolution ?? "",
    },
    context: contextOf(undefined, examination.context_values),
    cohortScores: examination.cohort_scores ?? [],
  };
}

/**
 * Whether a staff member with `scopes` may have the results of the
 * examination `settings` make released as each attempt ends
 * (`specs/platform/examinations` "Practice examination").
 */
export function mayRelease(
  { admittedBy, reads }: Pick<Settings, "admittedBy" | "reads">,
  scopes: readonly Scope[],
): boolean {
  return (
    scopes.includes("results:release") ||
    (admittedBy === "automatic" &&
      (reads !== "score_responses_and_solutions" ||
        scopes.includes("content:read")))
  );
}

/**
 * The settings `changed` of a draft from `before`, as a staff member with
 * `scopes` may give them: where they may no longer have its results released
 * as each attempt ends, staff release them again, and its solutions wait for
 * the close.
 */
export function asPermitted(
  changed: Settings,
  before: Settings,
  scopes: readonly Scope[],
): Settings {
  const { released, solutions } = NEW_SETTINGS;
  return mayRelease(before, scopes) && !mayRelease(changed, scopes)
    ? { ...changed, released, solutions }
    : changed;
}

/**
 * The settings of another examination like `examination`, as a staff member
 * with `scopes` may give them: without its title and its times, which are
 * its own, and without what only who may release results, or read the
 * content, states.
 */
export function likenessOf(
  examination: HeldExamination,
  scopes: readonly Scope[],
): Settings {
  const { title, opensAt, closesAt, endsAt, schedule } = NEW_SETTINGS;
  const { released, solutions, mayCancel, scoreBoard, scoreReports } =
    NEW_SETTINGS;
  const model = settingsOf(examination);
  return {
    ...model,
    title,
    opensAt,
    closesAt,
    endsAt,
    schedule,
    ...(mayRelease(model, scopes) ? {} : { released, solutions }),
    ...(scopes.includes("results:release")
      ? {}
      : { mayCancel, scoreBoard, scoreReports }),
    ...(scopes.includes("content:read")
      ? {}
      : { cohortScores: NEW_SETTINGS.cohortScores }),
  };
}

/**
 * The cut `entered` states. A number not entered as one is sent as it is,
 * for the API to refuse at its field.
 */
function cutOf({
  places,
  multiple,
  label,
  eligible,
}: EnteredCut): NonNullable<Rank["cut"]> {
  return {
    places: enteredNumber(places) as number,
    multiple: enteredDecimal(multiple) as number,
    label,
    ...(eligible === "" ? {} : { eligible }),
  };
}

/** The rank `settings` state, `undefined` for none. */
function rankOf({
  rankedBy,
  rankShown,
  rankCut,
  reads,
}: Settings): Rank | undefined {
  return rankedBy.length === 0
    ? undefined
    : {
        outcomes: rankedBy,
        shown_to_candidates: rankShown && reads !== "nothing",
        ...(rankCut === undefined ? {} : { cut: cutOf(rankCut) }),
      };
}

/** The time `entered` states, `undefined` for none. */
function timeOf(entered: string): string | undefined {
  return entered === "" ? undefined : entered;
}

/** The limit `entered` states, `undefined` for none. */
function limitOf(entered: string): number | string | undefined {
  return entered.trim() === "" ? undefined : enteredNumber(entered);
}

/** The schedule `schedule` states, `undefined` for none. */
function scheduleOf(
  schedule: readonly EnteredPart[],
): readonly Members[] | undefined {
  return schedule.length === 0
    ? undefined
    : schedule.map(({ testPart, opensAt, closesAt }) => ({
        test_part: testPart,
        opens_at: timeOf(opensAt),
        closes_at: timeOf(closesAt),
      }));
}

/**
 * The marking settings `entered` state: a tolerance and a resolution go
 * with two markers alone.
 */
function markingMembers({
  markers,
  tolerance,
  resolution,
}: EnteredMarking): Members {
  return markers === 1
    ? { markers }
    : {
        markers,
        tolerance:
          tolerance.trim() === "" ? undefined : enteredDecimal(tolerance),
        resolution: resolution === "" ? undefined : resolution,
      };
}

/**
 * What `settings` state, in the members of the API. What is missing is
 * `undefined`, which a request leaves out for the API to ask for.
 */
function membersOf(settings: Settings) {
  const isRead = settings.reads !== "nothing";
  const hasTest = settings.test !== "";
  return {
    title: settings.title,
    test: hasTest ? settings.test : undefined,
    test_version: hasTest ? settings.version : undefined,
    opens_at: timeOf(settings.opensAt),
    closes_at: timeOf(settings.closesAt),
    ends_at: timeOf(settings.endsAt),
    attempt_limit: enteredNumber(settings.attemptLimit),
    candidates_read: settings.reads,
    admitted_by: settings.admittedBy,
    device_check: settings.deviceCheck,
    end_waits_for_answers: settings.endWaits,
    answers_final_when_chosen: settings.finalWhenChosen,
    time_warning_minutes: enteredNumber(settings.warningMinutes),
    start_code_minutes: limitOf(settings.startCodeMinutes),
    break_minutes: limitOf(settings.breakMinutes),
    part_schedule: scheduleOf(settings.schedule),
    linking_items: linkingItemsOf(settings.linkingItems),
    offered_needs: statedSupports(settings.supports),
    results_released: settings.released,
    solutions_shown:
      settings.reads === "score_responses_and_solutions"
        ? settings.solutions
        : undefined,
    // Only where candidates read something of their results.
    candidates_may_cancel: settings.mayCancel && isRead,
    rank: rankOf(settings),
    score_board: settings.scoreBoard,
    safe_exam_browser: settings.safeExamBrowser,
    browser_exam_keys: settings.safeExamBrowser
      ? keysOf(settings.browserExamKeys)
      : undefined,
    score_reports: settings.scoreReports && isRead,
    marker_comments_shown: settings.commentsShown && isRead,
    marking: markingMembers(settings.marking),
    context_values: contextValues(settings.context),
  };
}

/** The request that creates an examination with `settings`. */
export function creationOf(settings: Settings): Members {
  const { linking_items: items, ...members } = membersOf(settings);
  const { supportsDocument, cohortScores } = settings;
  return mergePatch(
    {},
    {
      ...members,
      offered_supports: supportsDocument ?? undefined,
      // Who does not read the content states neither, not even that it is none.
      linking_items: items.length === 0 ? undefined : items,
      cohort_scores: cohortScores.length === 0 ? undefined : cohortScores,
    },
  );
}

/**
 * The hours of the rooms of `examination`, which move with it where
 * `settings` move its opening and its closing by the same time.
 */
function roomsMoved(
  { opensAt, closesAt }: Settings,
  examination: HeldExamination,
): Members {
  const hours = examination.room_hours ?? [];
  const moved = Date.parse(opensAt) - Date.parse(examination.opens_at);
  const isWhole =
    moved === Date.parse(closesAt) - Date.parse(examination.closes_at);
  if (hours.length === 0 || moved === 0 || !isWhole) {
    return {};
  }
  const after = (instant: string) =>
    new Date(Date.parse(instant) + moved).toISOString();
  return {
    room_hours: hours.map(({ room, opens_at: opens, closes_at: closes }) => ({
      room,
      opens_at: after(opens),
      closes_at: after(closes),
    })),
  };
}

/**
 * The merge patch that gives `settings` to `examination`, without members
 * when they are its own.
 */
export function changeOf(
  settings: Settings,
  examination: HeldExamination,
): Members {
  const held = membersOf(settingsOf(examination));
  const given = membersOf(settings);
  const { rank, ...changes } = mergePatch(held, {
    ...given,
    // Both go with what they belong to, and neither is removed by itself.
    solutions_shown: given.solutions_shown ?? held.solutions_shown,
    browser_exam_keys: given.browser_exam_keys ?? held.browser_exam_keys,
  });
  return {
    ...changes,
    ...roomsMoved(settings, examination),
    // The API takes a rank whole.
    ...(rank === undefined ? {} : { rank: given.rank ?? null }),
  };
}
