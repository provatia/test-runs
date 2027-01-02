/**
 * A request to the assessment platform's API from a page on its origin,
 * answered as a value or a refusal, never by a rejected promise.
 */
import type { Problem } from "./openapi.js";

/** What the API answered to a request. */
export type Answer<Value> =
  | {
      readonly ok: true;
      readonly value: Value;
      /**
       * The entity tag of what a change of the resource changes, which a
       * `GET` and a `PATCH` of one answer with, and a list that is looked at:
       * the `ifMatch` of its next change.
       */
      readonly tag?: string;
    }
  | {
      readonly ok: false;
      /**
       * The status of the refusal; that of the success, such as 200, when
       * its file did not arrive whole; or 0 when no answer came in time, the
       * request was aborted, or the answer's body is not the JSON it
       * declares.
       */
      readonly status: number;
      /** The refusal's problem document, when it has one. */
      readonly problem: Problem | undefined;
    };

/** A file sent as the body of a request, in place of JSON. */
export interface RequestFile {
  readonly content: Blob;
  /** The media type the endpoint takes. */
  readonly mediaType:
    | "application/zip"
    | "application/octet-stream"
    | "text/csv"
    | "image/jpeg"
    | "image/png";
}

/** How a request is made beyond its method and path. */
export interface RequestOptions {
  /** The JSON body. */
  readonly body?: unknown;
  /** The JSON body's media type; `application/json` unless given. */
  readonly mediaType?: "application/json" | "application/merge-patch+json";
  /** A file, such as a content package, sent as the body in place of JSON. */
  readonly file?: RequestFile;
  /** A bearer token, such as an entry token or a sign-in link's secret. */
  readonly bearer?: string;
  /**
   * The entity tag of the resource as it was read, which a `PATCH` needs:
   * the change is refused with 412 when another has changed it since.
   */
  readonly ifMatch?: string | undefined;
  /**
   * The key under which a request that creates a resource or acts on one is
   * carried out once, however often it is repeated.
   */
  readonly idempotencyKey?: string;
  /** Aborts the request, such as when the page that made it is left. */
  readonly signal?: AbortSignal;
  /**
   * The longest the request waits for its whole answer, in milliseconds,
   * where somebody waits for it who should learn sooner that none comes; 2
   * minutes unless given, and 12 with a file.
   */
  readonly timeoutMilliseconds?: number;
  /** Further headers, such as those of Safe Exam Browser's hashes. */
  readonly headers?: Readonly<Record<string, string>>;
  /**
   * What sends the request in place of the browser's `fetch`, such as one
   * that sends a refused one again.
   */
  readonly fetch?: (path: string, init: RequestInit) => Promise<Response>;
}

/**
 * The longest a request that states no time waits for its whole answer, in
 * milliseconds: 2 minutes, within which falls the longest wait the API holds
 * a request, 55 seconds. Chosen, not measured.
 */
const TIMEOUT_MILLISECONDS = 120_000;

/**
 * The longest a request that carries a file waits, in milliseconds: the 10
 * minutes the API gives the body of a package to arrive, and the time of
 * every other request.
 */
const FILE_TIMEOUT_MILLISECONDS = 600_000 + TIMEOUT_MILLISECONDS;

/** The answer to an unanswered, aborted, or unreadable request. */
const UNANSWERED = { ok: false, status: 0, problem: undefined } as const;

/**
 * `body` as JSON. A text pasted from some programs holds half of a character,
 * or U+0000, for which U+FFFD stands, since the API takes no request that
 * holds either.
 */
function jsonOf(body: unknown): string {
  return JSON.stringify(body, (_name, value: unknown) =>
    typeof value === "string"
      ? value.toWellFormed().replaceAll("\0", "\ufffd")
      : value,
  );
}

/**
 * The answer to `method` on `path`, with what `options` gives, within the
 * time they state or else `longest`, in milliseconds, the value of a
 * successful one as `read` reads it from the response.
 */
