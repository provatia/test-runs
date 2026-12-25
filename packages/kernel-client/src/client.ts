import {
  REQUEST_TIMEOUT_MILLISECONDS,
  WAIT_MARGIN_MILLISECONDS,
} from "./request-times.js";
import { safeExamBrowserHeaders } from "./safe-exam-browser.js";
import {
  asksForLater,
  kernelProblem,
  ProblemError,
  UnexpectedResponseError,
} from "./errors.js";
import type {
  AttemptId,
  AttemptReview,
  AttemptStatus,
  CandidateSession,
  FileId,
  ItemKey,
  ItemView,
  MoveCandidate,
  MoveOutcome,
  PlayMedia,
  ReturnFromBreak,
  SaveComment,
  SavedResponses,
  SaveResponses,
  SubmitItem,
  SubmittedItem,
  Supports,
  TakeBreak,
  UploadFile,
} from "./types.js";

/** Maximum wait the kernel allows a waiting request for the state. */
export const MAX_WAIT_SECONDS = 55;

/**
 * The size of the largest file, in bytes, the kernel accepts as a
 * candidate file: it refuses a larger upload with `body_too_large`.
 */
export const MAX_FILE_BYTES = 20_000_000;

/**
 * The length of the longest comment, in bytes of its UTF-8 encoding, the
 * kernel saves: it refuses a longer one with `invalid_request`.
 */
export const MAX_COMMENT_BYTES = 10_000;

/**
 * The longest state of a portable custom interaction the kernel keeps, in
 * bytes of UTF-8: it refuses a save carrying a longer one with
 * `invalid_request`, and keeps the responses and states recorded before.
 */
export const MAX_STATE_BYTES = 65_536;

/**
 * The media type of a file whose type the browser does not know, which
 * gives it as the empty text: arbitrary bytes, as RFC 2046 section 4.5.1
 * defines `application/octet-stream`. The kernel refuses an upload not
 * declared in a media type.
 */
export const UNKNOWN_MEDIA_TYPE = "application/octet-stream";

/**
 * The upload speed of the reference device of `specs/player/performance`,
 * 750 kbit/s, in bits per millisecond: an upload waits for its file to be
 * sent at that speed besides {@link REQUEST_TIMEOUT_MILLISECONDS}, 3.6
 * minutes more for a file of {@link MAX_FILE_BYTES}.
 */
const UPLOAD_BITS_PER_MILLISECOND = 750;

/**
 * How to reach the kernel as a candidate.
 */
export interface Connection {
  /**
   * The kernel's base URL, such as `https://kernel.example`. The API's paths,
   * which begin with `/v1`, are resolved against it, as are the
   * path-absolute asset URLs in item markup.
   */
  readonly baseUrl: string | URL;
  readonly candidateSessionToken: string;
  /** The function requests are sent with; the global `fetch` when omitted. */
  readonly fetch?: typeof fetch;
}

/**
 * Options of one request.
 */
export interface RequestOptions {
  /** A signal that aborts the request. */
  readonly signal?: AbortSignal;
}

/**
 * A wait for the attempt's state to change.
 */
export interface Wait {
  /** The version of the attempt's state last seen. */
  readonly seen: number;
  /** How long to wait, in seconds, up to {@link MAX_WAIT_SECONDS}. */
  readonly seconds: number;
}

/** The value `text` holds as JSON, or `undefined` when it is not JSON. */
function json(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    // Not JSON, so not a problem document of the kernel: the caller reports
    // an unexpected response.
    return undefined;
  }
}

/**
 * The seconds `value`, a `Retry-After`, asks to wait: a number of them, or
 * the time until a date by the device's clock (RFC 9110, section 10.2.3);
 * `undefined` for no such value.
 */
function retryAfterSeconds(value: string | null): number | undefined {
  if (value === null) {
    return undefined;
  }
  if (/^\d+$/.test(value)) {
    return Number(value);
  }
  const until = /^[A-Z][a-z]+,? /.test(value) ? Date.parse(value) : NaN;
  return Number.isNaN(until)
    ? undefined
    : Math.max(0, (until - Date.now()) / 1000);
}

