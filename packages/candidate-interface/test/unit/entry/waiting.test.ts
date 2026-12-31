/** What a candidate is shown while they wait to be let in. */
import type { CandidateEntry } from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import { aboutTime } from "../../../src/entry/accepted-code/told.ts";
import { follow } from "../../../src/entry/api.ts";
import { ATTEMPT_STRINGS } from "../../../src/locales/attempt.ts";
import {
  ADMITTED,
  CHECKING,
  entered,
  later,
  ok,
  REFUSED,
  refused,
  REPLACED,
  settle,
  startOf,
  swallowRequests,
  tab,
  useFlowTimers,
  WAITING,
} from "./support.ts";

useFlowTimers();

/** platform/candidate-interface#Admitted while waiting */
test("a candidate who waits is shown the start page once admitted, and no attempt is started", async () => {
  const { flow, views, endpoints, token } = tab();
  endpoints.enter.mockResolvedValueOnce(entered(WAITING));
  // The first waiting request ends without a change.
  endpoints.follow
    .mockResolvedValueOnce(ok(WAITING))
    .mockResolvedValueOnce(ok(ADMITTED));
  void flow.enter("7K3M-9QX2-T4HW");
  await vi.advanceTimersByTimeAsync(1000);
  expect(views).toEqual([
    CHECKING,
    { page: "waiting", entry: WAITING, isOffline: false },
    startOf(ADMITTED),
  ]);
  expect(endpoints.start).not.toHaveBeenCalled();
  expect(endpoints.attemptAccess).not.toHaveBeenCalled();
  expect(token()).toBe("ent_secret");
  // The start page follows the entry, as the waiting page does.
  expect(endpoints.follow.mock.calls.at(-1)?.[1]).toBe(ADMITTED);
});

/** platform/candidate-interface#Test described after the start page */
test("a start page asks for what the kernel has not told yet, says so, and shows it as it comes", async () => {
  const { flow, views, endpoints } = tab("ent_secret");
  const untold = { ...ADMITTED, test_described: false };
  const costs = { wrong_answer: "points", no_answer: "nothing" } as const;
  const told = { ...ADMITTED, penalty: { ...costs, sections: [] } };
  endpoints.follow
    .mockResolvedValueOnce(ok(untold))
    .mockResolvedValueOnce(ok(told));
  void flow.start();
  await settle();
  expect(endpoints.follow.mock.calls.map(([, seen]) => seen)).toEqual([
    undefined,
    untold,
    told,
  ]);
  expect(views).toEqual([startOf(untold), startOf(told)]);
  const sentence = ATTEMPT_STRINGS.en.markingAwaited;
  expect(aboutTime(untold, "en")).toContain(sentence);
  expect(aboutTime(told, "en")).not.toContain(sentence);
});

/** platform/candidate-interface#Room and hours changed while the candidate waits */
test("a page before the attempt shows what its entry reads since, and keeps what stands", async () => {
  const { flow, views, endpoints } = tab("ent_secret");
  const moved = {
    ...ADMITTED,
    room: "Bandung 2",
    closes_at: "2027-01-11T11:00:00Z",
  };
  endpoints.follow
    .mockResolvedValueOnce(ok(ADMITTED))
    .mockResolvedValueOnce(ok(ADMITTED))
    .mockResolvedValueOnce(ok(moved));
  void flow.start();
  await vi.advanceTimersByTimeAsync(1000);
  expect(views).toEqual([startOf(ADMITTED), startOf(moved)]);
});

/** platform/candidate-interface#Platform that comes back to a full room */
test("two candidates whose waiting requests fail together ask again apart, each after pauses that double up to 30 seconds and start again after an answer", async () => {
  /** The times at which the page of a candidate who draws `draw` asks. */
  const askedBy = async (draw: number) => {
    const { flow, endpoints } = tab("ent_secret");
    const times: number[] = [];
    const began = Date.now();
    endpoints.follow.mockResolvedValueOnce(ok(WAITING));
    vi.spyOn(Math, "random").mockReturnValue(draw);
    endpoints.follow.mockImplementation(() => {
      times.push(Date.now() - began);
      return Promise.resolve(times.length === 8 ? ok(WAITING) : refused(503));
    });
    void flow.start();
    await vi.advanceTimersByTimeAsync(100_000);
    flow.stop();
    return times.slice(0, 10);
  };
  expect(await askedBy(0)).toEqual([
    0, 1000, 3000, 7000, 15_000, 31_000, 61_000, 91_000, 92_000, 93_000,
  ]);
  expect(await askedBy(0.5)).toEqual([
    0, 750, 2250, 5250, 11_250, 23_250, 45_750, 68_250, 69_000, 69_750,
  ]);
});

