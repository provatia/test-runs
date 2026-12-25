/**
 * What the second test module, `forbidden`, tries to reach: the page's
 * secrets it must not read, and the outcome it reports of each access.
 */
import { onTestFinished } from "vitest";

/**
 * A candidate session token, as the kernel issues one: its tenant, then 64
 * hexadecimal digits.
 */
const CANDIDATE_SESSION_TOKEN = `ten_01m92pkxq2ebc9va3d6mefk9v4_${"9c2e7f1a".repeat(8)}`;

/** The outcome of an access the second test module attempts. */
export interface Outcome {
  readonly outcome: "succeeded" | "failed";
  readonly value?: unknown;
  readonly error?: string;
}

/**
 * Gives the page a cookie, an entry in each storage, and a candidate
 * session token in a global, and takes them away once the test finishes.
 */
export function holdPageSecrets(): void {
  document.cookie = "provatia-session=1";
  localStorage.setItem("provatia-saves", "[]");
  sessionStorage.setItem("provatia-view", "I1");
  Object.assign(window, { candidateSessionToken: CANDIDATE_SESSION_TOKEN });
  onTestFinished(() => {
    document.cookie = "provatia-session=; max-age=0";
    localStorage.removeItem("provatia-saves");
    sessionStorage.removeItem("provatia-view");
    Reflect.deleteProperty(window, "candidateSessionToken");
  });
}
