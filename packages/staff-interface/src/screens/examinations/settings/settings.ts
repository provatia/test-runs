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
  MarkingSettings,
  QtiValue,
  Rank,
  Resolution,
  ResultsReleased,
  ScheduledPart,
  Scope,
  SolutionsShown,
} from "@provatia/platform-client";

import {
  enteredSupports,
  type EnteredSupports,
  statedSupports,
} from "../../../forms/access-needs/needs.ts";
import {
  type AttemptContext,
  contextMembers,
  contextOf,
  NO_CONTEXT,
} from "../../../forms/attempt-context.tsx";
import {
  enteredDecimal,
  enteredNumber,
} from "../../../language/entered-number.ts";

/**
 * A time as a date and time field gives it: `null` while it is half
 * entered, and `undefined` while it is empty.
 */
type EnteredTime = string | null | undefined;

/** When one test part opens and closes, as it is entered. */
export interface EnteredPart {
  /** The QTI identifier of the test part. */
  readonly testPart: string;
  readonly opensAt: EnteredTime;
  readonly closesAt: EnteredTime;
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
  readonly opensAt: EnteredTime;
  readonly closesAt: EnteredTime;
  readonly endsAt: EnteredTime;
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
  /** The share of candidates who may draw one item, as entered; empty for none. */
  readonly exposureLimit: string;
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
  opensAt: undefined,
  closesAt: undefined,
  endsAt: undefined,
  attemptLimit: "1",
  reads: "score",
  admittedBy: "invigilator",
  deviceCheck: "none",
  endWaits: false,
  finalWhenChosen: false,
  warningMinutes: "5",
  exposureLimit: "",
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
    endsAt: examination.ends_at ?? undefined,
    attemptLimit: String(examination.attempt_limit),
    reads: examination.candidates_read,
    admittedBy: examination.admitted_by,
    deviceCheck: examination.device_check,
    endWaits: examination.end_waits_for_answers,
    finalWhenChosen: examination.answers_final_when_chosen,
    warningMinutes: String(examination.time_warning_minutes),
    exposureLimit:
      examination.exposure_limit_percent === undefined
        ? ""
        : String(examination.exposure_limit_percent),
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

/**
 * When the candidates of `settings` see the solutions, where they see them
 * and it is not from the close, which the API takes when it is not stated.
 */
function solutionsOf({
  reads,
  solutions,
}: Settings): SolutionsShown | undefined {
  return reads === "score_responses_and_solutions" && solutions !== "at_close"
    ? solutions
    : undefined;
}

/** Whether candidates may cancel a result, as `settings` state it. */
function cancelOf({ mayCancel, reads }: Settings): boolean {
  return mayCancel && reads !== "nothing";
}

/**
 * Whether results are issued as score reports, as `settings` state it: only
 * where candidates read something of their results.
 */
function reportsOf({ scoreReports, reads }: Settings): boolean {
  return scoreReports && reads !== "nothing";
}

/**
 * Whether candidates read the comments of their markers, as `settings` state
 * it: only where they read something of their results.
 */
function commentsOf({ commentsShown, reads }: Settings): boolean {
  return commentsShown && reads !== "nothing";
}

/** The members of a request, but for those left out as `undefined`. */
function stated(members: Readonly<Record<string, unknown>>): object {
  return Object.fromEntries(
    Object.entries(members).filter(([, value]) => value !== undefined),
  );
}

/**
 * The schedule `schedule` states, `undefined` for none. A time not entered
 * is left out, for the API to ask for.
 */
function scheduleOf(
  schedule: readonly EnteredPart[],
): ScheduledPart[] | undefined {
  return schedule.length === 0
    ? undefined
    : schedule.map(
        ({ testPart, opensAt, closesAt }) =>
          stated({
            test_part: testPart,
            opens_at: opensAt ?? undefined,
            closes_at: closesAt ?? undefined,
          }) as ScheduledPart,
      );
}

/**
 * The marking settings `entered` state: a tolerance and a resolution go
 * with two markers alone, and one left empty is left out, for the API to
 * ask for.
 */
function markingMembers({
  markers,
  tolerance,
  resolution,
}: EnteredMarking): Readonly<Record<string, unknown>> {
  return markers === 1
    ? { markers }
    : {
        markers,
        ...(tolerance.trim() === ""
          ? {}
          : { tolerance: enteredDecimal(tolerance) }),
        ...(resolution === "" ? {} : { resolution }),
      };
}

/**
 * The request that creates an examination with `settings`. What is missing
 * is left out, for the API to ask for.
 */
export function creationOf(settings: Settings): object {
  const supports = statedSupports(settings.supports);
  return stated({
    title: settings.title,
    test: settings.test === "" ? undefined : settings.test,
    test_version: settings.test === "" ? undefined : settings.version,
    opens_at: settings.opensAt ?? undefined,
    closes_at: settings.closesAt ?? undefined,
    ends_at: settings.endsAt ?? undefined,
    attempt_limit: enteredNumber(settings.attemptLimit),
    candidates_read: settings.reads,
    admitted_by: settings.admittedBy,
    device_check: settings.deviceCheck,
    end_waits_for_answers: settings.endWaits,
    answers_final_when_chosen: settings.finalWhenChosen,
    time_warning_minutes: enteredNumber(settings.warningMinutes),
    exposure_limit_percent:
      settings.exposureLimit.trim() === ""
        ? undefined
        : enteredNumber(settings.exposureLimit),
    start_code_minutes:
      settings.startCodeMinutes.trim() === ""
        ? undefined
        : enteredNumber(settings.startCodeMinutes),
    break_minutes:
      settings.breakMinutes.trim() === ""
        ? undefined
        : enteredNumber(settings.breakMinutes),
    part_schedule: scheduleOf(settings.schedule),
    linking_items:
      linkingItemsOf(settings.linkingItems).length === 0
        ? undefined
        : linkingItemsOf(settings.linkingItems),
    offered_supports: settings.supportsDocument ?? undefined,
    offered_needs:
      supports.length === 0 && settings.supportsDocument === null
        ? undefined
        : supports,
    results_released:
      settings.released === "by_staff" ? undefined : settings.released,
    solutions_shown: solutionsOf(settings),
    candidates_may_cancel: cancelOf(settings) || undefined,
    rank: rankOf(settings),
    score_board: settings.scoreBoard ? true : undefined,
    ...(settings.safeExamBrowser
      ? {
          safe_exam_browser: true,
          browser_exam_keys: keysOf(settings.browserExamKeys),
        }
      : {}),
    score_reports: reportsOf(settings) || undefined,
    marker_comments_shown: commentsOf(settings) || undefined,
    marking: markingMembers(settings.marking),
    cohort_scores:
      settings.cohortScores.length === 0 ? undefined : settings.cohortScores,
    ...contextMembers(settings.context),
  });
}

/**
 * The merge patch that gives the marking settings `entered` to those
 * `held`, `undefined` for no change; what goes with two markers is removed
 * with `null` for one.
 */
function markingChange(
  entered: EnteredMarking,
  held: MarkingSettings,
): object | undefined {
  const given = markingMembers(entered);
  const patch = stated(
    Object.fromEntries(
      (["markers", "tolerance", "resolution"] as const).map((name) => [
        name,
        given[name] === held[name] ? undefined : (given[name] ?? null),
      ]),
    ),
  );
  return Object.keys(patch).length === 0 ? undefined : patch;
}

/**
 * The merge patch that makes `held` the single value `given`, `undefined`
 * when it is that already. A merge keeps the members the patch does not
 * name (RFC 7396, section 2), so the one of another base type is removed.
 */
function valueChange(
  given: QtiValue,
  held: QtiValue | undefined,
): QtiValue | undefined {
  if (held === undefined) {
    return given;
  }
  if (JSON.stringify(given) === JSON.stringify(held)) {
    return undefined;
  }
  const types = "base" in held ? Object.keys(held.base ?? {}) : [];
  return {
    base: {
      ...Object.fromEntries(types.map((type) => [type, null])),
      ...("base" in given ? given.base : undefined),
    },
  };
}

/** The merge patch of the context variables, `undefined` for no change. */
function variablesChange(
  settings: Settings,
  examination: Examination,
): object | undefined {
  const given = contextMembers(settings.context).context_values ?? {};
  const held = examination.context_values ?? {};
  const { variables } = settingsOf(examination).context;
  const patch = stated({
    ...Object.fromEntries(
      variables
        .filter(({ name }) => given[name] === undefined)
        .map(({ name }) => [name, null]),
    ),
    ...Object.fromEntries(
      Object.entries(given).map(([name, value]) => [
        name,
        valueChange(value, held[name]),
      ]),
    ),
  });
  return Object.keys(patch).length === 0 ? undefined : patch;
}

/**
 * The merge patch that gives `settings` to `examination`, without members
 * when they are its own. A setting emptied is removed with `null`.
 */
export function changeOf(
  settings: Settings,
  examination: HeldExamination,
): object {
  const held = settingsOf(examination);
  const changed = <Name extends keyof Settings>(name: Name) =>
    settings[name] === held[name] ? undefined : settings[name];
  return stated({
    title: changed("title"),
    test: changed("test"),
    test_version: changed("version"),
    opens_at: changed("opensAt") ?? undefined,
    closes_at: changed("closesAt") ?? undefined,
    ends_at:
      settings.endsAt === held.endsAt ? undefined : (settings.endsAt ?? null),
    attempt_limit:
      settings.attemptLimit === held.attemptLimit
        ? undefined
        : enteredNumber(settings.attemptLimit),
    candidates_read: changed("reads"),
    admitted_by: changed("admittedBy"),
    device_check: changed("deviceCheck"),
    end_waits_for_answers: changed("endWaits"),
    answers_final_when_chosen: changed("finalWhenChosen"),
    time_warning_minutes:
      settings.warningMinutes === held.warningMinutes
        ? undefined
        : enteredNumber(settings.warningMinutes),
    exposure_limit_percent:
      settings.exposureLimit === held.exposureLimit
        ? undefined
        : settings.exposureLimit.trim() === ""
          ? null
          : enteredNumber(settings.exposureLimit),
    start_code_minutes:
      settings.startCodeMinutes === held.startCodeMinutes
        ? undefined
        : settings.startCodeMinutes.trim() === ""
          ? null
          : enteredNumber(settings.startCodeMinutes),
    break_minutes:
      settings.breakMinutes === held.breakMinutes
        ? undefined
        : settings.breakMinutes.trim() === ""
          ? null
          : enteredNumber(settings.breakMinutes),
    part_schedule:
      JSON.stringify(settings.schedule) === JSON.stringify(held.schedule)
        ? undefined
        : (scheduleOf(settings.schedule) ?? null),
    linking_items:
      linkingItemsOf(settings.linkingItems).join(" ") ===
      linkingItemsOf(held.linkingItems).join(" ")
        ? undefined
        : linkingItemsOf(settings.linkingItems),
    offered_needs:
      JSON.stringify(statedSupports(settings.supports)) ===
      JSON.stringify(statedSupports(held.supports))
        ? undefined
        : statedSupports(settings.supports),
    results_released: changed("released"),
    solutions_shown:
      settings.reads === "score_responses_and_solutions"
        ? changed("solutions")
        : undefined,
    candidates_may_cancel:
      cancelOf(settings) === examination.candidates_may_cancel
        ? undefined
        : cancelOf(settings),
    rank:
      JSON.stringify(rankOf(settings)) === JSON.stringify(examination.rank)
        ? undefined
        : (rankOf(settings) ?? null),
    score_board: changed("scoreBoard"),
    safe_exam_browser: changed("safeExamBrowser"),
    browser_exam_keys:
      settings.safeExamBrowser &&
      keysOf(settings.browserExamKeys).join() !==
        (examination.browser_exam_keys ?? []).join()
        ? keysOf(settings.browserExamKeys)
        : undefined,
    score_reports:
      reportsOf(settings) === examination.score_reports
        ? undefined
        : reportsOf(settings),
    marker_comments_shown:
      commentsOf(settings) === examination.marker_comments_shown
        ? undefined
        : commentsOf(settings),
    marking: markingChange(settings.marking, examination.marking),
    context_values: variablesChange(settings, examination),
  });
}
