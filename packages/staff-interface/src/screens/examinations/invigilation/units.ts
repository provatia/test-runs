/** What the units of a test whose time runs are called. */
import type { Examination, Test } from "@provatia/platform-client";
import { useCallback } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { calledOf } from "../needs.tsx";
import { offeredPath } from "../offered.ts";

/** What stands for a name while the test is read. */
const AWAITED = "…";

/**
 * Gives the title of a unit of the test of `examination` by its QTI
 * identifier, which stands for it where the test gives none, as a question
 * with a time of its own. The test is read once a name `isNeeded`.
 */
export function useUnitNames(
  examination: Pick<Examination, "test" | "test_version"> | undefined,
  isNeeded: boolean,
): (identifier: string) => string {
  const { value, refusal } = useLoaded<Test>(
    examination === undefined || !isNeeded
      ? undefined
      : offeredPath(examination.test, examination.test_version),
    { isAside: true },
  );
  const units = value?.timed_units;
  const isAwaited = value === undefined && refusal === undefined;
  return useCallback(
    (identifier) =>
      isAwaited
        ? AWAITED
        : calledOf(
            units?.find((unit) => unit.identifier === identifier) ?? {
              identifier,
            },
          ),
    [units, isAwaited],
  );
}
