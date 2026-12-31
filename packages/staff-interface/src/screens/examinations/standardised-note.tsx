/** What stands beside the cohort scores of an examination that standardises some. */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { examinationsStrings } from "../../locales/part-strings.ts";

/**
 * Says that standardised scores compare the candidates of one examination
 * alone, where `scores`, its cohort scores, have one; and where `isLeft` holds,
 * what that means for those moved to another.
 */
export function StandardisedNote({
  scores = [],
  isLeft = false,
}: {
  readonly scores: ExaminationInFull["cohort_scores"];
  readonly isLeft?: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return scores.some(({ method }) => method === "standardised") ? (
    <p className="provatia-field-description">
      {isLeft ? words.comparedElsewhere : words.standardisedCompare}
    </p>
  ) : null;
}
