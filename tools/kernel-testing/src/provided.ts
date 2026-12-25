/**
 * What a test reads of the global setup of `setup.ts`, in Node.js or in a
 * browser: this module imports nothing of Node.js.
 */
import { inject } from "vitest";

import type { ProvidedAttempt } from "./setup.ts";

/** The attempt the project's global setup started for `opening`. */
export function providedAttempt(opening: string): ProvidedAttempt {
  const attempt = inject("attempts")[opening];
  if (attempt === undefined) {
    throw new Error(
      `the global setup started no attempt for ${opening}; name it among the openings of test/kernel/setup.ts`,
    );
  }
  return attempt;
}

/**
 * The candidate session token of the second connection to the attempt the
 * project's global setup started for `opening`.
 */
export function otherCandidateSessionToken(opening: string): string {
  const token = providedAttempt(opening).otherCandidateSessionToken;
  if (token === undefined) {
    throw new Error(
      `the global setup opened no second connection for ${opening}; name it in test/kernel/setup.ts as { name: "${opening}", secondConnection: true }`,
    );
  }
  return token;
}
