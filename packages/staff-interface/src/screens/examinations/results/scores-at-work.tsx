/**
 * What holds the results of an examination back, as its results and the
 * result of each attempt say it: its rescoring, with its progress, the
 * computation of its cohort scores, or that these wait for more than that.
 */
import {
  type ExaminationInFull,
  whenShownAfter,
} from "@provatia/platform-client";
import { type ReactNode, useEffect, useRef } from "react";

import type { Loaded } from "../../../api/loading.ts";
import { Notice } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";

/** How long what is at work is shown before it is read again. */
const PROGRESS_INTERVAL_MILLISECONDS = 2000;

/**
 * Reads `examination` again while the page is shown and `work` goes on, and
 * calls `onEnded` once it has ended or another has taken its place.
 */
export function useUntilEnded(
  work: string | undefined,
  examination: Loaded<ExaminationInFull>,
  onEnded: () => void,
): void {
  const { value, refusal, reload } = examination;
  const wasAtWork = useRef(work);
  useEffect(() => {
    if (wasAtWork.current !== undefined && wasAtWork.current !== work) {
      onEnded();
    }
    wasAtWork.current = work;
    return work === undefined
      ? undefined
      : whenShownAfter(PROGRESS_INTERVAL_MILLISECONDS, reload);
    // Each reading is followed by another, a refused one too.
  }, [value, work, refusal, reload, onEnded]);
}

/** What is said of what is at work on the scores of `examination`, if anything. */
export function useScoresAtWork(
  examination: ExaminationInFull | undefined,
): string | undefined {
  const words = examinationsStrings.useStrings().results;
  const rescoring = examination?.rescoring ?? undefined;
  if (rescoring === undefined) {
    return examination?.cohort_scoring?.computing === true
      ? words.computingCohortScores
      : undefined;
  }
  const { attempts_rescored, attempts_remaining, attempts_skipped } = rescoring;
  const progress =
    attempts_remaining === 0
      ? words.isRescored
      : words.rescoringProgress(
          attempts_rescored,
          attempts_rescored + attempts_remaining,
          attempts_skipped,
        );
  return `${progress} ${words.untilRescored}`;
}

/**
 * Whether every result of `examination`, which is closed, waits for its cohort
 * scores and none is being computed: a mark is awaited, or the last computation
 * was refused.
 */
export function awaitsCohortScores({
  state,
  results_released: releasedBy,
  cohort_scoring: scoring,
}: ExaminationInFull): boolean {
  const last = scoring?.last_computation;
  return (
    state === "closed" &&
    releasedBy === "by_staff" &&
    scoring?.computing === false &&
    (last === undefined || last.refusal !== undefined)
  );
}

/**
 * That every result of `examination` {@link awaitsCohortScores}, or one that
 * changed after the release, whose scores were refused, if so.
 */
export function CohortScoresAwaited({
  examination,
}: {
  readonly examination: ExaminationInFull | undefined;
}): ReactNode {
  const { examinations: shared, results: words } =
    examinationsStrings.useStrings();
  const since = examination?.cohort_scoring?.refused_since;
  return examination === undefined ||
    (since === undefined && !awaitsCohortScores(examination)) ? null : (
    <Notice>
      <p>
        {since === undefined
          ? words.cohort.awaited
          : words.cohort.refusedSince(words.cohort.refusals[since.code])}
      </p>
      <Link to={`/examinations/${examination.id}/cohort-scores`}>
        {shared.cohortScores}
      </Link>
    </Notice>
  );
}

/** What is at work on the scores of `examination`, nothing where they stand. */
export function ScoresAtWork({
  examination,
  onEnded,
}: {
  readonly examination: Loaded<ExaminationInFull>;
  /** Is called once what was shown has ended. */
  readonly onEnded: () => void;
}): ReactNode {
  const said = useScoresAtWork(examination.value);
  useUntilEnded(said && "scores", examination, onEnded);
  return (
    <>
      <p role="status">{said}</p>
      <CohortScoresAwaited examination={examination.value} />
    </>
  );
}
