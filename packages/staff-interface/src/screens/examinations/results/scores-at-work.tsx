/**
 * What is at work on the scores of an examination, as its results and the
 * result of each attempt say it: its rescoring, with its progress, or the
 * computation of its cohort scores.
 */
import {
  type ExaminationInFull,
  whenShownAfter,
} from "@provatia/platform-client";
import { type ReactNode, useEffect, useRef } from "react";

import type { Loaded } from "../../../api/loading.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";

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
  return attempts_remaining === 0
    ? words.rescoringEnds
    : words.rescoringProgress(
        attempts_rescored,
        attempts_rescored + attempts_remaining,
        attempts_skipped,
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
  return <p role="status">{said}</p>;
}
