/**
 * What a test in the browser finds in place of `management.ts`, by the
 * condition `browser` of `package.json`: functions of the same names, each of
 * which calls a command of `commands.ts`.
 */
import { commands } from "vitest/browser";

import type * as management from "./management.ts";

export const {
  annulItem,
  attemptResult,
  giveBreakBack,
  issueCandidateSessionToken,
  resumeAttempt,
  startAttemptOf,
  suspendAttempt,
  terminateAttempt,
} = commands as unknown as typeof management;
