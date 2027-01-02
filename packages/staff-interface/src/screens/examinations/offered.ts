/**
 * The test an examination offers, as of the version it offers: a later one
 * may have other parts, scores, and context variables.
 */
import type { Scope, Test } from "@provatia/platform-client";
import { useState } from "react";

import { withParameter } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { useRead } from "../../api/reads.tsx";
import type { Refusal } from "../../api/refusal.tsx";
import type { Language } from "../../locales/locale.ts";
import type { ExaminationsStrings } from "../../locales/part-strings.ts";
import { shownTime } from "../../time/shown.ts";
import type { Settings } from "./settings/settings.ts";

/** The path of `test` with the outline of its version `version`. */
export function offeredPath(test: string, version: number): string {
  return withParameter(`/v1/tests/${test}`, "version", String(version));
}

/** Who made `test`, and when, which tells it from another of its title. */
export function madeOf(
  { created_by: name, created_at: time }: Test,
  words: ExaminationsStrings["examinations"],
  language: Language,
): string {
  return words.testMade(name, shownTime(time, language));
}

/** Whether `scopes` let a staff member read the test of an examination. */
export function readsOffered(scopes: readonly Scope[]): boolean {
  return (
    scopes.includes("examinations:read") &&
    (scopes.includes("content:read") || scopes.includes("examinations:write"))
  );
}

/** The test that a form of settings names. */
export interface Offered {
  /** The test, once it is read. */
  readonly test: Test | undefined;
  /** Whether the version named is still to be read. */
  readonly isAwaited: boolean;
  /** Why it was not read, if it was not. */
  readonly refusal: Refusal | undefined;
  /** Reads it again. */
  readonly retry: () => void;
}

/**
 * The test that `settings` name, as of the version they name, and whether
 * the form is to be drawn: once the first one is read or refused, since what
 * depends on it moves what a pointer is about to press. `chosen`, read as of
 * its latest version, is not read again for that one, and stands in for
 * another version until that is read.
 */
export function useOffered(
  { test, version }: Settings,
  chosen: Test | undefined,
): { readonly offered: Offered; readonly isDrawn: boolean } {
  const isRead =
    test === "" || (chosen?.id === test && chosen.version === version);
  const { value, isEarlier, refusal, retry } = useLoaded<Test>(
    isRead ? undefined : offeredPath(test, version),
    { isAside: true },
  );
  const isAwaited =
    !isRead && (value === undefined || isEarlier) && refusal === undefined;
  const [isDrawn, setIsDrawn] = useState(!isAwaited);
  if (!isAwaited && !isDrawn) {
    setIsDrawn(true);
  }
  useRead(!isDrawn);
  return {
    offered: {
      test: [isRead ? undefined : value, chosen].find(
        (each) => each?.id === test,
      ),
      isAwaited,
      refusal: isRead ? undefined : refusal,
      retry,
    },
    isDrawn,
  };
}
