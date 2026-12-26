/**
 * Where an examination stands for those who hold it, which decides what is
 * to be done with it first. The API has three states; what a closed one
 * awaits, and whether a published one is open, come from its numbers and
 * its times.
 */
import type { ListedExamination } from "@provatia/platform-client";

import type { Language } from "../../locales/locale.ts";
import type { ExaminationsStrings } from "../../locales/part-strings.ts";
import { shownEnd, shownWindow } from "../../time/shown.ts";

/** How long where one stands is shown before it is read again. */
export const FOLLOWED_AFTER_MILLISECONDS = 10_000;

/** A stage. */
export type Stage =
  /** Being prepared. */
  | "draft"
  /** Published, and not open yet. */
  | "published"
  /** Open: candidates come, or still write. */
  | "running"
  /** Closed, with responses to mark. */
  | "marking"
  /** Closed, its cohort scores refused. */
  | "scoring"
  /** Closed and marked, with results to release. */
  | "releasing"
  | "done";

/** The stage of `examination`, as far as the staff member's scopes tell. */
export function stageOf(
  examination: Pick<
    ListedExamination,
    | "state"
    | "opens_at"
    | "candidates_read"
    | "responses_to_mark"
    | "entries_unreleased"
    | "cohort_scores_refused"
  >,
): Stage {
  const {
    state,
    opens_at: opens,
    candidates_read: reads,
    responses_to_mark: toMark = 0,
    entries_unreleased: unreleased = 0,
    cohort_scores_refused: refused,
  } = examination;
  switch (state) {
    case "draft":
      return "draft";
    case "published":
      return Date.parse(opens) > Date.now() ? "published" : "running";
    case "closed":
      return toMark > 0
        ? "marking"
        : refused !== undefined
          ? "scoring"
          : unreleased > 0 && reads !== "nothing"
            ? "releasing"
            : "done";
  }
}

/**
 * Whether `examination`, while it is open, needs no one to let its
 * candidates in: they enter by themselves, and none waits.
 */
export function needsNobody({
  admitted_by: admittedBy,
  entries_waiting: waiting,
}: Pick<ListedExamination, "admitted_by" | "entries_waiting">): boolean {
  return admittedBy === "automatic" && waiting === 0;
}

/**
 * From when to when candidates start `examination`, or did: a close before the
 * time stated ended it.
 */
export function shownOpenTimes(
  {
    opens_at: opens,
    closes_at: closes,
    closed_at: closed = closes,
  }: Pick<ListedExamination, "opens_at" | "closes_at" | "closed_at">,
  { examinations: words }: ExaminationsStrings,
  language: Language,
): string {
  const end = Date.parse(closed) < Date.parse(closes) ? closed : closes;
  return Date.parse(end) <= Date.parse(opens)
    ? words.neverOpened
    : shownWindow(opens, end, language);
}

/** Until `closes`, or no longer, candidates start one that is running. */
export function shownOpening(
  closes: string,
  { examinations: words }: ExaminationsStrings,
  language: Language,
): string {
  return Date.parse(closes) > Date.now()
    ? words.openUntil(shownEnd(closes, language))
    : words.startsNobody;
}
