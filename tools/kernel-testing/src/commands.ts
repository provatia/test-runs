/**
 * Functions that a test in the browser calls and that run in Node.js, which
 * holds the API credential: the commands of a Vitest project.
 */
import type { BrowserCommand } from "vitest/node";

import {
  annulItem,
  attemptResult,
  giveBreakBack,
  issueCandidateSessionToken,
  resumeAttempt,
  startAttemptOf,
  suspendAttempt,
  terminateAttempt,
} from "./management.ts";

/** `functions` as commands, which Vitest gives its context first. */
export function asCommands(
  functions: Readonly<Record<string, (...given: never[]) => unknown>>,
): Record<string, BrowserCommand<never[]>> {
  return Object.fromEntries(
    Object.entries(functions).map(([name, called]) => [
      name,
      (_context, ...given) => called(...given),
    ]),
  );
}

/** The commands that `management-in-browser.ts` calls. */
export const MANAGEMENT_COMMANDS = asCommands({
  annulItem,
  attemptResult,
  giveBreakBack,
  issueCandidateSessionToken,
  resumeAttempt,
  startAttemptOf,
  suspendAttempt,
  terminateAttempt,
});
