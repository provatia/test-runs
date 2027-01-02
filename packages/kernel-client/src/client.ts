import {
  REQUEST_TIMEOUT_MILLISECONDS,
  WAIT_MARGIN_MILLISECONDS,
} from "./request-times.js";
import { safeExamBrowserHeaders } from "./safe-exam-browser.js";
import { jsonText } from "./values.js";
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
 * The slowest upload that is waited for, 100 kbit/s, in bits per
 * millisecond: what each of 100 candidates has of the 10 Mbit/s they share. A
 * browser does not tell how much of a request it has sent, so an upload whose
 * connection hangs is given up only once its file could have arrived.
 */
const UPLOAD_BITS_PER_MILLISECOND = 100;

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
    // Not the kernel's, or cut short: the caller reports an unexpected
    // response.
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

/** A request to the kernel. */
interface KernelRequest {
  readonly method: "GET" | "POST";
  /** The path, with its query. */
  readonly path: string;
  readonly content?: Content;
  /**
   * What the operation answers with: a JSON document, or a candidate file in
   * the media type of its upload; JSON when omitted.
   */
  readonly answer?: "json" | "file";
  /**
   * How the browser uses its cache; `default` when omitted. With `no-store`,
   * Chromium and Firefox send a preflight before each request.
   */
  readonly cache?: "default" | "no-store";
  /**
   * How long the request waits for its answer to begin;
   * {@link REQUEST_TIMEOUT_MILLISECONDS} when omitted.
   */
  readonly timeoutMilliseconds?: number;
}

/** `value` as the JSON body of a request. */
function jsonContent(value: unknown): Content {
  return { type: "application/json", body: jsonText(value) };
}

/** {@link secondsOnWay} of each answer. */
const onWay = new WeakMap<object, number>();

/**
 * The most seconds that `answer`, a JSON document of a
 * {@link CandidateClient}, can have been on its way, by which the times it
 * reports are too great: those since its request was sent, without the wait
 * that elapsed. `Infinity` for any other object.
 */
export function secondsOnWay(answer: object): number {
  return onWay.get(answer) ?? Infinity;
}

/**
 * Sends one request and reads the kernel's answer, which must begin within
 * the time `request` gives it, and then go on arriving.
 */
async function exchange<T>(
  { baseUrl, candidateSessionToken, fetch: send = fetch }: Connection,
  {
    method,
    path,
    content,
    answer = "json",
    cache = "default",
    timeoutMilliseconds = REQUEST_TIMEOUT_MILLISECONDS,
  }: KernelRequest,
  { signal }: RequestOptions = {},
): Promise<T> {
  // A timer of the page, not AbortSignal.timeout, so that it is cleared
  // with the request and tests can advance it; and an event of the signal
  // given, not AbortSignal.any, which a browser the player serves may lack.
  const giveUp = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const giveUpAfter = (milliseconds: number) => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      giveUp.abort(
        new DOMException(
          `nothing of the kernel's answer arrived for ${milliseconds} ms`,
          "TimeoutError",
        ),
      );
    }, milliseconds);
  };
  giveUpAfter(timeoutMilliseconds);
  const sentAt = performance.now();
  const abort = () => giveUp.abort(signal?.reason);
  signal?.addEventListener("abort", abort);
  if (signal?.aborted) {
    abort();
  }
  try {
    const answered = await send(new URL(path, baseUrl), {
      method,
      cache,
      headers: {
        Authorization: `Bearer ${candidateSessionToken}`,
        ...(await safeExamBrowserHeaders()),
        ...(content === undefined ? {} : { "Content-Type": content.type }),
      },
      body: content?.body ?? null,
      signal: giveUp.signal,
    });
    const response = new Response(
      answered.body?.pipeThrough(
        new TransformStream<Uint8Array, Uint8Array>({
          transform(chunk, controller) {
            giveUpAfter(REQUEST_TIMEOUT_MILLISECONDS);
            controller.enqueue(chunk);
          },
        }),
      ),
      answered,
    );
    const contentType = response.headers
      .get("Content-Type")
      ?.split(";")[0]
      ?.trim();
    if (response.ok && answer === "file") {
      return (await response.blob()) as T;
    }
    const retryAfter = retryAfterSeconds(response.headers.get("Retry-After"));
    if (response.ok && contentType === "application/json") {
      const value = json(await response.text());
      if (value instanceof Object) {
        onWay.set(value, (performance.now() - sentAt) / 1000);
        return value as T;
      }
    } else if (
      contentType === "application/problem+json" &&
      !asksForLater(response.status)
    ) {
      const problem = kernelProblem(json(await response.text()));
      if (problem !== undefined) {
        throw new ProblemError(response.status, problem, retryAfter);
      }
    }
    throw new UnexpectedResponseError(response.status, contentType, retryAfter);
  } catch (error) {
    // Chromium ends an answer given up in its midst as a lost connection.
    giveUp.signal.throwIfAborted();
    throw error;
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", abort);
  }
}

