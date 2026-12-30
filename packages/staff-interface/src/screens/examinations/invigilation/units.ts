/** What the sections of a test, and its units whose time runs, are called. */
import type { Examination, Test } from "@provatia/platform-client";
import { useCallback } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { calledOf } from "../needs.tsx";
import { offeredPath } from "../offered.ts";

/** What stands for a name while the test is read. */
const AWAITED = "…";

/** What a part of a test is called by. */
type Named = Parameters<typeof calledOf>[0];

/**
 * Gives the title of one of the `partsOf` the test of `examination` by its
 * QTI identifier, which stands for it where the test gives none, as a
 * question with a time of its own. The test is read once a name `isNeeded`.
 */
function useNames(
  examination: Pick<Examination, "test" | "test_version"> | undefined,
  isNeeded: boolean,
  partsOf: (test: Test) => readonly Named[],
): (identifier: string) => string {
  const { value, refusal } = useLoaded<Test>(
    examination === undefined || !isNeeded
      ? undefined
      : offeredPath(examination.test, examination.test_version),
    { isAside: true },
  );
  const isAwaited = value === undefined && refusal === undefined;
  return useCallback(
    (identifier) =>
      isAwaited
        ? AWAITED
        : calledOf(
            (value && partsOf(value))?.find(
              (part) => part.identifier === identifier,
            ) ?? { identifier },
          ),
    [value, partsOf, isAwaited],
  );
}

const unitsOf = (test: Test) => test.timed_units;
const sectionsOf = (test: Test) => test.parts.flatMap((part) => part.sections);

/** The names of the units whose time runs, as {@link useNames} gives them. */
export function useUnitNames(
  examination: Pick<Examination, "test" | "test_version"> | undefined,
  isNeeded: boolean,
): (identifier: string) => string {
  return useNames(examination, isNeeded, unitsOf);
}

/** The names of the sections, as {@link useNames} gives them. */
export function useSectionNames(
  examination: Pick<Examination, "test" | "test_version"> | undefined,
  isNeeded: boolean,
): (identifier: string) => string {
  return useNames(examination, isNeeded, sectionsOf);
}