/** The body of a request, and its media type. */
interface Content {
  readonly type: string;
  readonly body: BodyInit;
}

/**
 * What an operation answers with: a JSON document, or a candidate file in
 * the media type of its upload.
 */
type Answer = "json" | "file";

/** A request to an endpoint of the attempt. */
interface AttemptRequest {
  readonly method: "GET" | "POST";
  /** The path after the attempt's, with its query. */
  readonly path: string;
  readonly content?: Content;
  /** What the operation answers with; JSON when omitted. */
  readonly answer?: Answer;
  /**
   * How long the request waits for the complete answer;
   * {@link REQUEST_TIMEOUT_MILLISECONDS} when omitted.
   */
  readonly timeoutMilliseconds?: number;
}

/** `value` as the JSON body of a request. */
function jsonContent(value: unknown): Content {
  return { type: "application/json", body: JSON.stringify(value) };
}

/**
 * Sends one request and reads the kernel's answer, of the kind `answer`,
 * which must be complete within `timeoutMilliseconds`.
 */
async function exchange<T>(
  send: typeof fetch,
  url: URL,
  candidateSessionToken: string,
  init: RequestInit,
  answer: Answer,
  timeoutMilliseconds: number,
  options: RequestOptions,
): Promise<T> {
  const headers = new Headers(init.headers);
  headers.set("Authorization", `Bearer ${candidateSessionToken}`);
  for (const [name, value] of Object.entries(safeExamBrowserHeaders())) {
    headers.set(name, value);
  }
  // A timer of the page, not AbortSignal.timeout, so that it is cleared
  // with the request and tests can advance it; and an event of the signal
  // given, not AbortSignal.any, which a browser the player serves may lack.
  const giveUp = new AbortController();
  const timer = setTimeout(() => {
    giveUp.abort(
      new DOMException(
        `the kernel did not answer within ${timeoutMilliseconds} ms`,
        "TimeoutError",
      ),
    );
  }, timeoutMilliseconds);
  const abort = () => {
    giveUp.abort(options.signal?.reason);
  };
  options.signal?.addEventListener("abort", abort);
  if (options.signal?.aborted) {
    abort();
  }
  try {
    const response = await send(url, {
      ...init,
      headers,
      signal: giveUp.signal,
    });
    const contentType = response.headers
      .get("Content-Type")
      ?.split(";")[0]
      ?.trim();
    if (response.ok && answer === "file") {
      return (await response.blob()) as T;
    }
    if (response.ok && contentType === "application/json") {
      return (await response.json()) as T;
    }
    const retryAfter = retryAfterSeconds(response.headers.get("Retry-After"));
    if (
      contentType === "application/problem+json" &&
      !asksForLater(response.status)
    ) {
      const problem = kernelProblem(json(await response.text()));
      if (problem !== undefined) {
        throw new ProblemError(response.status, problem, retryAfter);
      }
    }
    throw new UnexpectedResponseError(response.status, contentType, retryAfter);
  } finally {
    clearTimeout(timer);
    options.signal?.removeEventListener("abort", abort);
  }
}

/**
 * The candidate endpoints of the kernel API, for the attempt a candidate
 * session token is for. Every operation either resolves with the kernel's
 * answer or rejects: with {@link ProblemError} when the kernel answers with
 * its problem document, with {@link UnexpectedResponseError} for any other
 * answer, with a `DOMException` named `TimeoutError` when the answer is not
 * complete within {@link REQUEST_TIMEOUT_MILLISECONDS} (a waiting request:
 * its wait and {@link WAIT_MARGIN_MILLISECONDS}; an upload: also the time
 * its file takes to send), and otherwise with the error of `fetch`.
 *
 * @example
 * ```ts
 * import {
 *   CandidateClient,
 *   type ResponseId,
 *   type SaveId,
 * } from "@provatia/kernel-client";
 *
 * const client = await CandidateClient.connect({
 *   baseUrl: "https://kernel.example",
 *   candidateSessionToken: "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>",
 * });
 * const view = await client.item();
 * await client.save(view.item, {
 *   save: "save-0001" as SaveId,
 *   revision: view.revision,
 *   responses: { ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } } },
 * });
 * ```
 */