/**
 * The candidate endpoints of the kernel API, for the attempt a candidate
 * session token is for. Every operation either resolves with the kernel's
 * answer or rejects: with {@link ProblemError} when the kernel answers with
 * its problem document, of a status other than 408, with
 * {@link UnexpectedResponseError} for any other answer, with a `DOMException`
 * named `TimeoutError` when nothing of the answer arrives for
 * {@link REQUEST_TIMEOUT_MILLISECONDS} (a waiting request: its wait and
 * {@link WAIT_MARGIN_MILLISECONDS}; an upload: also the time its file takes to
 * send), and otherwise with the error of `fetch`.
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

  /** The supports the attempt's PNP document names. */
  readonly supports: Supports;

  readonly #connection: Connection;

  private constructor(connection: Connection, session: CandidateSession) {
    this.#connection = connection;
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
    options?: RequestOptions,
  ): Promise<CandidateClient> {
    return new CandidateClient(
      connection,
      await exchange<CandidateSession>(
        connection,
        { method: "GET", path: "/v1/candidate-session" },
        options,
      ),
    );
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
   * for the file to be sent at 100 kbit/s.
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
    for (const name of ["name", "state"] as const) {
      const text = upload[name];
      if (text !== undefined) {
        query.set(name, text);
      }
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
   * Moves the candidate, and answers with the item moved to, presented, or
   * with the attempt, completed or awaiting a test part or a stage.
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
   * shown at its end, and the items the review policy, the attempt's own or
   * else its delivery's, and each item's session control let the candidate
   * review.
   */
  review(options?: RequestOptions): Promise<AttemptReview> {
    return this.#send({ method: "GET", path: "/review" }, options);
  }

  /**
   * The attempt's state and the candidate's position. With `wait`, the
   * kernel answers when the version differs from `wait.seen` or when the
   * wait elapses, whichever comes first.
   */
  async state(wait?: Wait, options?: RequestOptions): Promise<AttemptStatus> {
    if (wait === undefined) {
      return this.#send({ method: "GET", path: "/state" }, options);
    }
    const query = new URLSearchParams({
      seen: String(wait.seen),
      wait: String(wait.seconds),
    });
    const status = await this.#send<AttemptStatus>(
      {
        method: "GET",
        path: `/state?${query.toString()}`,
        // Chromium holds a request back while another for its address is open, so a
        // duplicated tab's would wait for the first tab's, and its token be replaced.
        cache: "no-store",
        timeoutMilliseconds: wait.seconds * 1000 + WAIT_MARGIN_MILLISECONDS,
      },
      options,
    );
    // The kernel reads the state as the wait elapses. When it did so for a
    // change is not known: an answer is on its way for less than a timeout.
    const taken = secondsOnWay(status);
    onWay.set(
      status,
      status.version === wait.seen && taken >= wait.seconds
        ? taken - wait.seconds
        : Math.min(taken, REQUEST_TIMEOUT_MILLISECONDS / 1000),
    );
    return status;
  }

  /** Sends `request`, whose path follows that of the attempt. */
  #send<T>(request: KernelRequest, options?: RequestOptions): Promise<T> {
    const attempt = `/v1/attempts/${encodeURIComponent(this.attempt)}`;
    return exchange<T>(
      this.#connection,
      { ...request, path: attempt + request.path },
      options,
    );
  }
}
