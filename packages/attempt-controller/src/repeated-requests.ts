import {
  pauseBeforeRetry,
  ProblemError,
  UnexpectedResponseError,
} from "@provatia/kernel-client";

import { ControllerClosedError } from "./errors.js";

/**
 * Maximum time a `Retry-After` adds to a pause. An answer held for longer
 * could reach the kernel after its item's time.
 */
const MAX_RETRY_AFTER_SECONDS = 60;

/** The longest time a timer takes, 24 days. */
const MAX_TIMER_MILLISECONDS = 2 ** 31 - 1;

/** Resolves once `milliseconds` have elapsed or one of `signals` aborts. */
function pause(
  milliseconds: number,
  signals: readonly AbortSignal[],
): Promise<void> {
  return new Promise((resolve) => {
    if (signals.some((signal) => signal.aborted)) {
      resolve();
      return;
    }
    const done = () => {
      // eslint-disable-next-line @typescript-eslint/no-use-before-define -- the timer and the listeners each end the others
      clearTimeout(timer);
      for (const signal of signals) {
        signal.removeEventListener("abort", done);
      }
      resolve();
    };
    const timer = setTimeout(done, milliseconds);
    for (const signal of signals) {
      signal.addEventListener("abort", done);
    }
  });
}

/**
 * Whether `error` refuses a request only because the operator has suspended
 * the tenant. The kernel refuses every request then, whatever it asks, and
 * takes it once the tenant is reinstated.
 */
function isOfSuspendedTenant(error: unknown): boolean {
  return (
    error instanceof ProblemError && error.problem.code === "tenant_suspended"
  );
}

/**
 * Whether `error` refuses a change for good. A refusal while the attempt is
 * suspended ends with the suspension; an intermediary's answer that is not
 * temporary, as 413 to an upload larger than it takes, would come again.
 */
export function isRefusedChange(error: unknown): boolean {
  return error instanceof ProblemError
    ? error.status < 500 && error.problem.code !== "attempt_suspended"
    : error instanceof UnexpectedResponseError && !error.isTemporary;
}

/**
 * Whether `error` is the answer to a request, such as the kernel's refusal of
 * a move, or one the controller throws itself. The others leave open whether
 * the kernel carried the request out, or ask for it later: no answer came, the
 * kernel failed, or an intermediary could not pass it on.
 */
export function isAnswer(error: unknown): boolean {
  return error instanceof ProblemError
    ? error.status < 500
    : error instanceof UnexpectedResponseError
      ? !error.isTemporary
      : !(error instanceof TypeError || error instanceof DOMException);
}

/**
 * Whether `error` refuses a retrieval for good. A conflict, 409, ends as the
 * attempt's state changes, which the waiting request reports; and asking
 * again past an intermediary repeats nothing that costs the candidate.
 */
export function isRefusedRetrieval(error: unknown): boolean {
  return (
    error instanceof ProblemError && error.status < 500 && error.status !== 409
  );
}

/** What came of the latest request sent. */
export type RequestOutcome =
  /** An answer, other than those below. */
  | "answered"
  /** No answer: no connection, or none within the request's timeout. */
  | "unanswered"
  /** A 429 or a 503: the kernel, or an intermediary, takes none for now. */
  | "unavailable"
  /** The refusal of every request while the tenant is suspended. */
  | "tenant_suspended";

/**
 * Sends requests again until each is answered, after the pause of
 * `pauseBeforeRetry`. A `Retry-After`, the kernel's or an intermediary's,
 * comes before that pause, so that those told the same time send apart too.
 */
export class RepeatedRequests {
  /** Aborted as the controller is closed. */
  readonly #closing: AbortSignal;
  /** Told after each answer, and each lack of one. */
  readonly #onOutcome: (outcome: RequestOutcome) => void;
  /** Ends the pauses under way. */
  #resuming = new AbortController();
  /** Whether the latest request got an answer, whatever the answer was. */
  #isConnected = true;

  constructor(
    closing: AbortSignal,
    onOutcome: (outcome: RequestOutcome) => void,
  ) {
    this.#closing = closing;
    this.#onOutcome = onOutcome;
  }

  /**
   * The result of `request`, which is given the signal that closing aborts,
   * once it succeeds. Rejects with an error that `isRefused` holds of, but
   * for the refusal of a suspended tenant's requests, and with a
   * {@link ControllerClosedError} once the controller is closed.
   */
  async send<T>(
    request: (signal: AbortSignal) => Promise<T>,
    isRefused: (error: unknown) => boolean,
  ): Promise<T> {
    let failures = 0;
    let retryAfter: number;
    while (!this.#isClosed()) {
      try {
        const result = await request(this.#closing);
        this.#showOutcome("answered");
        return result;
      } catch (error) {
        if (this.#isClosed()) {
          break;
        }
        const isAnswered =
          error instanceof ProblemError ||
          error instanceof UnexpectedResponseError;
        const isOfTenant = isOfSuspendedTenant(error);
        this.#showOutcome(
          !isAnswered
            ? "unanswered"
            : error.status === 429 || error.status === 503
              ? "unavailable"
              : isOfTenant
                ? "tenant_suspended"
                : "answered",
        );
        if (!isOfTenant && isRefused(error)) {
          throw error;
        }
        retryAfter = isAnswered
          ? Math.min(error.retryAfterSeconds ?? 0, MAX_RETRY_AFTER_SECONDS)
          : 0;
      }
      failures += 1;
      await pause(retryAfter * 1000 + pauseBeforeRetry(failures), [
        this.#closing,
        this.#resuming.signal,
      ]);
    }
    throw new ControllerClosedError();
  }

  /**
   * Ends the pauses under way: as the attempt resumes, whose suspension may
   * be what the requests were refused for, or as the connection may be back.
   */
  resume(): void {
    this.#resuming.abort();
    this.#resuming = new AbortController();
  }

  /** Resolves at the next {@link resume}, or as the controller is closed. */
  resumed(): Promise<void> {
    return pause(MAX_TIMER_MILLISECONDS, [
      this.#closing,
      this.#resuming.signal,
    ]);
  }

  /**
   * Notes what came of a request. The first answer after the connection
   * was lost ends the pauses of the others.
   */
  #showOutcome(outcome: RequestOutcome): void {
    const isConnected = outcome !== "unanswered";
    const isBack = isConnected && !this.#isConnected;
    this.#isConnected = isConnected;
    this.#onOutcome(outcome);
    if (isBack) {
      this.resume();
    }
  }

  #isClosed(): boolean {
    return this.#closing.aborted;
  }
}
