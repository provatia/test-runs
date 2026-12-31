/**
 * The sections that a failure of their CAT engine cut short, which a score
 * looks no different for (`specs/platform/results` "Sections a CAT engine's
 * failure cut short").
 */
import type { ResultOfOneAttempt, Test } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";

/**
 * Says which sections of `result` ended early, by their titles in `test`, and
 * by their identifiers for a staff member who may not read it.
 */
export function CutShort({
  result: { sections_cut_short: sections },
  test,
  isAwaited,
}: {
  readonly result: ResultOfOneAttempt;
  readonly test: Test | undefined;
  /** Whether `test` is still to be read. */
  readonly isAwaited: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const list = new Intl.ListFormat(useLanguage());
  if (sections.length === 0) {
    return null;
  }
  const titles = new Map(
    test?.parts.flatMap((part) =>
      part.sections.map(({ identifier, title }) => [identifier, title]),
    ),
  );
  return (
    <p className={isAwaited ? "staff-awaited" : undefined}>
      {words.cutShort(
        list.format(sections.map((name) => titles.get(name) ?? name)),
      )}
    </p>
  );
}
