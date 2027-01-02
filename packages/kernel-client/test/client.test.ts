import { jsonResponse } from "@provatia/kernel-testing/responses";
import { afterEach, expect, test, vi } from "vitest";

import {
  CandidateClient,
  type ItemKey,
  MAX_WAIT_SECONDS,
  ProblemError,
  REQUEST_TIMEOUT_MILLISECONDS,
  type ResponseId,
  type SaveId,
  secondsOnWay,
  UnexpectedResponseError,
  WAIT_MARGIN_MILLISECONDS,
} from "../src/index.ts";

const ATTEMPT = "att_06hzp1s9q4d4m8qz7v3d5r8tvw";

/** The candidate session token the stand-in accepts. */
const CANDIDATE_SESSION_TOKEN = `ten_06hzp1s2bq4m9c7xk3d5r8tvwa_${"a".repeat(64)}`;

/**
 * A client whose requests after the candidate session's are answered by
 * `respond`, which is given each request's signal.
 */
function connect(
  respond: (signal: AbortSignal) => Promise<Response>,
): Promise<CandidateClient> {
  return CandidateClient.connect({
    baseUrl: "https://kernel.example",
    candidateSessionToken: CANDIDATE_SESSION_TOKEN,
    fetch: (input, init) => {
      const url = new URL(input instanceof Request ? input.url : input);
      if (url.pathname === "/v1/candidate-session") {
        return Promise.resolve(
          jsonResponse({ attempt: ATTEMPT }, 200, "application/json"),
        );
      }
      if (init?.signal == null) {
        throw new TypeError("every request carries a signal");
      }
      return respond(init.signal);
    },
  });
}

/**
 * A request whose answer, JSON, arrives as `parts`, one each 20 seconds, and
 * then ends, unless it `stalls`; aborting the request ends it with the error
 * that Chromium gives.
 */
function arriving(
  parts: readonly string[],
  { stalls }: { readonly stalls: boolean },
): (signal: AbortSignal) => Promise<Response> {
  return (signal) => {
    const bytes = new TextEncoder();
    const body = new ReadableStream<Uint8Array>({
      start: (answer) => {
        signal.addEventListener("abort", () => {
          answer.error(new TypeError("Failed to fetch"));
        });
        parts.forEach((part, index) => {
          setTimeout(
            () => answer.enqueue(bytes.encode(part)),
            (index + 1) * 20_000,
          );
        });
        if (!stalls) {
          setTimeout(() => answer.close(), parts.length * 20_000);
        }
      },
    });
    return Promise.resolve(
      new Response(body, { headers: { "Content-Type": "application/json" } }),
    );
  };
}

/** A request the kernel never answers: it settles only when aborted. */
function unanswered(signal: AbortSignal): Promise<Response> {
  return new Promise((_, reject) => {
    signal.addEventListener("abort", () => reject(signal.reason as Error));
  });
}

afterEach(() => {
  vi.useRealTimers();
});

test("a request the kernel does not answer is rejected once its timeout elapses", async () => {
  const client = await connect(unanswered);
  vi.useFakeTimers();
  const item = client.item();
  const rejected = expect(item).rejects.toMatchObject({ name: "TimeoutError" });
  await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MILLISECONDS);
  await rejected;
});

test("a waiting request is given its wait and a margin before it times out", async () => {
  const client = await connect(unanswered);
  vi.useFakeTimers();
  let settled = false;
  const waited = client
    .state({ seen: 1, seconds: MAX_WAIT_SECONDS })
    .finally(() => {
      settled = true;
    });
  const rejected = expect(waited).rejects.toMatchObject({
    name: "TimeoutError",
  });
  await vi.advanceTimersByTimeAsync(
    MAX_WAIT_SECONDS * 1000 + WAIT_MARGIN_MILLISECONDS - 1,
  );
  expect(settled).toBe(false);
  await vi.advanceTimersByTimeAsync(1);
  await rejected;
});

