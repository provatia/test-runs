/**
 * How long the requests of a candidate's page wait, and when one that failed
 * is sent again, in a module of its own: the candidate interface keeps the
 * same times with the assessment platform, and its first page loads no more
 * of this package.
 */

/**
 * Timeout of a request, in milliseconds: once nothing of the answer has
 * arrived for so long, it rejects with a `DOMException` named `TimeoutError`.
 * The kernel's budgets are below a second; the rest allows for a slow
 * connection.
 */
export const REQUEST_TIMEOUT_MILLISECONDS = 30_000;

/**
 * How much longer than its wait a waiting request for the state waits for
 * the kernel's answer before it rejects with a `DOMException` named
 * `TimeoutError`.
 */
export const WAIT_MARGIN_MILLISECONDS = 10_000;

/** The ceiling of the pause after a request failed once, and the lowest. */
const FIRST_CEILING_MILLISECONDS = 1000;

/** The highest ceiling of the pause, however often the request failed. */
const MAX_CEILING_MILLISECONDS = 30_000;

/**
 * The pause, in milliseconds, before a request that failed `failures` times
 * in a row, at least once, is sent again. It is drawn at random from above
 * half a ceiling up to it, so that pages whose requests failed together send
 * them again apart; the ceiling doubles with each failure, from 1 to 30
 * seconds. The time that the last answer's `Retry-After` gives comes before
 * it. Together they are drawn from a ceiling of half of `secondsLeft`, the
 * time until what the request has to come before, where that is less.
 */
export function pauseBeforeRetry(
  failures: number,
  retryAfterSeconds = 0,
  secondsLeft = Infinity,
): number {
  const share = 1 - Math.random() / 2;
  const ceiling = Math.min(
    FIRST_CEILING_MILLISECONDS * 2 ** (failures - 1),
    MAX_CEILING_MILLISECONDS,
  );
  return Math.min(
    retryAfterSeconds * 1000 + ceiling * share,
    Math.max((secondsLeft * 1000) / 2, FIRST_CEILING_MILLISECONDS) * share,
  );
}
