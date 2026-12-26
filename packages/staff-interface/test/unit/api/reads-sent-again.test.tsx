/** Reads the assessment platform has no room for now. */
import type { ReactNode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { request } from "../../../src/api/api.ts";
import { useLoaded } from "../../../src/api/loading.ts";
import { ReadInPlace } from "../../../src/api/reads.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { answerRequests, drawn, showScreen } from "../../support.tsx";

/** What is read of `/v1/things`. */
function Things(): ReactNode {
  const { value, refusal, retry } = useLoaded<string>("/v1/things");
  return (
    <>
      <output>{value}</output>
      <ReadInPlace
        isAwaited={value === undefined && refusal === undefined}
        refusal={refusal}
        onRetry={retry}
      />
    </>
  );
}

/** The refusal of a request that has waited for its turn in vain. */
function noTurn(): Response {
  return Response.json(
    { status: 503, code: "temporarily_unavailable", detail: "busy" },
    {
      status: 503,
      headers: {
        "Content-Type": "application/problem+json",
        "Retry-After": "10",
      },
    },
  );
}

/** Resolves with `noTurn()` as the platform does, after 10 seconds. */
function noTurnInTime(): Promise<Response> {
  return new Promise((resolve) => {
    setTimeout(() => resolve(noTurn()), 10_000);
  });
}

/** Lets `seconds` pass, and what each brings be read and drawn. */
async function pass(seconds: number): Promise<void> {
  for (let passed = 0; passed < seconds; passed += 1) {
    await vi.advanceTimersByTimeAsync(1000);
    await drawn();
  }
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
});

afterEach(() => {
  vi.useRealTimers();
});

/** platform/staff-interface/loading#Results while others are read */
test("a read refused until later is sent again then, and is said to load meanwhile", async () => {
  let isBusy = true;
  const asked = answerRequests(() => (isBusy ? noTurn() : "read"));
  const { host } = showScreen(<Things />);
  await drawn();
  await pass(9);
  expect(asked()).toHaveLength(1);
  expect(host.textContent).toBe(ENGLISH.fetching);

  isBusy = false;
  await pass(1);
  await expect.poll(() => host.textContent).toBe("read");
  expect(asked()).toHaveLength(2);
});

/** platform/staff-interface/loading#Results refused for long */
test("a read refused for 30 seconds is said to have failed, with the button that tries again", async () => {
  const asked = answerRequests(noTurnInTime);
  const { host } = showScreen(<Things />);
  await drawn();
  await pass(29);
  expect(host.textContent).toBe(ENGLISH.fetching);

  await pass(1);
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.temporarily_unavailable);
  expect(host.textContent).toContain(ENGLISH.retry);
  expect(asked()).toHaveLength(2);
});

/** platform/staff-interface/loading#Results refused for long */
test("a read of a screen that is left, and a change, are not sent again", async () => {
  const asked = answerRequests(noTurn);
  const left = new AbortController();
  const read = request("GET", "/v1/things", { signal: left.signal });
  await drawn();
  await pass(1);
  left.abort();
  expect((await read).ok).toBe(false);

  expect((await request("POST", "/v1/things", { body: {} })).ok).toBe(false);
  await pass(60);
  expect(asked()).toHaveLength(2);
});
