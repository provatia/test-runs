import { ProblemError } from "@provatia/kernel-client";
import { afterEach, expect, test, vi } from "vitest";

import { isAnswer, RepeatedRequests } from "../src/repeated-requests.ts";
import { pauses } from "./retries.ts";

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

/** The requests of a controller that stays open. */
function requests(): RepeatedRequests {
  return new RepeatedRequests(new AbortController().signal, () => undefined);
}

/** A request that gets no answer `failures` times, and then `sent`. */
function failing<T>(failures: number, sent: () => T): () => Promise<T> {
  let left = failures;
  return () =>
    left-- > 0
      ? Promise.reject(new TypeError("Failed to fetch"))
      : Promise.resolve(sent());
}

test("a problem the kernel answers with is no answer to the request when the kernel failed", () => {
  const problem = (status: number) =>
    new ProblemError(status, {
      type: "about:blank",
      title: "Problem",
      status,
      code: "internal_error",
      detail: "the kernel failed",
    });
  expect(isAnswer(problem(500))).toBe(false);
  expect(isAnswer(problem(503))).toBe(false);
  expect(isAnswer(problem(409))).toBe(true);
});

/** player/attempt-controller#Players that failed together */
test("two players whose requests failed together each draw their own pause, and send again apart", async () => {
  vi.useFakeTimers();
  const draws = [0.1, 0.6];
  vi.spyOn(Math, "random").mockImplementation(() => draws.shift() ?? 0);
  const sent: string[] = [];
  const sending = Promise.all(
    ["first", "second"].map((player) =>
      requests().send(
        failing(1, () => sent.push(player)),
        () => false,
      ),
    ),
  );
  await vi.advanceTimersByTimeAsync(700);
  expect(sent).toEqual(["second"]);
  await vi.advanceTimersByTimeAsync(250);
  await sending;
  expect(sent).toEqual(["second", "first"]);
});

/** player/attempt-controller#Connection back */
test("the first request answered after the connection was lost sends the others again at once", async () => {
  vi.useFakeTimers();
  vi.spyOn(Math, "random").mockReturnValue(0);
  const all = requests();
  const sent: string[] = [];
  const never = () => false;
  const late = all.send(
    failing(3, () => sent.push("late")),
    never,
  );
  // Sent after 0, 1, and 3 seconds, and next after 7.
  await vi.advanceTimersByTimeAsync(3000);
  await all.send(() => Promise.resolve(sent.push("first")), never);
  await late;
  expect(sent).toEqual(["first", "late"]);
});

test("no pause takes more than half the time left, nor, for that, less than a second", async () => {
  vi.useFakeTimers();
  vi.spyOn(Math, "random").mockReturnValue(0);
  const end = Date.now() + 31_000;
  const all = new RepeatedRequests(
    new AbortController().signal,
    () => undefined,
    () => (end - Date.now()) / 1000,
  );
  const times: number[] = [];
  const sending = all.send(
    () => {
      times.push(Date.now());
      return times.length <= 9
        ? Promise.reject(new TypeError("Failed to fetch"))
        : Promise.resolve();
    },
    () => false,
  );
  await vi.runAllTimersAsync();
  await sending;
  expect(pauses(times)).toEqual([
    1000, 2000, 4000, 8000, 8000, 4000, 2000, 1000, 1000,
  ]);
});

test("each pause is drawn from above half its ceiling up to the ceiling", async () => {
  vi.useFakeTimers();
  const draws = [0, 0.5, 0.75, 0.25, 0, 0.5, 0.75];
  vi.spyOn(Math, "random").mockImplementation(() => draws.shift() ?? 0);
  const times: number[] = [];
  const sending = requests().send(
    () => {
      times.push(Date.now());
      return times.length <= 7
        ? Promise.reject(new TypeError("Failed to fetch"))
        : Promise.resolve();
    },
    () => false,
  );
  await vi.runAllTimersAsync();
  await sending;
  expect(pauses(times)).toEqual([
    1000, 1500, 2500, 7000, 16_000, 22_500, 18_750,
  ]);
});
