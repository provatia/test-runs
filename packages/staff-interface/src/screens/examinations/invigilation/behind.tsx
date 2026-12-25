/**
 * Why what an invigilator sees may have changed since: the observation is not
 * read, and is asked for again by itself, so that nothing is to be pressed.
 */
import type { ReactNode } from "react";

import { type Refusal, RefusalNotice } from "../../../api/refusal.tsx";
import { Notice } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";

/** The notice of `refusal`, that of the last reading; none without one. */
export function Behind({
  refusal,
}: {
  readonly refusal: Refusal | undefined;
}): ReactNode {
  const { isBehind } = examinationsStrings.useStrings().invigilation;
  return refusal !== undefined && refusal.problem === undefined ? (
    <Notice tone="error">{isBehind}</Notice>
  ) : (
    <RefusalNotice refusal={refusal} />
  );
}
