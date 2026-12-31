import { REQUEST_TIMEOUT_MILLISECONDS } from "@provatia/kernel-client";

import { fetchWithTime } from "../platform-clock.ts";

/**
 * Asks the assessment platform for its time alone, which the answer to a
 * request for the page's head states: a request for an entry would take it from
 * another computer. Answers whether one came.
 */
export async function askTime(): Promise<boolean> {
  try {
    await fetchWithTime(location.pathname, {
      method: "HEAD",
      cache: "no-store",
      signal: AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS),
    });
    return true;
  } catch {
    return false;
  }
}
