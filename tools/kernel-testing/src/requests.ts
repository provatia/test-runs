/** Requests to a kernel's API, as the tools that prepare tests make them. */

/**
 * Timeout of a request, until the kernel's complete answer, which allows
 * for importing a content package of 300 items.
 */
const REQUEST_TIMEOUT_MILLISECONDS = 60_000;

/**
 * The longest `Retry-After` a request waits for before it is sent again: the
 * 10 seconds the kernel asks of a request that waits for its turn at content.
 */
const MAX_RETRY_AFTER_SECONDS = 10;

/**
 * A request's body: a content package, a QTI document as XML text, or a
 * value sent as JSON.
 */
export type RequestBody =
  Uint8Array<ArrayBuffer> | string | Readonly<Record<string, unknown>>;

/**
 * The problem details of RFC 9457 in the body `text`, or undefined for a
 * body that holds none, such as a proxy's answer.
 */
function problemDetails(
  text: string,
): Readonly<Record<string, unknown>> | undefined {
  try {
    const parsed: unknown = JSON.parse(text);
    return typeof parsed === "object" && parsed !== null
      ? (parsed as Record<string, unknown>)
      : undefined;
  } catch {
    // The error's message keeps the body as it came.
    return undefined;
  }
}

/**
 * The kernel's refusal of a request: its status, and the problem details
 * it answered with, whose `code` the API guide lists.
 */
export class KernelRequestError extends Error {
  override readonly name = "KernelRequestError";
  readonly status: number;
  readonly problem: Readonly<Record<string, unknown>> | undefined;
  /** The seconds its `Retry-After` asks to wait, 0 where it gives none. */
  readonly retryAfterSeconds: number;

  constructor(
    request: string,
    status: number,
    body: string,
    retryAfterSeconds = 0,
  ) {
    super(`${request} was answered with status ${String(status)}: ${body}`);
    this.status = status;
    this.problem = problemDetails(body);
    this.retryAfterSeconds = retryAfterSeconds;
  }

  /** The problem's `code`, such as `invalid_request`. */
  get code(): unknown {
    return this.problem?.["code"];
  }
}

/** The methods of the requests the tools make. */
export type KernelMethod = "GET" | "POST" | "PATCH";

/**
 * The media type the kernel reads `body` as, sent with `method`: a value
 * sent with `PATCH` is a JSON merge patch.
 */
function contentType(body: RequestBody, method: KernelMethod): string {
  if (body instanceof Uint8Array) {
    return "application/zip";
  }
  if (typeof body === "string") {
    return "application/xml";
  }
  return method === "PATCH"
    ? "application/merge-patch+json"
    : "application/json";
}

/** Resolves once `seconds` have passed, or rejects as `signal` aborts. */
function pause(seconds: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(resolve, seconds * 1000);
    signal?.addEventListener(
      "abort",
      () => {
        clearTimeout(timer);
        reject(signal.reason as Error);
      },
      { once: true },
    );
  });
}

/** Sends a request as {@link sendToKernel} does, once. */
async function sendOnce(
  baseUrl: string,
  bearerToken: string,
  method: KernelMethod,
  path: string,
  body?: RequestBody,
  signal?: AbortSignal,
): Promise<Record<string, unknown>> {
  const headers = new Headers({ Authorization: `Bearer ${bearerToken}` });
  if (body !== undefined) {
    headers.set("Content-Type", contentType(body, method));
  }
  const url = new URL(path, baseUrl);
  const response = await fetch(url, {
    method,
    headers,
    body:
      body === undefined
        ? null
        : body instanceof Uint8Array || typeof body === "string"
          ? body
          : JSON.stringify(body),
    signal: AbortSignal.any([
      AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS),
      ...(signal === undefined ? [] : [signal]),
    ]),
  });
  const text = await response.text();
  if (!response.ok) {
    throw new KernelRequestError(
      `${method} ${url.href}`,
      response.status,
      text,
      Number(response.headers.get("Retry-After") ?? 0) || 0,
    );
  }
  return JSON.parse(text) as Record<string, unknown>;
}

/**
 * Sends a request with `bearerToken`, an API credential or a candidate
 * session token, to the kernel at `baseUrl`, and returns its JSON answer;
 * throws a {@link KernelRequestError} when the kernel refuses it, and the
 * abort of `signal` once it aborts. A request the kernel cannot take for
 * now, answering 503, is sent again once after its `Retry-After`, at most
 * {@link MAX_RETRY_AFTER_SECONDS}, as a busy kernel asks.
 */
export async function sendToKernel(
  baseUrl: string,
  bearerToken: string,
  method: KernelMethod,
  path: string,
  body?: RequestBody,
  signal?: AbortSignal,
): Promise<Record<string, unknown>> {
  try {
    return await sendOnce(baseUrl, bearerToken, method, path, body, signal);
  } catch (error) {
    if (!(error instanceof KernelRequestError) || error.status !== 503) {
      throw error;
    }
    await pause(
      Math.min(error.retryAfterSeconds, MAX_RETRY_AFTER_SECONDS),
      signal,
    );
    return sendOnce(baseUrl, bearerToken, method, path, body, signal);
  }
}
