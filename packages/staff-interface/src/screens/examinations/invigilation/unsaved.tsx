/**
 * What is lost where the attempt of a candidate without a connection ends:
 * their page alone holds what they wrote since
 * (`specs/platform/staff-interface/invigilation` "Answers that nobody has yet").
 */
import type { ObservedEntry } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { shownClock } from "../../../time/shown.ts";
import { unheardSince } from "./observation.ts";

/**
 * How many of `entries`, whose attempts are about to end, have no connection,
 * and since when, if any has none. The one entry of a page of its own `isAlone`.
 */
export function Unsaved({
  entries,
  isAlone = false,
}: {
  readonly entries: readonly ObservedEntry[];
  readonly isAlone?: boolean;
}): ReactNode {
  const { unsaved } = examinationsStrings.useStrings().invigilation;
  const language = useLanguage();
  const [first, ...others] = entries
    .flatMap((entry) => unheardSince(entry) ?? [])
    .sort((one, other) => Date.parse(one) - Date.parse(other));
  if (first === undefined) {
    return null;
  }
  const since = shownClock(first, language);
  return (
    <p>
      {isAlone ? unsaved.ofOne(since) : unsaved.of(others.length + 1, since)}
    </p>
  );
}
