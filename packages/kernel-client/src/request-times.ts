/**
 * How long the requests of a candidate's page wait, and when one that failed
 * is sent again, in a module of its own: the candidate interface keeps the
 * same times with the assessment platform, and its first page loads no more
 * of this package.
 */

/**
 * Timeout of a request, in milliseconds: without the kernel's complete
 * answer by then, it rejects with a `DOMException` named `TimeoutError`.
 * The kernel's budgets are below a second; the rest allows for a slow
 * connection carrying an item's markup.
 */
export const REQUEST_TIMEOUT_MILLISECONDS = 30_000;

/**
 * How much longer than its wait a waiting request for the state waits for
 * the kernel's answer before it rejects with a `DOMException` named
 * `TimeoutError`.
 */
export const WAIT_MARGIN_MILLISECONDS = 10_000;

/** The ceiling of the pause after a request failed once. */
const FIRST_CEILING_MILLISECONDS = 1000;

/** The highest ceiling of the pause, however often the request failed. */
const MAX_CEILING_MILLISECONDS = 30_000;

/**
 * The pause, in milliseconds, before a request that failed `failures` times
 * in a row, at least once, is sent again. It is drawn at random from above
 * half a ceiling up to it, so that pages whose requests failed together send
 * them again apart; the ceiling doubles with each failure, from 1 to 30
 * seconds.
 */
export function pauseBeforeRetry(failures: number): number {
  const ceiling = Math.min(
    FIRST_CEILING_MILLISECONDS * 2 ** (failures - 1),
    MAX_CEILING_MILLISECONDS,
  );
  return ceiling * (1 - Math.random() / 2);
}
