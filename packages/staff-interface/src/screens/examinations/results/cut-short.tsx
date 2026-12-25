/**
 * The sections that a failure of their CAT engine cut short, which a score
 * looks no different for (`specs/platform/results` "Sections a CAT engine's
 * failure cut short").
 */
import type {
  ExaminationInFull,
  ResultOfOneAttempt,
  Scope,
  Test,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { offeredPath } from "../offered.ts";

/**
 * Says which sections of `result` ended early, by their titles for a staff
 * member who may read the test and by their identifiers otherwise.
 */
export function CutShort({
  result,
  scopes,
}: {
  readonly result: ResultOfOneAttempt;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const words = examinationsStrings.useStrings().results;
  const list = new Intl.ListFormat(useLanguage());
  const { sections_cut_short: sections } = result;
  const readsTitles =
    sections.length > 0 &&
    scopes.includes("examinations:read") &&
    scopes.includes("content:read");
  const examination = useLoaded<ExaminationInFull>(
    readsTitles ? `/v1/examinations/${result.examination}` : undefined,
    { isAside: true },
  );
  const test = useLoaded<Test>(
    examination.value === undefined
      ? undefined
      : offeredPath(examination.value.test, examination.value.test_version),
    { isAside: true },
  );
  const isAwaited =
    readsTitles &&
    test.value === undefined &&
    examination.refusal === undefined &&
    test.refusal === undefined;
  if (sections.length === 0) {
    return null;
  }
  const titles = new Map(
    test.value?.parts.flatMap((part) =>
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