async function send<Value>(
  method: string,
  path: string,
  {
    body,
    mediaType = "application/json",
    file,
    bearer,
    ifMatch,
    idempotencyKey,
    signal,
    fetch: ask = fetch,
    timeoutMilliseconds,
    headers: further = {},
  }: RequestOptions,
  longest: number,
  read: (response: Response) => Promise<Value>,
): Promise<Answer<Value>> {
  const headers = new Headers(further);
  if (file !== undefined) {
    headers.set("content-type", file.mediaType);
  } else if (body !== undefined) {
    headers.set("content-type", mediaType);
  }
  if (bearer !== undefined) {
    headers.set("authorization", `Bearer ${bearer}`);
  }
  if (ifMatch !== undefined) {
    headers.set("if-match", ifMatch);
  }
  if (idempotencyKey !== undefined) {
    headers.set("idempotency-key", idempotencyKey);
  }
  // A timer of the page, not AbortSignal.timeout, so that it is cleared with
  // the request and tests can advance it; and an event of the signal given,
  // not AbortSignal.any, which a browser the player serves may lack.
  const giveUp = new AbortController();
  const abort = () => {
    giveUp.abort();
  };
  const timer = setTimeout(abort, timeoutMilliseconds ?? longest);
  signal?.addEventListener("abort", abort);
  if (signal?.aborted) {
    abort();
  }
  try {
    const response = await ask(path, {
      method,
      headers,
      body: file?.content ?? (body === undefined ? null : jsonOf(body)),
      signal: giveUp.signal,
    });
    if (response.ok) {
      const tag = response.headers.get("etag");
      return {
        ok: true,
        value: await read(response),
        ...(tag === null ? {} : { tag }),
      };
    }
    const problem = response.headers
      .get("content-type")
      ?.startsWith("application/problem+json")
      ? ((await response.json()) as Problem)
      : undefined;
    return { ok: false, status: response.status, problem };
  } catch {
    // fetch rejects when no answer comes or the request is aborted, and
    // json() when the body is not JSON; each is an answer of status 0.
    return UNANSWERED;
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", abort);
  }
}

/**
 * The answer to `method` on `path`, a path of the API such as `/v1/me`,
 * with the body `options` gives. A successful answer's value is its JSON
 * body, or `undefined` when it has none, as 204 No Content has none.
 *
 * @example
 * ```ts
 * import { type Me, request } from "@provatia/platform-client";
 *
 * const answer = await request<Me>("GET", "/v1/me");
 * console.log(answer.ok ? answer.value.display_name : answer.status);
 * ```
 */
export function request<Value>(
  method: "GET" | "POST" | "PUT" | "PATCH" | "DELETE",
  path: string,
  options: RequestOptions = {},
): Promise<Answer<Value>> {
  return send(
    method,
    path,
    options,
    options.file === undefined
      ? TIMEOUT_MILLISECONDS
      : FILE_TIMEOUT_MILLISECONDS,
    async (response) =>
      (response.headers.has("content-type")
        ? await response.json()
        : undefined) as Value,
  );
}

/**
 * The answer to `method` on `path`, whose successful answer is a file, such
 * as a content package or the document of a content version.
 *
 * @example
 * ```ts
 * import { requestFile } from "@provatia/platform-client";
 *
 * const test = "tst_01m92px12yf8qvgv88322cfnjs";
 * const answer = await requestFile("POST", "/v1/exports", {
 *   body: { test, test_version: 1 },
 * });
 * console.log(answer.ok ? answer.value.size : answer.status);
 * ```
 */
export async function requestFile(
  method: "GET" | "POST",
  path: string,
  options: RequestOptions = {},
): Promise<Answer<Blob>> {
  let begun = 0;
  const answer = await send(
    method,
    path,
    options,
    FILE_TIMEOUT_MILLISECONDS,
    (response) => {
      begun = response.status;
      return response.blob();
    },
  );
  return !answer.ok && answer.status === 0
    ? { ...answer, status: begun }
    : answer;
}
