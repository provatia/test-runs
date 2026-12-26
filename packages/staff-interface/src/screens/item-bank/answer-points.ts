/**
 * What one answer to a question gives, such as an option chosen or a gap
 * filled, compared as the platform compares it, and said in words
 * (`specs/platform/test-templates` "Points of an answer").
 */
import type { AnswerPoints } from "@provatia/platform-client";
import { useCallback } from "react";

import { itemBankStrings } from "../../locales/part-strings.ts";

/** What one answer gives, each range once; none where it is not known. */
export type Answers = readonly AnswerPoints[];

/** Whether each of `these` has its like among `others`. */
function areAmong(these: Answers, others: Answers): boolean {
  return these.every(({ least, most }) =>
    others.some(
      (other) => other.least === least && (least === 0 || other.most === most),
    ),
  );
}

/**
 * Whether questions whose answers give `these` and `others` score alike, or
 * may, since what those of one give is not known.
 */
export function areAlike(these: Answers, others: Answers): boolean {
  return (
    these.length === 0 ||
    others.length === 0 ||
    (areAmong(these, others) && areAmong(others, these))
  );
}

/** What the answers to a question must give that is to score as `asked`. */
export function useMustGive(): (asked: Answers) => string {
  const { answers: words } = itemBankStrings.useStrings();
  return useCallback(
    (asked) =>
      asked.map(({ least, most }) => words.mustGive(least, most)).join("; "),
    [words],
  );
}