test.each([
  ["whose wait elapsed", 3, 57, 2],
  ["of a change that came soon", 4, 6, 6],
  ["of a change that came late", 4, 57, 30],
])(
  "the answer %s counts as on its way for no longer than it can have been",
  async (_, version, seconds, onWay) => {
    const client = await connect(
      () =>
        new Promise((resolve) => {
          setTimeout(
            () => resolve(jsonResponse({ version }, 200, "application/json")),
            seconds * 1000,
          );
        }),
    );
    vi.useFakeTimers();
    const status = client.state({ seen: 3, seconds: MAX_WAIT_SECONDS });
    await vi.advanceTimersByTimeAsync(seconds * 1000);
    expect(secondsOnWay(await status)).toBe(onWay);
  },
);

/** player/attempt-controller#Answer over a slow network */
test("an answer whose bytes keep coming is waited for, however long it takes, and counts as on its way for so long", async () => {
  const client = await connect(
    arriving(['{"item":', '"I1",', '"revision":', "0}"], { stalls: false }),
  );
  vi.useFakeTimers();
  const item = client.item();
  await vi.advanceTimersByTimeAsync(80_000);
  await expect(item).resolves.toEqual({ item: "I1", revision: 0 });
  expect(secondsOnWay(await item)).toBe(80);
  expect(secondsOnWay({ ...(await item) })).toBe(Infinity);
});

test("an answer that stops coming is given up a timeout after its last byte", async () => {
  const client = await connect(arriving(['{"item":'], { stalls: true }));
  vi.useFakeTimers();
  let settled = false;
  const item = client.item().finally(() => {
    settled = true;
  });
  const rejected = expect(item).rejects.toMatchObject({ name: "TimeoutError" });
  await vi.advanceTimersByTimeAsync(20_000 + REQUEST_TIMEOUT_MILLISECONDS - 1);
  expect(settled).toBe(false);
  await vi.advanceTimersByTimeAsync(1);
  await rejected;
});

/** player/attempt-controller#Upload over a shared network */
test("an upload is given the time its file takes to send at 100 kbit/s before it times out", async () => {
  const client = await connect(unanswered);
  vi.useFakeTimers();
  let settled = false;
  // 5 MB are 40,000 kbit, which take 400 seconds at 100 kbit/s.
  const uploaded = client
    .upload(
      "I1" as ItemKey,
      {
        response: "RESPONSE" as ResponseId,
        save: "upload-0001" as SaveId,
        revision: 0,
      },
      new Blob([new Uint8Array(5_000_000)], { type: "image/jpeg" }),
    )
    .finally(() => {
      settled = true;
    });
  const rejected = expect(uploaded).rejects.toMatchObject({
    name: "TimeoutError",
  });
  await vi.advanceTimersByTimeAsync(400_000 + REQUEST_TIMEOUT_MILLISECONDS - 1);
  expect(settled).toBe(false);
  await vi.advanceTimersByTimeAsync(1);
  await rejected;
});

test("a file without a media type is uploaded as application/octet-stream", async () => {
  let sent: string | null | undefined;
  const client = await CandidateClient.connect({
    baseUrl: "https://kernel.example",
    candidateSessionToken: CANDIDATE_SESSION_TOKEN,
    fetch: (input, init) => {
      const url = new URL(input instanceof Request ? input.url : input);
      if (url.pathname === "/v1/candidate-session") {
        return Promise.resolve(
          jsonResponse({ attempt: ATTEMPT }, 200, "application/json"),
        );
      }
      sent = new Headers(init?.headers).get("Content-Type");
      return Promise.resolve(
        jsonResponse({ revision: 1, responses: {} }, 200, "application/json"),
      );
    },
  });
  await client.upload(
    "I1" as ItemKey,
    {
      response: "RESPONSE" as ResponseId,
      save: "upload-0001" as SaveId,
      revision: 0,
    },
    new Blob(["%PDF-1.7\n"]),
  );
  expect(sent).toBe("application/octet-stream");
});

test.each([
  { when: "before its answer", respond: unanswered },
  {
    when: "in the midst of its answer",
    respond: arriving(['{"item":'], { stalls: true }),
  },
])(
  "a request the caller aborts $when is rejected as aborted",
  async ({ respond }) => {
    const client = await connect(respond);
    vi.useFakeTimers();
    const leaving = new AbortController();
    const item = client.item({ signal: leaving.signal });
    const rejected = expect(item).rejects.toMatchObject({ name: "AbortError" });
    await vi.advanceTimersByTimeAsync(20_000);
    leaving.abort();
    await rejected;
  },
);