export class CandidateClient {
  /** The attempt the candidate session token is for. */
  readonly attempt: AttemptId;

  /**
   * The attempt's PNP document, as XML text, whose element of each support
   * gives the support's parameters; `undefined` for an attempt started
   * without one.
   */
  readonly pnpDocument: string | undefined;

  /** The supports the attempt's PNP document names in its support sets. */
  readonly supports: Supports;

  readonly #baseUrl: URL;
  readonly #candidateSessionToken: string;
  readonly #fetch: typeof fetch;

  private constructor(
    connection: Connection,
    session: CandidateSession,
    send: typeof fetch,
  ) {
    this.#baseUrl = new URL(connection.baseUrl);
    this.#candidateSessionToken = connection.candidateSessionToken;
    this.#fetch = send;
    this.attempt = session.attempt;
    this.pnpDocument = session.pnp_document;
    this.supports = session.supports;
  }

  /**
   * A client for the attempt `connection.candidateSessionToken` is for,
   * which it learns from the kernel.
   */
  static async connect(
    connection: Connection,
    options: RequestOptions = {},
  ): Promise<CandidateClient> {
    // The global fetch is called as a function of its own: browsers refuse
    // it when it is called as a method of another object.
    const send =
      connection.fetch ??
      ((input: RequestInfo | URL, init?: RequestInit) => fetch(input, init));
    const session = await exchange<CandidateSession>(
      send,
      new URL("/v1/candidate-session", connection.baseUrl),
      connection.candidateSessionToken,
      { method: "GET" },
      "json",
      REQUEST_TIMEOUT_MILLISECONDS,
      options,
    );
    return new CandidateClient(connection, session, send);
  }

  /**
   * The item the candidate is at. Retrieving an item presents it: its
   * session begins the first time.
   */
  item(options?: RequestOptions): Promise<ItemView> {
    return this.#send({ method: "GET", path: "/item" }, options);
  }

