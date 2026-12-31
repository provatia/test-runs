import type { Problem } from "./types.js";

/**
 * The kernel answered with a problem document: it refused the request, or,
 * with a status of 500 or above, failed while handling it, in which case
 * the request may be repeated, after {@link ProblemError.retryAfterSeconds}
 * where it is given.
 */
export class ProblemError extends Error {
  override readonly name = "ProblemError";

  /** The HTTP status of the response, which the problem need not state. */
  readonly status: number;

  readonly problem: Problem;

  /**
   * How long the kernel asks to wait before the request is sent again, its
   * `Retry-After`, which every 503 of the kernel carries.
   */
  readonly retryAfterSeconds: number | undefined;

  constructor(status: number, problem: Problem, retryAfterSeconds?: number) {
    super(problem.detail);
    this.status = status;
    this.problem = problem;
    this.retryAfterSeconds = retryAfterSeconds;
  }
}

/**
 * The statuses below 500 that ask for the same request later: 408 Request
 * Timeout, the kernel's answer to a body that stopped arriving, and 429 Too
 * Many Requests, an intermediary's (RFC 9110, section 15.5.9, and RFC 6585,
 * section 4).
 */
const LATER_STATUSES: ReadonlySet<number> = new Set([408, 429]);

/** Whether an answer with `status` asks for the same request later. */
export function asksForLater(status: number): boolean {
  return LATER_STATUSES.has(status);
}

/**
 * A response that is neither the answer the operation describes, whole, nor a
 * problem of the kernel's that {@link ProblemError} holds, such as an
 * intermediary sends when it cannot reach the kernel or takes no more requests
 * for now, or the kernel to a body that stopped arriving.
 */
export class UnexpectedResponseError extends Error {
  override readonly name = "UnexpectedResponseError";

  readonly status: number;

  /** The response's media type, without parameters, if it has one. */
  readonly contentType: string | undefined;

  /**
   * How long the response asks to wait before the request is sent again, its
   * `Retry-After`, if it has one that a page may read: on another origin,
   * where `Access-Control-Expose-Headers` names it.
   */
  readonly retryAfterSeconds: number | undefined;

  constructor(
    status: number,
    contentType: string | undefined,
    retryAfterSeconds?: number,
  ) {
    super(
      `the kernel's address answered with status ${status} and ${contentType ?? "no content type"}`,
    );
    this.status = status;
    this.contentType = contentType;
    this.retryAfterSeconds = retryAfterSeconds;
  }

  /**
   * Whether the same request may be answered later: a success that is not the
   * kernel's is the page of a captive portal, or an answer cut short.
   */
  get isTemporary(): boolean {
    return this.status < 400 || this.status >= 500 || asksForLater(this.status);
  }
}

/**
 * `body` as the kernel's problem document, which states a `code` and a
 * `detail`, or `undefined` for another, such as an intermediary's. A code
 * the client does not know is the kernel's too: a release may add some.
 */
export function kernelProblem(body: unknown): Problem | undefined {
  if (typeof body !== "object" || body === null) {
    return undefined;
  }
  const { code, detail } = body as Record<string, unknown>;
  return typeof code === "string" && typeof detail === "string"
    ? (body as Problem)
    : undefined;
}
