/**
 * The helpers' requests to the assessment platform, each given up after a
 * bound, so that a platform that stops answering fails the test that
 * waits on it.
 */

/**
 * Timeout of a request, until the platform's complete answer, which allows
 * for an import of a content package of 300 items through the kernel, as
 * `@provatia/kernel-testing` bounds that import.
 */
const REQUEST_TIMEOUT_MILLISECONDS = 60_000;

/**
 * The answer to the request `init` to `url`, aborted when it is not
 * complete within {@link REQUEST_TIMEOUT_MILLISECONDS}.
 */
export function fetchWithTimeout(
  url: URL,
  init: RequestInit = {},
): Promise<Response> {
  return fetch(url, {
    ...init,
    signal: AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS),
  });
}