  /**
   * Saves responses to the presented item `item`.
   */
  save(
    item: ItemKey,
    save: SaveResponses,
    options?: RequestOptions,
  ): Promise<SavedResponses> {
    return this.#send(
      {
        method: "POST",
        path: `/items/${encodeURIComponent(item)}/responses`,
        content: jsonContent(save),
      },
      options,
    );
  }

  /**
   * Records `file` as the response `upload.response` of an upload or
   * drawing interaction of the presented item `item`, sent in the media
   * type `file.type` gives, or as {@link UNKNOWN_MEDIA_TYPE} where it gives
   * none. Besides {@link REQUEST_TIMEOUT_MILLISECONDS}, the request waits
   * for the file to be sent at the 750 kbit/s upload of the reference device
   * of `specs/player/performance`.
   */
  upload(
    item: ItemKey,
    upload: UploadFile,
    file: Blob,
    options?: RequestOptions,
  ): Promise<SavedResponses> {
    const query = new URLSearchParams({
      response: upload.response,
      save: upload.save,
      revision: String(upload.revision),
    });
    if (upload.name !== undefined) {
      query.set("name", upload.name);
    }
    return this.#send(
      {
        method: "POST",
        path: `/items/${encodeURIComponent(item)}/files?${query.toString()}`,
        content: {
          type: file.type === "" ? UNKNOWN_MEDIA_TYPE : file.type,
          body: file,
        },
        timeoutMilliseconds:
          REQUEST_TIMEOUT_MILLISECONDS +
          (file.size * 8) / UPLOAD_BITS_PER_MILLISECOND,
      },
      options,
    );
  }

  /**
   * The candidate file `file` of the attempt, in the media type of its
   * upload.
   */
  file(file: FileId, options?: RequestOptions): Promise<Blob> {
    return this.#send(
      {
        method: "GET",
        path: `/files/${encodeURIComponent(file)}`,
        answer: "file",
      },
      options,
    );
  }

  /**
   * Counts a play of the media of the media interaction bound to the
   * response `play.response` of the presented item `item`. The kernel
   * counts the plays in that response, which a save cannot set, and
   * refuses a play beyond the interaction's `max-plays`.
   */
  play(
    item: ItemKey,
    play: PlayMedia,
    options?: RequestOptions,
  ): Promise<SavedResponses> {
    return this.#send(
      {
        method: "POST",
        path: `/items/${encodeURIComponent(item)}/plays`,
        content: jsonContent(play),
      },
      options,
    );
  }

  /**
   * Saves the candidate's comment on the presented item `item`, in place of
   * any saved before.
   */
  comment(
    item: ItemKey,
    comment: SaveComment,
    options?: RequestOptions,
  ): Promise<SavedResponses> {
    return this.#send(
      {
        method: "POST",
        path: `/items/${encodeURIComponent(item)}/comment`,
        content: jsonContent(comment),
      },
      options,
    );
  }

  /**
   * Moves the candidate, and answers with the item moved to, presented, or,
   * for a move out of the last test part, the attempt, completed.
   */
  move(move: MoveCandidate, options?: RequestOptions): Promise<MoveOutcome> {
    return this.#send(
      { method: "POST", path: "/moves", content: jsonContent(move) },
      options,
    );
  }

  /**
   * Submits the presented item `item`. The answer presents the item with
   * the feedback its outcomes make visible, and carries the test feedback
   * shown during the test.
   */
  submit(
    item: ItemKey,
    submission: SubmitItem,
    options?: RequestOptions,
  ): Promise<SubmittedItem> {
    return this.#send(
      {
        method: "POST",
        path: `/items/${encodeURIComponent(item)}/submission`,
        content: jsonContent(submission),
      },
      options,
    );
  }

  /**
   * Suspends the attempt for a break, where the candidate is granted them,
   * and answers with the attempt on the break.
   */
  takeBreak(
    request: TakeBreak,
    options?: RequestOptions,
  ): Promise<AttemptStatus> {
    return this.#send(
      { method: "POST", path: "/break", content: jsonContent(request) },
      options,
    );
  }

  /**
   * Resumes the attempt from a break, and answers with the attempt.
   */
  returnFromBreak(
    request: ReturnFromBreak,
    options?: RequestOptions,
  ): Promise<AttemptStatus> {
    return this.#send(
      { method: "POST", path: "/return", content: jsonContent(request) },
      options,
    );
  }

  /**
   * Ends the attempt.
   */
  end(options?: RequestOptions): Promise<AttemptStatus> {
    return this.#send({ method: "POST", path: "/end" }, options);
  }

  /**
   * What the candidate may see of the completed attempt: the test feedback
   * shown at its end, and the items the delivery's review policy and each
   * item's session control let the candidate review.
   */
  review(options?: RequestOptions): Promise<AttemptReview> {
    return this.#send({ method: "GET", path: "/review" }, options);
  }

  /**
   * The attempt's state and the candidate's position. With `wait`, the
   * kernel answers when the version differs from `wait.seen` or when the
   * wait elapses, whichever comes first.
   */
  state(wait?: Wait, options?: RequestOptions): Promise<AttemptStatus> {
    if (wait === undefined) {
      return this.#send({ method: "GET", path: "/state" }, options);
    }
    const query = new URLSearchParams({
      seen: String(wait.seen),
      wait: String(wait.seconds),
    });
    return this.#send(
      {
        method: "GET",
        path: `/state?${query.toString()}`,
        timeoutMilliseconds: wait.seconds * 1000 + WAIT_MARGIN_MILLISECONDS,
      },
      options,
    );
  }

  #send<T>(request: AttemptRequest, options: RequestOptions = {}): Promise<T> {
    const url = new URL(
      `/v1/attempts/${encodeURIComponent(this.attempt)}${request.path}`,
      this.#baseUrl,
    );
    const { content } = request;
    const init: RequestInit =
      content === undefined
        ? { method: request.method }
        : {
            method: request.method,
            headers: { "Content-Type": content.type },
            body: content.body,
          };
    return exchange<T>(
      this.#fetch,
      url,
      this.#candidateSessionToken,
      init,
      request.answer ?? "json",
      request.timeoutMilliseconds ?? REQUEST_TIMEOUT_MILLISECONDS,
      options,
    );
  }
}
