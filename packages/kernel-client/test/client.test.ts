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

/** A request the kernel never answers: it settles only when aborted. */
function unanswered(signal: AbortSignal): Promise<Response> {
  return new Promise((_, reject) => {
    signal.addEventListener("abort", () => {
      reject(signal.reason as Error);
    });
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

test("an upload is given the time its file takes to send at 750 kbit/s before it times out", async () => {
  const client = await connect(unanswered);
  vi.useFakeTimers();
  let settled = false;
  // 93,750 bytes are 750,000 bits, which take 1 second at 750 kbit/s.
  const uploaded = client
    .upload(
      "I1" as ItemKey,
      {
        response: "RESPONSE" as ResponseId,
        save: "upload-0001" as SaveId,
        revision: 0,
      },
      new Blob([new Uint8Array(93_750)], { type: "application/octet-stream" }),
    )
    .finally(() => {
      settled = true;
    });
  const rejected = expect(uploaded).rejects.toMatchObject({
    name: "TimeoutError",
  });
  await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MILLISECONDS + 999);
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

test("a request the caller aborts is rejected as aborted", async () => {
  const client = await connect(unanswered);
  const leaving = new AbortController();
  const item = client.item({ signal: leaving.signal });
  leaving.abort();
  await expect(item).rejects.toMatchObject({ name: "AbortError" });
});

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
          detail: "the database did not answer in time",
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
