/**
 * The way to the released result for which a new scale of the cohort scores was
 * refused, that of a rescoring included, by the name of its candidate: there
 * it is given the score that it lacks, or its candidate withdrawn
 * (`specs/platform/staff-interface/examinations` "New scale refused for a
 * released result").
 */
import type { ResultOfOneAttempt } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../api/loading.ts";
import type { Refusal } from "../api/refusal.tsx";
import { useStrings } from "../locales/localization.tsx";
import { Link } from "../navigation/routing.tsx";

/** That way, where `refusal`, of a request for `examination`, is of that. */
export function LackingResult({
  examination,
  refusal,
}: {
  readonly examination: string;
  readonly refusal: Refusal | undefined;
}): ReactNode {
  const { resultOf } = useStrings();
  const problem = refusal?.problem as
    | { readonly code: string; readonly attempts?: readonly string[] }
    | undefined;
  const attempt =
    problem?.code === "source_missing" ? problem.attempts?.[0] : undefined;
  const { value: result } = useLoaded<ResultOfOneAttempt>(
    attempt === undefined ? undefined : `/v1/attempts/${attempt}/result`,
    { isAside: true },
  );
  return attempt === undefined ? null : (
    <p>
      <Link to={`/examinations/${examination}/results/${attempt}`}>
        {resultOf(result?.name)}
      </Link>
    </p>
  );
}