test("a problem document without a status carries the response's", async () => {
  const client = await connect(() =>
    Promise.resolve(
      jsonResponse(
        { code: "item_not_open", detail: "the time limit has elapsed" },
        409,
        "application/problem+json",
      ),
    ),
  );
  const error: unknown = await client.item().catch((error: unknown) => error);
  expect(error).toBeInstanceOf(ProblemError);
  expect(error).toMatchObject({
    status: 409,
    problem: { code: "item_not_open" },
  });
});

test("the kernel's 503 carries the seconds its Retry-After asks to wait", async () => {
  const client = await connect(() =>
    Promise.resolve(
      new Response(
        JSON.stringify({
          code: "temporarily_unavailable",
          detail: "the database was unavailable",
        }),
        {
          status: 503,
          headers: {
            "Content-Type": "application/problem+json",
            "Retry-After": "1",
          },
        },
      ),
    ),
  );
  const error: unknown = await client.item().catch((error: unknown) => error);
  expect(error).toBeInstanceOf(ProblemError);
  expect(error).toMatchObject({ status: 503, retryAfterSeconds: 1 });
});

test("a problem document whose code a later release of the kernel added is the kernel's refusal", async () => {
  const client = await connect(() =>
    Promise.resolve(
      jsonResponse(
        { code: "item_retired", detail: "the item is retired" },
        409,
        "application/problem+json",
      ),
    ),
  );
  await expect(client.item()).rejects.toBeInstanceOf(ProblemError);
});

test("a problem document without a code, as an intermediary sends, is an unexpected response", async () => {
  const client = await connect(() =>
    Promise.resolve(
      jsonResponse(
        { type: "about:blank", title: "Bad Gateway", status: 502 },
        502,
        "application/problem+json",
      ),
    ),
  );
  const error: unknown = await client.item().catch((error: unknown) => error);
  expect(error).toBeInstanceOf(UnexpectedResponseError);
  expect(error).toMatchObject({
    status: 502,
    contentType: "application/problem+json",
  });
});

test.each([
  ["cut short", "application/json", '{"item":'],
  ["that is empty", "application/json", ""],
  ["with no document", "application/json", "null"],
  ["with a page, as of a captive portal", "text/html", "<html></html>"],
])(
  "a success %s is an unexpected response, and the same request may be answered later",
  async (_, type, body) => {
    const client = await connect(() =>
      Promise.resolve(
        new Response(body, { headers: { "Content-Type": type } }),
      ),
    );
    const error: unknown = await client.item().catch((error: unknown) => error);
    expect(error).toBeInstanceOf(UnexpectedResponseError);
    expect(error).toMatchObject({ status: 200, isTemporary: true });
  },
);

test("a problem document that asks for the request later is an unexpected response, also with a code", async () => {
  const client = await connect(() =>
    Promise.resolve(
      jsonResponse(
        { code: "rate_limited", detail: "too many requests" },
        429,
        "application/problem+json",
      ),
    ),
  );
  const error: unknown = await client.item().catch((error: unknown) => error);
  expect(error).toBeInstanceOf(UnexpectedResponseError);
  expect(error).toMatchObject({ status: 429, isTemporary: true });
});

test.each([
  ["120", 120],
  ["0", 0],
  ["Wed, 16 Dec 2026 12:01:30 GMT", 90],
  ["Wed, 16 Dec 2026 11:00:00 GMT", 0],
  ["soon", undefined],
  ["-5", undefined],
  [undefined, undefined],
])(
  "an unexpected response with Retry-After %s asks to wait %s seconds",
  async (retryAfter, seconds) => {
    const client = await connect(() =>
      Promise.resolve(
        new Response("<html></html>", {
          status: 429,
          headers: {
            "Content-Type": "text/html",
            ...(retryAfter === undefined ? {} : { "Retry-After": retryAfter }),
          },
        }),
      ),
    );
    vi.useFakeTimers({
      now: new Date("2026-12-16T12:00:00Z"),
      toFake: ["Date"],
    });
    const error: unknown = await client.item().catch((error: unknown) => error);
    expect(error).toBeInstanceOf(UnexpectedResponseError);
    expect((error as UnexpectedResponseError).retryAfterSeconds).toBe(seconds);
  },
);
