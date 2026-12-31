/**
 * What a change gave other values, as its audit record tells it: each field
 * of an examination, of a staff member, and of the organisation by the name
 * that it has where it is set, the additional time of an entry by its timed
 * unit, a score from elsewhere by its outcome, and what deleted content was
 * called.
 */
import type { AuditedField } from "@provatia/platform-client";

import type { Language, Strings } from "../../locales/locale.ts";
import type {
  ExaminationsStrings,
  SettingsStrings,
} from "../../locales/part-strings.ts";
import { shownMinutes, shownTime, shownWindow } from "../../time/shown.ts";
import { MINUTE_SECONDS } from "../../time/units.ts";

/** What a field is called, and what each of its values is, of a choice. */
type NamedField = readonly [
  name: string,
  values?: Readonly<Record<string, string>>,
];

/** What `field` is called, of the room or the test part at `place`. */
type OfPlace = (name: string, place: string) => string;

/**
 * The fields of an examination, by their places without those in a list, of a
 * staff member, and of the organisation, and the one of deleted content.
 */
export function fieldsOf(
  { examinations: words, rooms }: ExaminationsStrings,
  { auditTrail, staffMembers, closedExaminations, photos }: SettingsStrings,
  roleNames: Strings["roleNames"],
): Readonly<Record<string, NamedField>> {
  return {
    title: [words.title],
    test: [words.test],
    test_version: [words.testVersion],
    opens_at: [words.opensAt],
    closes_at: [words.closesAt],
    ends_at: [words.endsAt],
    attempt_limit: [words.attemptLimit],
    marking: [words.marking],
    "marking/markers": [
      words.markers,
      { 1: words.oneMarker, 2: words.twoMarkers },
    ],
    "marking/tolerance": [words.tolerance],
    "marking/resolution": [words.resolution, words.resolutions],
    candidates_read: [words.candidatesRead, words.reads],
    admitted_by: [words.admission, words.admissions],
    device_check: [words.deviceCheck, words.deviceChecks],
    end_waits_for_answers: [words.endWaits],
    break_minutes: [words.breakMinutes],
    start_code_minutes: [words.startCodeMinutes],
    part_schedule: [words.scheduled],
    "part_schedule/opens_at": [words.partOpensAt],
    "part_schedule/closes_at": [words.partClosesAt],
    rooms: [rooms.title],
    "rooms/name": [rooms.name],
    "rooms/opens_at": [rooms.opens],
    "rooms/closes_at": [rooms.closes],
    time_warning_minutes: [words.warningMinutes],
    offered_supports: [words.offeredSupports],
    offered_needs: [words.offeredSupports],
    results_released: [words.released, words.releasedWhen],
    solutions_shown: [words.solutionsShown, words.solutionsWhen],
    candidates_may_cancel: [words.mayCancel],
    context_values: [auditTrail.contextValues],
    cohort_scores: [words.cohortScores],
    rank: [words.rank],
    "rank/shown_to_candidates": [words.rankShown],
    "rank/cut": [words.cut],
    "rank/cut/places": [words.cutPlaces],
    "rank/cut/multiple": [words.cutMultiple],
    "rank/cut/label": [words.cutLabel],
    "rank/cut/eligible": [words.cutEligible],
    score_board: [words.scoreBoard],
    score_reports: [words.reportsIssued],
    marker_comments_shown: [words.commentsShown],
    safe_exam_browser: [words.inSafeExamBrowser],
    browser_exam_keys: [words.browserExamKeys],
    qti_identifier: [auditTrail.qtiIdentifier],
    display_name: [staffMembers.name],
    roles: [staffMembers.roles, roleNames],
    assignments: [staffMembers.assignmentsHeading],
    examination_retention_days: [closedExaminations.retention],
    photo_retention_days: [photos.retention],
  };
}

/** How the identifier begins that a test assembled here is given as a whole. */
const ASSEMBLED = "assembled-";

/** The place of an element in a list, counted from 0. */
const INDEX = /^\d+$/;

/**
 * What `changes` say, a line for each, in the words of `examinations`, of
 * `settings`, and of `roleNames`: the name of a field alone where the record
 * tells no value.
 */
export function saidChanges(
  changes: readonly AuditedField[],
  examinations: ExaminationsStrings,
  settings: SettingsStrings,
  roleNames: Strings["roleNames"],
  language: Language,
): ReadonlySet<string> {
  const fields = fieldsOf(examinations, settings, roleNames);
  const { auditTrail: trail } = settings;
  const all = new Intl.ListFormat(language);
  const { yes, no } = examinations.results;
  const inList: Readonly<Record<string, OfPlace>> = {
    rooms: trail.ofRoom,
    part_schedule: trail.ofPart,
  };
  const said = ({ field, before, after }: AuditedField) => {
    const path = field.split("/").slice(1);
    const [member = "", second = ""] = path;
    const told = (name: string, shown: (value: unknown) => string) => {
      const saidOf = (value: unknown) =>
        value === undefined ? trail.noValue : shown(value);
      return before === undefined && after === undefined
        ? name
        : trail.changed(name, saidOf(after), saidOf(before));
    };
    if (member === "additional_seconds") {
      const { time, timeOfWhole } = examinations.leftOut;
      return told(
        second.startsWith(ASSEMBLED) ? timeOfWhole : time(second),
        (seconds) => shownMinutes(Number(seconds) / MINUTE_SECONDS, language),
      );
    }
    const named = path.filter((part) => !INDEX.test(part)).join("/");
    const [called, values] = fields[named] ?? fields[member] ?? [field];
    if (member === "context_values" && second !== "") {
      return `${called} (${second})`;
    }
    if (member === "outcomes") {
      return second;
    }
    if (member === "test") {
      // An identifier says nothing to a reader.
      return called;
    }
    const name = INDEX.test(second)
      ? inList[member]?.(called, String(Number(second) + 1))
      : undefined;
    if (name !== undefined && path.length === 2) {
      const { opens_at: from, closes_at: to } = (after ?? before) as {
        readonly opens_at?: string;
        readonly closes_at?: string;
      };
      const hours =
        from === undefined || to === undefined
          ? examinations.rooms.untimed
          : shownWindow(from, to, language);
      return after === undefined
        ? trail.removed(name, hours)
        : trail.added(name, hours);
    }
    const shownOf = (value: unknown): string =>
      Array.isArray(value)
        ? all.format(value.map(shownOf))
        : typeof value === "boolean"
          ? value
            ? yes
            : no
          : named.endsWith("_at")
            ? shownTime(String(value), language)
            : (values?.[String(value)] ??
              (typeof value === "number"
                ? new Intl.NumberFormat(language).format(value)
                : String(value)));
    return told(name ?? called, shownOf);
  };
  return new Set(changes.map(said));
}
