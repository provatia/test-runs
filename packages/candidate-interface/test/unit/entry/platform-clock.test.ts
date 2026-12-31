import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { askTime } from "../../../src/entry/accepted-code/ask-time.ts";
import { follow } from "../../../src/entry/api.ts";
import { platformNow } from "../../../src/entry/platform-clock.ts";

beforeEach(() => {
  vi.useFakeTimers({ now: new Date("2027-01-11T11:00:00Z") });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

/** platform/candidate-interface#Device whose clock is wrong */
test("the platform's time is that of its last answer that states one, also of a refusal, and goes on from it", async () => {
  const answered = (status: number, headers: Record<string, string>) => {
    vi.stubGlobal("fetch", () =>
      Promise.resolve(new Response("", { status, headers })),
    );
    return follow("ent_secret", undefined, new AbortController().signal);
  };
  await answered(200, { date: "Mon, 11 Jan 2027 08:00:00 GMT" });
  vi.advanceTimersByTime(5_000);
  await answered(200, {});
  expect(new Date(platformNow())).toEqual(new Date("2027-01-11T08:00:05Z"));
  await answered(409, { date: "Mon, 11 Jan 2027 12:00:00 GMT" });
  expect(new Date(platformNow())).toEqual(new Date("2027-01-11T12:00:00Z"));
});

/** platform/candidate-interface#Clock set right before a turn */
test("the platform's time alone is asked for with the head of the page, which no cache answers", async () => {
  const fetching = vi.fn<typeof fetch>(() =>
    Promise.resolve(
      new Response(null, {
        headers: { date: "Mon, 11 Jan 2027 09:00:00 GMT" },
      }),
    ),
  );
  vi.stubGlobal("fetch", fetching);
  vi.stubGlobal("location", { pathname: "/ujian" });
  expect(await askTime()).toBe(true);
  expect(new Date(platformNow())).toEqual(new Date("2027-01-11T09:00:00Z"));
  expect(fetching.mock.calls).toEqual([
    ["/ujian", expect.objectContaining({ method: "HEAD", cache: "no-store" })],
  ]);
  fetching.mockRejectedValueOnce(new TypeError("Failed to fetch"));
  expect(await askTime()).toBe(false);
});
