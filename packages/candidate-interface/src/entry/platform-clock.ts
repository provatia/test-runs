/**
 * The time by the assessment platform's clock, and how long it asks to be left
 * alone. The clock of the device may be wrong by hours, and what a candidate
 * may still do depends on the platform's.
 */

/** How far the platform's clock is ahead of the device's, in milliseconds. */
let aheadBy = 0;

/**
 * The seconds that the `Retry-After` of the last request's answer asks to wait,
 * and 0 where it has none, or no answer came.
 */
export let retryAfterSeconds = 0;

/**
 * The time now, in milliseconds since 1970, to the second that the last answer
 * of the platform states; by the device's clock before the first.
 */
export function platformNow(): number {
  return Date.now() + aheadBy;
}

/**
 * Sends a request as `fetch` does, and takes the time from the `Date` of its
 * answer (RFC 9110, section 6.6.1), and the wait from its `Retry-After`, which
 * a page on the platform's origin reads.
 */
export async function fetchWithTime(
  path: string,
  init: RequestInit,
): Promise<Response> {
  retryAfterSeconds = 0;
  const response = await fetch(path, init);
  retryAfterSeconds = Number(response.headers.get("retry-after")) || 0;
  const answeredAt = Date.parse(response.headers.get("date") ?? "");
  if (!Number.isNaN(answeredAt)) {
    aheadBy = answeredAt - Date.now();
  }
  return response;
}
