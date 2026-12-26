/** What stands beside the cohort scores of an examination that standardises some. */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { examinationsStrings } from "../../locales/part-strings.ts";

/**
 * Says that standardised scores compare the candidates of one examination
 * alone, where `scores`, its cohort scores, have one.
 */
export function StandardisedNote({
  scores = [],
}: {
  readonly scores: ExaminationInFull["cohort_scores"];
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return scores.some(({ method }) => method === "standardised") ? (
    <p className="provatia-field-description">{words.standardisedCompare}</p>
  ) : null;
}
