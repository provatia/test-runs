import {
  pauseBeforeRetry,
  type ProblemCode,
  ProblemError,
  UnexpectedResponseError,
} from "@provatia/kernel-client";

import type { Countdown } from "./countdown.js";
import { ControllerClosedError } from "./errors.js";

/**
 * Maximum time a `Retry-After` adds to a pause. An answer held for longer
 * could reach the kernel after its item's time.
 */
const MAX_RETRY_AFTER_SECONDS = 60;

/**
 * The most failures in a row that lengthen the pause once a time is up by the
 * page's clock, whose ceiling is 16 seconds then. The kernel gives the time of
 * an outage back from its end on, so that a page which asks again after 30
 * seconds may find nothing left of it. By the Capacity of docs/kernel.md,
 * 10,000 pages that come back within 16 seconds take 5 of the 10 processors
 * that docs/installing.md asks for them, and within 8 all of them.
 */
const MAX_FAILURES_COUNTED_PAST_TIME = 5;

/**
 * The longest delay a timer keeps, 24 days: the HTML standard takes a delay
 * as a WebIDL `long`, and a longer one runs at once.
 */
export const MAX_TIMER_MILLISECONDS = 2 ** 31 - 1;

/** Resolves once `milliseconds` have elapsed or one of `signals` aborts. */
export function pause(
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

/** Why the kernel refused what it answered with `error`, if it did. */
export function refusalCode(error: unknown): ProblemCode | undefined {
  return error instanceof ProblemError ? error.problem.code : undefined;
}

/**
 * Whether the kernel refused a request with `error`. Nothing else settles what
 * became of the request: that no answer came, that the kernel failed, or what
 * an intermediary says in its place.
 */
export function isRefusal(error: unknown): error is ProblemError {
  return error instanceof ProblemError && error.status < 500;
}

/**
 * Whether `error` refuses a retrieval for good. A conflict, 409, ends as the
 * attempt's state changes, which the waiting request reports.
 */
export function isRefusedRetrieval(error: unknown): boolean {
  return isRefusal(error) && error.status !== 409;
}

/** Whether the kernel refused a request with `error`, and no pause was why. */
export function isLastingRefusal(error: unknown): boolean {
  return isRefusal(error) && error.problem.code !== "attempt_suspended";
}

/**
 * Whether `error` refuses a change, or a file, for good. A refusal while the
 * attempt is suspended ends with the suspension; that of an intermediary, as
 * 413 to an upload larger than it takes, would come again, and keep the
 * changes after it waiting.
 */
export function isRefusedChange(error: unknown): boolean {
  return error instanceof UnexpectedResponseError
    ? !error.isTemporary
    : isLastingRefusal(error);
}

/** Whether `error` says that the signal of a request was aborted. */
function isAborted(error: unknown): boolean {
  return error instanceof DOMException && error.name === "AbortError";
}

/** What came of the latest request sent. */
export type RequestOutcome =
  /** An answer, other than those below. */
  | "answered"
  /**
   * No answer: no connection, none within the request's timeout, or, in place
   * of the kernel's, the page of a network that the device has yet to join.
   */
  | "unanswered"
  /** A 429 or a 503: the kernel, or an intermediary, takes none for now. */
  | "unavailable"
  /**
   * The kernel's refusal of every request, whatever it asks, while the
   * operator suspends the tenant.
   */
  | "tenant_suspended";

/**
 * Sends requests again until each is answered, after the pause of
 * `pauseBeforeRetry`.
 */
export class RepeatedRequests {
  /** Aborted as the controller is closed. */
  readonly #closing: AbortSignal;
  /** Told as what came of a request differs from what came of the last. */
  readonly #onOutcome: (outcome: RequestOutcome) => void;
  /** The times left, before the next of which a request is sent again. */
  readonly #times: Pick<Countdown, "secondsLeft" | "untilNextZero">;
  #resuming = new AbortController();
  #outcome: RequestOutcome = "answered";

  constructor(
    closing: AbortSignal,
    onOutcome: (outcome: RequestOutcome) => void,
    times = { secondsLeft: Infinity, untilNextZero: Infinity },
  ) {
    this.#closing = closing;
    this.#onOutcome = onOutcome;
    this.#times = times;
    closing.addEventListener("abort", () => this.#resuming.abort());
  }

  /**
   * Aborted at the next {@link resume}, and as the controller is closed: a
   * request given it is given up then, and sent again at once.
   */
  get resuming(): AbortSignal {
    return this.#resuming.signal;
  }

  /**
   * The result of `request`, which is given `ending`, or {@link resuming}
   * where there is none, once it succeeds. Rejects with an error that
   * `isRefused` holds of, but for the refusal of a suspended tenant's
   * requests, and with a {@link ControllerClosedError} once the controller is
   * closed, or `ending` is aborted, by which a request is given up before.
   */
  async send<T>(
    request: (signal: AbortSignal) => Promise<T>,
    isRefused: (error: unknown) => boolean,
    ending?: AbortSignal,
  ): Promise<T> {
    const isEnded = () => this.#closing.aborted || ending?.aborted === true;
    let failures = 0;
    let retryAfter: number;
    while (!isEnded()) {
      const { resuming } = this;
      try {
        const result = await request(ending ?? resuming);
        this.#showOutcome("answered");
        return result;
      } catch (error) {
        if (isEnded()) {
          break;
        }
        if (resuming.aborted && isAborted(error)) {
          continue;
        }
        const answer =
          error instanceof ProblemError ||
          error instanceof UnexpectedResponseError
            ? error
            : undefined;
        if (
          answer === undefined &&
          !(error instanceof TypeError || error instanceof DOMException)
        ) {
          // The controller's own, as of a move that it does not send.
          throw error;
        }
        const isOfTenant = refusalCode(error) === "tenant_suspended";
        this.#showOutcome(
          answer === undefined || answer.status < 400
            ? "unanswered"
            : answer.status === 429 || answer.status === 503
              ? "unavailable"
              : isOfTenant
                ? "tenant_suspended"
                : "answered",
        );
        if (!isOfTenant && isRefused(error)) {
          throw error;
        }
        retryAfter = Math.min(
          answer?.retryAfterSeconds ?? 0,
          MAX_RETRY_AFTER_SECONDS,
        );
      }
      failures += 1;
      await pause(
        pauseBeforeRetry(
          this.#times.secondsLeft === 0
            ? Math.min(failures, MAX_FAILURES_COUNTED_PAST_TIME)
            : failures,
          retryAfter,
          this.#times.untilNextZero,
        ),
        ending === undefined ? [this.resuming] : [this.resuming, ending],
      );
    }
    throw new ControllerClosedError();
  }

  /**
   * Sends again at once what waits to be sent again: as the attempt resumes,
   * whose suspension may be what the requests were refused for, or as the
   * connection may be back, on which a request from before may hang.
   */
  resume(): void {
    this.#resuming.abort();
    if (!this.#closing.aborted) {
      this.#resuming = new AbortController();
    }
  }

  /** Resolves at the next {@link resume}, or as the controller is closed. */
  resumed(): Promise<void> {
    return pause(MAX_TIMER_MILLISECONDS, [this.resuming]);
  }

  /**
   * Notes what came of a request. The first answer after the connection
   * was lost has the others sent again.
   */
  #showOutcome(outcome: RequestOutcome): void {
    const before = this.#outcome;
    if (outcome === before) {
      return;
    }
    this.#outcome = outcome;
    this.#onOutcome(outcome);
    if (before === "unanswered") {
      this.resume();
    }
  }
}
