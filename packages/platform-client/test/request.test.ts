import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { request, requestFile } from "../src/request.ts";

/** The answer to a request that has none the page can use. */
const UNANSWERED = { ok: false, status: 0, problem: undefined };

const SECOND_MILLISECONDS = 1000;

const file = { content: new Blob(["a,b"]), mediaType: "text/csv" } as const;

/** A server that answers nothing until the request is aborted. */
function silent(_: string, init: RequestInit): Promise<Response> {
  return new Promise((_resolve, reject) => {
    init.signal?.addEventListener("abort", () => {
      reject(init.signal?.reason as Error);
    });
  });
}

const fetched = vi.fn<(path: string, init: RequestInit) => Promise<Response>>();

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("fetch", fetched);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  fetched.mockReset();
});

test("a JSON answer gives its value, and one without a body no value", async () => {
  fetched.mockResolvedValueOnce(Response.json({ roles: [] }));
  expect(await request("GET", "/v1/me")).toEqual({
    ok: true,
    value: { roles: [] },
  });
  fetched.mockResolvedValueOnce(new Response(null, { status: 204 }));
  expect(await request("DELETE", "/v1/session")).toEqual({
    ok: true,
    value: undefined,
  });
  expect(vi.getTimerCount()).toBe(0);
});

test("a request sends its body in the media type given, its token, its tag, and its key", async () => {
  fetched.mockImplementation(() => Promise.resolve(Response.json({})));
  await request("PATCH", "/v1/me", {
    body: { locale: "id" },
    mediaType: "application/merge-patch+json",
    bearer: "ent_1",
    ifMatch: '"tag-1"',
    idempotencyKey: "key-1",
  });
  await request("POST", "/v1/packages", { file });
  expect(
    fetched.mock.calls.map(([path, { method, headers, body }]) => [
      method,
      path,
      Object.fromEntries(new Headers(headers)),
      body,
    ]),
  ).toEqual([
    [
      "PATCH",
      "/v1/me",
      {
        authorization: "Bearer ent_1",
        "content-type": "application/merge-patch+json",
        "idempotency-key": "key-1",
        "if-match": '"tag-1"',
      },
      '{"locale":"id"}',
    ],
    ["POST", "/v1/packages", { "content-type": "text/csv" }, file.content],
  ]);
});

test("half of a character, and U+0000, are sent as the mark for one that is lost", async () => {
  fetched.mockResolvedValueOnce(Response.json({}));
  await request("POST", "/v1/passages", {
    body: { title: "Mars \ud83d", topics: ["\ud83d\ude80", "x\udc00", "\0y"] },
  });
  expect(fetched.mock.calls[0]?.[1].body).toBe(
    '{"title":"Mars \ufffd","topics":["\ud83d\ude80","x\ufffd","\ufffdy"]}',
  );
});

test("an answer gives the entity tag it carries", async () => {
  fetched.mockResolvedValueOnce(
    Response.json({ locale: "id" }, { headers: { etag: '"tag-2"' } }),
  );
  expect(await request("GET", "/v1/me")).toEqual({
    ok: true,
    value: { locale: "id" },
    tag: '"tag-2"',
  });
});

/** platform/api-conventions#Refusal reported by the client library */
test("a refusal gives its problem document, and one of another server its status alone", async () => {
  const problem = { status: 409, code: "attempt_open" };
  fetched.mockResolvedValueOnce(
    Response.json(problem, {
      status: 409,
      headers: { "content-type": "application/problem+json" },
    }),
  );
  expect(await request("POST", "/v1/entries")).toEqual({
    ok: false,
    status: 409,
    problem,
  });
  fetched.mockResolvedValueOnce(new Response("<html>", { status: 502 }));
  expect(await request("GET", "/v1/me")).toEqual({
    ok: false,
    status: 502,
    problem: undefined,
  });
});

test("an unreachable server, a body cut short, and an aborted request give no answer", async () => {
  fetched.mockRejectedValueOnce(new TypeError("Failed to fetch"));
  expect(await request("GET", "/v1/me")).toEqual(UNANSWERED);
  fetched.mockResolvedValueOnce(
    new Response('{"roles":', {
      headers: { "content-type": "application/json" },
    }),
  );
  expect(await request("GET", "/v1/me")).toEqual(UNANSWERED);
  fetched.mockImplementationOnce(silent);
  const left = new AbortController();
  const answer = request("GET", "/v1/me", { signal: left.signal });
  left.abort();
  expect(await answer).toEqual(UNANSWERED);
});

test("a file whose answer breaks off is told by the status of that answer", async () => {
  const broken = new ReadableStream({
    pull(controller) {
      controller.error(new TypeError("network error"));
    },
  });
  fetched.mockResolvedValueOnce(new Response(broken));
  expect(await requestFile("GET", "/v1/x")).toEqual({
    ok: false,
    status: 200,
    problem: undefined,
  });
  fetched.mockRejectedValueOnce(new TypeError("Failed to fetch"));
  expect(await requestFile("GET", "/v1/x")).toEqual(UNANSWERED);
});

test.each([
  ["a request", 120, () => request("GET", "/v1/me")],
  [
    "one its page can abort",
    120,
    () => request("GET", "/v1/me", { signal: new AbortController().signal }),
  ],
  [
    "one that states its time",
    30,
    () => request("GET", "/v1/entry", { timeoutMilliseconds: 30_000 }),
  ],
  ["one that sends a file", 720, () => request("POST", "/v1/x", { file })],
  ["one answered with a file", 720, () => requestFile("GET", "/v1/x")],
])("%s is given up after %i seconds", async (_, seconds, send) => {
  fetched.mockImplementationOnce(silent);
  const answered = vi.fn();
  const answer = send().then(answered);
  await vi.advanceTimersByTimeAsync(seconds * SECOND_MILLISECONDS - 1);
  expect(answered).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(answered).toHaveBeenCalledWith(UNANSWERED);
  await answer;
});