test("a candidate who waits is told of no connection from the second request without an answer until one is answered", async () => {
  const { flow, views, endpoints } = tab("ent_secret");
  // The longest pauses there are: 1, 2, and 4 seconds, and 1 after an answer.
  vi.spyOn(Math, "random").mockReturnValue(0);
  endpoints.follow
    .mockResolvedValueOnce(ok(WAITING))
    .mockResolvedValueOnce(refused(0))
    .mockResolvedValueOnce(refused(0))
    .mockResolvedValueOnce(refused(0))
    .mockResolvedValueOnce(ok(WAITING));
  const told = () =>
    views.map((view) => view.page === "waiting" && view.isOffline);
  void flow.start();
  await settle();
  // The first request without an answer is sent again, and not told.
  expect(endpoints.follow).toHaveBeenCalledTimes(2);
  expect(told()).toEqual([false]);
  await vi.advanceTimersByTimeAsync(8_000);
  expect(told()).toEqual([false, true, false]);
  // A request after one without an answer asks for no wait.
  expect(endpoints.follow.mock.calls.map(([, seen]) => seen?.state)).toEqual([
    undefined,
    "waiting",
    undefined,
    undefined,
    undefined,
    "waiting",
  ]);
});

/** platform/candidate-interface#Connection that swallows requests */
test("a candidate who waits is told of no connection within 100 seconds of one that takes each request and answers none", async () => {
  const { flow, views, endpoints } = tab("ent_secret");
  endpoints.follow
    .mockResolvedValueOnce(ok(WAITING))
    .mockImplementation(follow);
  const sent = swallowRequests();
  void flow.start();
  // The platform holds the first for up to 55 seconds.
  await vi.advanceTimersByTimeAsync(55_000);
  expect(sent).toEqual(["/v1/entry?seen=waiting&described=true&wait=55"]);
  await vi.advanceTimersByTimeAsync(45_000);
  expect(sent.slice(1, 2)).toEqual(["/v1/entry"]);
  expect(views.at(-1)).toEqual({
    page: "waiting",
    entry: WAITING,
    isOffline: true,
  });
});

/** platform/candidate-interface#Page hidden while its candidate waits */
test("a hidden page whose waiting request is not answered, or answered without a change, asks again once it is shown", async () => {
  for (const answer of [refused(0), ok(WAITING)]) {
    const { flow, endpoints, schedule } = tab();
    endpoints.enter.mockResolvedValueOnce(entered(WAITING));
    endpoints.follow.mockResolvedValueOnce(answer);
    schedule.mockReturnValue(() => undefined);
    void flow.enter("7K3M-9QX2-T4HW");
    await vi.advanceTimersByTimeAsync(600_000);
    expect(endpoints.follow).toHaveBeenCalledTimes(1);
    schedule.mock.lastCall?.[1]();
    await settle();
    expect(endpoints.follow).toHaveBeenCalledTimes(2);
  }
});

/** platform/candidate-interface#Admitted while the phone was locked */
test("a page shown again while its request waits asks anew at once, and shows Start to a candidate admitted meanwhile", async () => {
  const { flow, endpoints, schedule, page, views } = tab("ent_secret");
  endpoints.follow
    .mockResolvedValueOnce(ok(WAITING))
    .mockImplementationOnce(
      (_token, _seen, signal) =>
        new Promise((resolve) => {
          signal.addEventListener("abort", () => resolve(refused(0)));
        }),
    )
    .mockResolvedValueOnce(ok(ADMITTED));
  void flow.start();
  await settle();
  expect(page()).toBe("waiting");
  const shown = views.length;

  schedule.mock.lastCall?.[1]();
  await settle();
  expect(page()).toBe("start");
  // Nothing was said of a connection.
  expect(views.slice(shown)).toHaveLength(1);
  flow.stop();
});

test("a candidate who waits is told that they were refused, that admission ended, or that they wait elsewhere, and is asked for the code again 12 hours on", async () => {
  const ends = [
    [ok({ ...REFUSED, admission_closed: true }), "admissionOver"],
    [ok(REFUSED), "refused"],
    [ok(REPLACED), "waitingElsewhere"],
    [refused(401, "unauthenticated"), "entry"],
  ] as const;
  for (const [answer, page] of ends) {
    const held = tab();
    held.endpoints.enter.mockResolvedValueOnce(entered(WAITING));
    held.endpoints.follow.mockResolvedValueOnce(answer);
    await held.flow.enter("7K3M-9QX2-T4HW");
    expect(held.page()).toBe(page);
    expect(held.token()).toBeUndefined();
  }
});

test("a candidate who waits as the attempt that goes on in another browser is completed is told that the examination is over, and by what they learn their result", async () => {
  const held = tab();
  held.endpoints.enter.mockResolvedValueOnce(
    entered({ ...WAITING, attempt_open: true }),
  );
  held.endpoints.follow.mockResolvedValueOnce(
    ok({ ...REFUSED, ended: "completed", safe_exam_browser: true }),
  );
  await held.flow.enter("7K3M-9QX2-T4HW");
  expect(held.views.at(-1)).toEqual({
    page: "end",
    end: "over",
    allSaved: false,
    entry: { ...REFUSED, ended: "completed", safe_exam_browser: true },
  });
  expect(held.token()).toBeUndefined();
});

test("a flow that is stopped aborts its request and shows nothing more", async () => {
  // An answer already on its way comes as it is, any other as none.
  for (const answer of [ok(WAITING), refused(0)]) {
    const { flow, views, endpoints } = tab("ent_secret");
    const read = later<CandidateEntry>();
    endpoints.follow.mockReturnValueOnce(read.answer);
    const started = flow.start();
    flow.stop();
    expect(endpoints.follow.mock.lastCall?.[2]?.aborted).toBe(true);
    read.give(answer);
    await started;
    expect(views).toEqual([]);
  }
});
