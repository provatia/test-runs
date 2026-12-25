/**
 * The kernel the gallery's stories of the complete player open their
 * attempts from: a stand-in that answers the candidate endpoints the player
 * opens an attempt and shows its item or its review with, from the page's
 * own `fetch`, for the attempts {@link serveAttempt} gives it. It answers
 * any other request, a save among them, as the kernel answers a path it
 * does not serve.
 */
import type {
  AttemptReview,
  AttemptStatus,
  CandidateSession,
  ItemView,
  Problem,
  Supports,
} from "@provatia/kernel-client";

import { AttemptLoadedEvent } from "../src/index.ts";

/**
 * The base URL of the stand-in, which no request leaves the page for,
 * since the stand-in answers each request to it.
 */
export const STAND_IN_KERNEL = "https://kernel.gallery.invalid";

/** What the stand-in answers for one attempt. */
export interface ServedAttempt {
  /** The attempt's status, which every answer carries. */
  readonly status: AttemptStatus;
  /** The item at the candidate's position, while the attempt is open. */
  readonly item?: ItemView;
  /** The review, once the attempt is completed. */
  readonly review?: AttemptReview;
  /**
   * The attempt the kernel moves this one to, as at the end of an item's
   * time, which the waiting request for the state answers with once the
   * player has shown this one, so that the player shows the move.
   */
  readonly moved?: ServedAttempt;
  /** The supports of the candidate's PNP document; none unless given. */
  readonly supports?: Supports;
}

/** The attempts the stand-in serves, by candidate session token. */
const served = new Map<string, ServedAttempt>();

/** A JSON answer of status `status` holding `body`. */
function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

/** The answer that refuses a request with `problem`, the kernel's document. */
function refusal(problem: Omit<Problem, "type">): Response {
  return new Response(JSON.stringify({ type: "about:blank", ...problem }), {
    status: problem.status,
    headers: { "Content-Type": "application/problem+json" },
  });
}

/** The kernel's answer to a path it does not serve. */
function notFound(): Response {
  return refusal({
    title: "Not Found",
    status: 404,
    code: "not_found",
    detail: "no resource has this path",
  });
}

/**
 * The answer to a wait for a change of the attempt of `token`: `moved`, once
 * a player of the page has shown the attempt, or none. It settles otherwise
 * only as the request is aborted, as the client aborts it when the story is
 * left or its time is up.
 */
function change(
  token: string,
  moved: ServedAttempt | undefined,
  signal: AbortSignal | null | undefined,
): Promise<Response> {
  return new Promise((resolve, reject) => {
    signal?.addEventListener("abort", () => {
      reject(signal.reason as Error);
    });
    if (moved !== undefined) {
      window.addEventListener(
        AttemptLoadedEvent.type,
        () => {
          served.set(token, moved);
          resolve(jsonResponse(moved.status));
        },
        { once: true, ...(signal ? { signal } : {}) },
      );
    }
  });
}

/** The stand-in's answer to the request of `url` with `init`. */
function answer(url: URL, init: RequestInit | undefined): Promise<Response> {
  const token = new Headers(init?.headers)
    .get("Authorization")
    ?.replace(/^Bearer /, "");
  const attempt = token === undefined ? undefined : served.get(token);
  if (
    token === undefined ||
    attempt === undefined ||
    (init?.method ?? "GET") !== "GET"
  ) {
    return Promise.resolve(notFound());
  }
  const { status } = attempt;
  const prefix = `/v1/attempts/${status.attempt}`;
  switch (url.pathname) {
    case "/v1/candidate-session": {
      const session: CandidateSession = {
        ...status,
        supports: attempt.supports ?? {
          active: [],
          offered: [],
          prohibited: [],
        },
      };
      return Promise.resolve(jsonResponse(session));
    }
    case `${prefix}/state`:
      return url.searchParams.has("wait")
        ? change(token, attempt.moved, init?.signal)
        : Promise.resolve(jsonResponse(status));
    case `${prefix}/item`:
      // A completed attempt presents no item, as the kernel says.
      return Promise.resolve(
        attempt.item === undefined
          ? refusal({
              title: "Conflict",
              status: 409,
              code: "attempt_not_in_progress",
              detail: `attempt ${status.attempt} is completed`,
            })
          : jsonResponse(attempt.item),
      );
    case `${prefix}/review`:
      return Promise.resolve(
        attempt.review === undefined
          ? notFound()
          : jsonResponse(attempt.review),
      );
    default:
      return Promise.resolve(notFound());
  }
}

/** The page's own `fetch`, which every request elsewhere goes to. */
const pageFetch = window.fetch.bind(window);

window.fetch = (input: RequestInfo | URL, init?: RequestInit) => {
  const url = new URL(input instanceof Request ? input.url : input);
  return url.origin === STAND_IN_KERNEL
    ? answer(url, init)
    : pageFetch(input, init);
};

/**
 * Holds the clock that counts the time left, so that a story of a time limit
 * looks the same whenever it is seen.
 */
export function holdClock(): void {
  const now = performance.now();
  performance.now = () => now;
}

/**
 * Has the stand-in serve `attempt` to the candidate session token `token`,
 * which a story gives its player.
 */
export function serveAttempt(token: string, attempt: ServedAttempt): void {
  served.set(token, attempt);
}
