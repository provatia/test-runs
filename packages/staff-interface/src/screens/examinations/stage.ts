/**
 * Where an examination stands for those who hold it, which decides what is
 * to be done with it first. The API has three states; what a closed one
 * awaits, and whether a published one is open, come from its numbers and
 * its times.
 */
import type { ListedExamination } from "@provatia/platform-client";

import { sentenceCase } from "../../language/sentence-case.ts";
import type { Language } from "../../locales/locale.ts";
import type { ExaminationsStrings } from "../../locales/part-strings.ts";
import { currentTime } from "../../time/current.ts";
import { shownEnd, shownWindow } from "../../time/shown.ts";

/** How long where one stands is shown before it is read again. */
export const FOLLOWED_AFTER_MILLISECONDS = 10_000;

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
  /** Closed, with final results to release. */
  | "releasing"
  /** Closed, with keys in doubt that nobody has looked at. */
  | "checking"
  /** Closed, with results that await a mark or another score. */
  | "awaiting"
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
    | "entries_not_final"
    | "keys_in_doubt"
    | "cohort_scores_refused"
  >,
): Stage {
  const {
    state,
    opens_at: opens,
    candidates_read: reads,
    responses_to_mark: toMark = 0,
    entries_unreleased: unreleased = 0,
    entries_not_final: notFinal = 0,
    keys_in_doubt: doubted = 0,
    cohort_scores_refused: refused,
  } = examination;
  const awaited = reads === "nothing" ? 0 : unreleased;
  switch (state) {
    case "draft":
      return "draft";
    case "published":
      return Date.parse(opens) > currentTime() ? "published" : "running";
    case "closed":
      return toMark > 0
        ? "marking"
        : refused !== undefined
          ? "scoring"
          : awaited > notFinal
            ? "releasing"
            : doubted > 0
              ? "checking"
              : awaited > 0
                ? "awaiting"
                : "done";
  }
}

/** How many results of `examination` are to be released, and how many wait. */
export function shownResults(
  {
    entries_unreleased: unreleased = 0,
    entries_not_final: notFinal = 0,
  }: Pick<ListedExamination, "entries_unreleased" | "entries_not_final">,
  { examinations: words }: ExaminationsStrings,
): string {
  const final = unreleased - notFinal;
  return [
    ...(final === 0 ? [] : [words.toRelease(final)]),
    ...(notFinal === 0 ? [] : [words.awaitScore(notFinal)]),
  ].join(" \u00b7 ");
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
 * Whether staff look first at the keys of `examination` that its answers put
 * in doubt, while it is open: some are, and it needs nobody at the door.
 */
export function needsKeysChecked(
  examination: Pick<
    ListedExamination,
    "admitted_by" | "entries_waiting" | "keys_in_doubt"
  >,
): boolean {
  return needsNobody(examination) && (examination.keys_in_doubt ?? 0) > 0;
}

/**
 * From when to when candidates start `examination`, or did: a close before the
 * time stated ended it. It begins what is said.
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
    : sentenceCase(shownWindow(opens, end, language), language);
}

/** Until `closes`, or no longer, candidates start one that is running. */
export function shownOpening(
  closes: string,
  { examinations: words }: ExaminationsStrings,
  language: Language,
): string {
  return Date.parse(closes) > currentTime()
    ? words.openUntil(shownEnd(closes, language))
    : words.startsNobody;
}
