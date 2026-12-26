/**
 * The candidate endpoints of the assessment platform, on the page's own
 * origin, each with the entry token when the candidate holds one, and
 * aborted by `signal`.
 */
import {
  REQUEST_TIMEOUT_MILLISECONDS,
  safeExamBrowserHeaders,
  WAIT_MARGIN_MILLISECONDS,
} from "@provatia/kernel-client";
import {
  type Answer,
  type AttemptAccess,
  type CandidateEntry,
  type CandidateReport,
  type CandidateResult,
  type CandidateResults,
  type Choice,
  type ChosenResult,
  type EndedEntryToken,
  type Entered,
  request as platformRequest,
  type ReportDocumentRequest,
  requestFile,
  type RequestOptions,
} from "@provatia/platform-client";

/** The longest wait the assessment platform holds a request. */
const WAIT_SECONDS = 55;

/**
 * A candidate's request with `options`: it carries what Safe Exam Browser's
 * JavaScript API gives the page, in an examination taken in the browser, and
 * is waited for as long as the player waits for the kernel, since the same
 * candidate sits before both.
 */
function ofCandidate(options: RequestOptions): RequestOptions {
  return {
    timeoutMilliseconds: REQUEST_TIMEOUT_MILLISECONDS,
    ...options,
    headers: safeExamBrowserHeaders(),
  };
}

/** The answer of the assessment platform to `method` on `path`. */
function request<Value>(
  method: "GET" | "POST",
  path: string,
  options: RequestOptions,
): Promise<Answer<Value>> {
  return platformRequest(method, path, ofCandidate(options));
}

/** Enters with `accessCode`. */
export function enter(
  accessCode: string,
  signal: AbortSignal,
): Promise<Answer<Entered>> {
  return request("POST", "/v1/entry", {
    body: { access_code: accessCode },
    signal,
  });
}

/**
 * The entry of `entryToken`, once its state differs from `seen`, or after
 * the longest wait the assessment platform holds a request; or how the
 * entry token ended.
 */
export function follow(
  entryToken: string,
  seen: CandidateEntry["state"] | undefined,
  signal: AbortSignal,
): Promise<Answer<CandidateEntry | EndedEntryToken>> {
  if (seen === undefined) {
    return request("GET", "/v1/entry", { bearer: entryToken, signal });
  }
  const wait = String(WAIT_SECONDS);
  return request("GET", `/v1/entry?seen=${seen}&wait=${wait}`, {
    bearer: entryToken,
    signal,
    timeoutMilliseconds: WAIT_SECONDS * 1000 + WAIT_MARGIN_MILLISECONDS,
  });
}

/**
 * Starts the attempt of the admitted entry, with the start code `startCode`
 * where the examination asks for one, or takes the one open, with a
 * candidate session token of it.
 */
export function start(
  entryToken: string,
  signal: AbortSignal,
  startCode?: string,
): Promise<Answer<AttemptAccess>> {
  return request("POST", "/v1/entry/attempts", {
    bearer: entryToken,
    signal,
    ...(startCode === undefined ? {} : { body: { start_code: startCode } }),
  });
}

/** A candidate session token of the open attempt of the admitted entry. */
export function attemptAccess(
  entryToken: string,
  signal: AbortSignal,
): Promise<Answer<AttemptAccess>> {
  return request("POST", "/v1/entry/candidate-session-tokens", {
    bearer: entryToken,
    signal,
  });
}

/** A candidate session token that reviews the attempt `attempt`. */
export function reviewAccess(
  entryToken: string,
  attempt: string,
  signal: AbortSignal,
): Promise<Answer<AttemptAccess>> {
  return request(
    "POST",
    `/v1/entry/attempts/${attempt}/candidate-session-tokens`,
    { bearer: entryToken, signal },
  );
}

/** The results of the entry, once they are released. */
export function results(
  entryToken: string,
  signal: AbortSignal,
): Promise<Answer<CandidateResults>> {
  return request("GET", "/v1/entry/results", { bearer: entryToken, signal });
}

/** The score report numbered `number`, issued for the entry. */
export function report(
  entryToken: string,
  number: string,
  signal: AbortSignal,
): Promise<Answer<CandidateReport>> {
  return request("GET", `/v1/entry/reports/${number}`, {
    bearer: entryToken,
    signal,
  });
}

/** The PDF document of the score report numbered `number`, as `printed` asks. */
export function reportDocument(
  entryToken: string,
  number: string,
  printed: ReportDocumentRequest,
  signal: AbortSignal,
): Promise<Answer<Blob>> {
  return requestFile(
    "POST",
    `/v1/entry/reports/${number}/document`,
    ofCandidate({ bearer: entryToken, body: printed, signal }),
  );
}

/** The result of the entry's last attempt, while its candidate may cancel it. */
export function choice(
  entryToken: string,
  signal: AbortSignal,
): Promise<Answer<CandidateResult>> {
  return request("GET", "/v1/entry/choice", { bearer: entryToken, signal });
}

/** Keeps or cancels, as `chosen` says, the result of the attempt `attempt`. */
export function choose(
  entryToken: string,
  [attempt, chosen]: readonly [string, Choice],
  signal: AbortSignal,
): Promise<Answer<ChosenResult>> {
  return request("POST", `/v1/entry/attempts/${attempt}/choice`, {
    bearer: entryToken,
    body: { choice: chosen },
    signal,
  });
}
