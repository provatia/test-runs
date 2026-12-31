import { ProblemError, UnexpectedResponseError } from "@provatia/kernel-client";
import { afterEach, expect, test, vi } from "vitest";

import { isRefusal, RepeatedRequests } from "../src/repeated-requests.ts";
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

test("a problem document is the kernel's refusal of the request unless the kernel failed", () => {
  const problem = (status: number) =>
    new ProblemError(status, {
      type: "about:blank",
      title: "Problem",
      status,
      code: "internal_error",
      detail: "the kernel failed",
    });
  expect([409, 500, 503].map((status) => isRefusal(problem(status)))).toEqual([
    true,
    false,
    false,
  ]);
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
    {
      secondsLeft: Infinity,
      get untilNextZero() {
        return (end - Date.now()) / 1000;
      },
    },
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

test("once a time is up by the page's clock, no pause but for the time that an answer asks for takes more than 16 seconds, nor more than half the next time left", async () => {
  vi.useFakeTimers();
  vi.spyOn(Math, "random").mockReturnValue(0);
  const nextEnd = Date.now() + 90_000;
  const all = new RepeatedRequests(
    new AbortController().signal,
    () => undefined,
    {
      secondsLeft: 0,
      get untilNextZero() {
        const left = (nextEnd - Date.now()) / 1000;
        return left > 0 ? left : Infinity;
      },
    },
  );
  const times: number[] = [];
  const busy = new UnexpectedResponseError(503, "text/html", 40);
  const sending = all.send(
    () => {
      times.push(Date.now());
      return times.length <= 14
        ? Promise.reject(
            times.length <= 13 ? new TypeError("Failed to fetch") : busy,
          )
        : Promise.resolve();
    },
    () => false,
  );
  await vi.runAllTimersAsync();
  await sending;
  expect(pauses(times)).toEqual([
    1000, 2000, 4000, 8000, 16_000, 16_000, 16_000, 13_500, 6750, 3375, 1687,
    1000, 1000, 56_000,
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
