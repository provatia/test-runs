/** How long the tests wait for what they expect, in Node.js or in a browser. */

/**
 * How long a test waits for a condition or an event before it fails with
 * its own message, in milliseconds. The longest such wait of the player's
 * suite against a kernel took 3.8 s at a load of 15 on 10 processors, and
 * one of 4 s failed 2 of 20 runs at a load of 34; this is three times the
 * longest, and under the `testTimeout` of {@link TEST_WAITS}, so that the
 * test's timeout does not report the failure first.
 */
export const MAX_WAIT_MILLISECONDS = 12_000;

/**
 * The options of the Vitest configuration of a package whose tests wait
 * for what the player's against a kernel wait for, which its projects
 * inherit; the staff interface's measures its own. `expect.poll` waits
 * {@link MAX_WAIT_MILLISECONDS}, where
 * Vitest's 1 s fails under load, and a test may take twice that, above
 * Vitest's 5 s in Node.js (https://vitest.dev/config/testtimeout).
 */
export const TEST_WAITS = {
  testTimeout: 2 * MAX_WAIT_MILLISECONDS,
  expect: { poll: { timeout: MAX_WAIT_MILLISECONDS } },
} as const;

/**
 * How long a test waits for what follows a time limit or the end of a
 * delivery, in milliseconds, from up to 2 s before it: the 10 s after it
 * within which a candidate's waiting request returns (`specs/kernel/candidate-session`
 * "Waiting requests at a time limit"), and the wait for what follows that. The
 * test states a timeout of its own, {@link LIMIT_TEST_MILLISECONDS}.
 */
export const LIMIT_WAIT_MILLISECONDS = 12_000 + MAX_WAIT_MILLISECONDS;

/** The timeout of a test that waits for a time limit, with its other waits. */
export const LIMIT_TEST_MILLISECONDS = 3 * LIMIT_WAIT_MILLISECONDS;

/**
 * The timer functions of the runtime, taken when this module loads, so
 * that a deadline elapses in real time in a test that fakes the timers.
 */
const { clearTimeout, setTimeout } = globalThis;

/**
 * The value of `wait`, or a rejection naming `event` when `wait` has not
 * settled within {@link MAX_WAIT_MILLISECONDS} of real time, timers faked
 * by the test or not.
 */
export function withinWait<T>(event: string, wait: Promise<T>): Promise<T> {
  const deadline = Promise.withResolvers<never>();
  const timer = setTimeout(() => {
    deadline.reject(
      new Error(`${event} did not occur within ${MAX_WAIT_MILLISECONDS} ms`),
    );
  }, MAX_WAIT_MILLISECONDS);
  return Promise.race([wait, deadline.promise]).finally(() => {
    clearTimeout(timer);
  });
}

/**
 * The value of an event: `listen` starts listening, calls `occurred` once
 * the event occurs, and returns what stops listening, which runs once the
 * wait ends. Rejects as {@link withinWait} does.
 */
export function eventWithinWait<T>(
  event: string,
  listen: (occurred: (value: T) => void) => () => void,
): Promise<T> {
  const occurrence = Promise.withResolvers<T>();
  const stop = listen(occurrence.resolve);
  return withinWait(event, occurrence.promise).finally(stop);
}
