/** How an attempt ends, and the result it may show at once. */
import type { CandidateEntry } from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import {
  ACCESS,
  AT_COMPLETION,
  CANCELLING,
  CLOSED,
  COMPLETED,
  ENDED,
  endOf,
  later,
  OFFERED,
  ok,
  refused,
  REFUSED,
  RELEASED,
  RESULT,
  RESULTS,
  settle,
  tab,
  taking,
  TAKING,
  useFlowTimers,
} from "./support.ts";

useFlowTimers();

/**
 * platform/candidate-interface#Attempt ended at the examination's end
 * platform/candidate-interface#Time up while the page slept
 */
test("each way an attempt ends has its page, with what the player says of the answers, what the candidate will read, and the time only where the candidate ended it, and the tab forgets the entry", async () => {
  const ends = [
    ["ended", "ended"],
    ["time_limit_elapsed", "timeElapsed"],
    ["delivery_ended", "over"],
    ["terminated", "terminated"],
  ] as const;
  for (const [change, end] of ends) {
    for (const allSaved of [true, false]) {
      const held = await taking();
      void held.flow.complete(change, allSaved);
      await settle();
      expect(held.views.at(-1)).toEqual({
        page: "end",
        end,
        allSaved,
        entry: TAKING,
        endedAt: change === "ended" ? new Date().toISOString() : undefined,
      });
      expect(held.token()).toBeUndefined();
    }
  }
});

/** platform/candidate-interface#Attempt terminated by the close */
test("a terminated attempt is said to be over once the assessment platform says that the close completed it", async () => {
  const held = await taking();
  const close = later<CandidateEntry>();
  held.endpoints.follow.mockReturnValueOnce(close.answer);
  const completed = held.flow.complete("terminated", true);
  await settle();
  expect(endOf(held)).toEqual(["terminated", true]);
  expect(held.endpoints.follow).toHaveBeenLastCalledWith(
    "ent_secret",
    "admitted",
    expect.any(AbortSignal),
  );
  close.give(ok({ ...CLOSED, attempt_end: "delivery_ended" }));
  await completed;
  expect(endOf(held)).toEqual(["over", true]);
});

/** platform/candidate-interface#Close told before the end of the attempt */
test("a page asks on until an answer says how its attempt ended, also past a close and past a wait that elapsed", async () => {
  for (const read of [TAKING, AT_COMPLETION]) {
    const held = tab("ent_secret");
    held.endpoints.follow
      .mockResolvedValueOnce(ok(read))
      .mockResolvedValueOnce(ok(read))
      .mockResolvedValueOnce(ok({ ...read, examination_state: "closed" }))
      .mockResolvedValueOnce(
        ok({
          ...read,
          state: "completed",
          attempt_open: false,
          examination_state: "closed",
          attempt_end: "delivery_ended",
        }),
      );
    held.endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
    await held.flow.start();

    void held.flow.complete("terminated", true);
    await vi.advanceTimersByTimeAsync(3000);

    expect(endOf(held)).toEqual(["over", true]);
    expect(held.endpoints.follow).toHaveBeenCalledTimes(4);
  }
});

/** platform/candidate-interface#Attempt terminated shortly before the close */
test("an attempt that staff terminated shortly before the close stays ended for its candidate", async () => {
  const held = await taking();
  held.endpoints.follow.mockResolvedValueOnce(
    ok({ ...CLOSED, attempt_end: "terminated" }),
  );
  await held.flow.complete("terminated", true);
  expect(endOf(held)).toEqual(["terminated", true]);
});

test("an attempt that a move of its entry completed is said to be over, as its entry token says", async () => {
  const held = await taking();
  held.endpoints.follow.mockResolvedValueOnce(
    ok({ ...REFUSED, ended: "completed", attempt_end: "delivery_ended" }),
  );
  await held.flow.complete("terminated", true);
  expect(endOf(held)).toEqual(["over", true]);
});

test("an attempt whose end the assessment platform did not learn keeps the end that the kernel told", async () => {
  const held = await taking();
  held.endpoints.follow.mockResolvedValueOnce(ok(COMPLETED));
  await held.flow.complete("terminated", true);
  expect(endOf(held)).toEqual(["terminated", true]);
});

/** platform/candidate-interface#Time up while the page slept */
test("a page that slept says how the attempt ended meanwhile, and promises nothing of the last answers", async () => {
  const ends = [
    ["ended", "ended"],
    ["time_limit_elapsed", "timeElapsed"],
    ["terminated", "terminated"],
    ["delivery_ended", "over"],
    [undefined, "over"],
  ] as const;
  for (const [attemptEnd, end] of ends) {
    const told = attemptEnd === undefined ? {} : { attempt_end: attemptEnd };
    for (const read of [
      { ...COMPLETED, ...told },
      { ...CLOSED, ...told },
      { ...REFUSED, ended: "completed", ...told } as const,
    ]) {
      const held = await taking();
      held.endpoints.attemptAccess.mockResolvedValueOnce(
        refused(409, "entry_not_admitted"),
      );
      held.endpoints.follow.mockResolvedValueOnce(ok(read));
      void held.flow.retake();
      await vi.advanceTimersByTimeAsync(1000);
      expect(endOf(held)).toEqual([end, false]);
      expect(held.token()).toBeUndefined();
    }
  }
});

/**
 * platform/candidate-interface#Score at the end
 * platform/candidate-interface#Attempt ended by the candidate
 */
test("an attempt whose result is released as it ends shows the result on the end page once released, and keeps the entry token only for its review", async () => {
  const held = tab("ent_secret");
  held.endpoints.follow
    .mockResolvedValueOnce(ok(AT_COMPLETION))
    .mockResolvedValueOnce(
      ok({
        ...AT_COMPLETION,
        state: "completed",
        attempt_open: false,
        results_readable: true,
      }),
    );
  held.endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  await held.flow.start();

  await held.flow.complete("ended", true);

  expect(held.views.slice(-2)).toEqual([
    { ...ENDED, result: "awaited" },
    { ...ENDED, endedAt: RESULT.completed_at, result: RELEASED },
  ]);
  expect(held.endpoints.follow).toHaveBeenLastCalledWith(
    "ent_secret",
    "admitted",
    expect.anything(),
  );
  expect(held.token()).toBeUndefined();
  held.endpoints.reviewAccess.mockResolvedValueOnce(ok(ACCESS));
  await held.flow.review("att_1");
  expect(held.views.at(-1)).toEqual({ page: "review", access: ACCESS });
});

test("an attempt whose result is not released as it ends says how the result is learnt later", async () => {
  const held = tab("ent_secret");
  held.endpoints.follow
    .mockResolvedValueOnce(ok(AT_COMPLETION))
    .mockResolvedValueOnce(
      ok({ ...AT_COMPLETION, state: "completed", attempt_open: false }),
    );
  held.endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  await held.flow.start();

  await held.flow.complete("ended", true);

  expect(held.views.at(-1)).toEqual(ENDED);
  expect(held.endpoints.results).not.toHaveBeenCalled();
  expect(held.token()).toBeUndefined();
});

test("an attempt whose result would be released as it ends, and that the close terminated, is said to be over", async () => {
  const held = tab("ent_secret");
  held.endpoints.follow
    .mockResolvedValueOnce(ok(AT_COMPLETION))
    .mockResolvedValueOnce(
      ok({
        ...AT_COMPLETION,
        state: "completed",
        attempt_open: false,
        attempt_end: "delivery_ended",
      }),
    );
  held.endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  await held.flow.start();

  await held.flow.complete("terminated", true);

  expect(endOf(held)).toEqual(["over", true]);
});

/**
 * A tab whose candidate ended an attempt of an examination whose results
 * are released `released`, and is offered its result to keep or cancel.
 */
async function offered(released: CandidateEntry["results_released"]) {
  const held = tab("ent_secret");
  const taking = { ...CANCELLING, results_released: released };
  held.endpoints.follow.mockResolvedValueOnce(ok(taking)).mockResolvedValueOnce(
    ok({
      ...taking,
      state: "completed",
      attempt_open: false,
      result_choice: "open",
    }),
  );
  held.endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  held.endpoints.choice.mockResolvedValueOnce(ok(RESULT));
  await held.flow.start();
  await held.flow.complete("ended", true);
  return held;
}

/** platform/candidate-interface#Result that is not answered for */
test("a result to choose, or released, that is not answered for keeps the entry token and says so, and is there once asked for again", async () => {
  const completed = { state: "completed", attempt_open: false } as const;
  const cases = [
    [{ ...CANCELLING, ...completed, result_choice: "open" }, "choice", "end"],
    [
      { ...AT_COMPLETION, ...completed, results_readable: true },
      "results",
      "result",
    ],
  ] as const;
  const answers = [
    [refused(503), "unanswered"],
    [refused(0), "unanswered"],
    [refused(403, "organization_suspended"), "serviceSuspended"],
  ] as const;
  for (const [entry, endpoint, shown] of cases) {
    for (const [answer, told] of answers) {
      const held = tab("ent_secret");
      const { attemptAccess, choice, follow, results } = held.endpoints;
      follow
        .mockResolvedValueOnce(
          ok({ ...entry, state: "admitted", attempt_open: true }),
        )
        .mockResolvedValue(ok(entry));
      attemptAccess.mockResolvedValueOnce(ok(ACCESS));
      await held.flow.start();
      held.endpoints[endpoint].mockResolvedValueOnce(answer);
      await held.flow.complete("ended", true);
      expect(held.page()).toBe(told);
      expect(held.token()).toBe("ent_secret");

      choice.mockResolvedValueOnce(ok(RESULT));
      results.mockResolvedValueOnce(ok(RESULTS));
      await held.flow.retry();
      expect(held.page()).toBe(shown);
    }
  }
});

/** platform/candidate-interface#Result cancelled */
test("a result cancelled at the end leaves the page with its outcomes, and the tab forgets the entry", async () => {
  const held = await offered("at_completion");
  expect(held.views.slice(-2)).toEqual([
    { ...ENDED, result: "awaited" },
    OFFERED,
  ]);
  expect(held.token()).toBe("ent_secret");

  held.endpoints.choose.mockResolvedValueOnce(
    ok({ attempt: "att_1", choice: "cancelled" }),
  );
  await held.flow.choose("cancelled");

  expect(held.endpoints.choose).toHaveBeenCalledWith(
    "ent_secret",
    ["att_1", "cancelled"],
    expect.anything(),
  );
  expect(held.views.at(-1)).toEqual({ ...ENDED, chosen: "cancelled" });
  expect(held.endpoints.results).not.toHaveBeenCalled();
  expect(held.token()).toBeUndefined();
});

/** platform/results-release#Result kept */
test("a result kept at the end is shown released where results are released at completion, and said to be kept otherwise", async () => {
  const released = await offered("at_completion");
  released.endpoints.choose.mockResolvedValueOnce(
    ok({ attempt: "att_1", choice: "kept" }),
  );
  released.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  await released.flow.choose("kept");
  expect(released.views.at(-1)).toEqual({
    ...ENDED,
    chosen: "kept",
    result: RELEASED,
  });

  const later = await offered("by_staff");
  later.endpoints.choose.mockResolvedValueOnce(
    ok({ attempt: "att_1", choice: "kept" }),
  );
  await later.flow.choose("kept");
  expect(later.views.at(-1)).toEqual({ ...ENDED, chosen: "kept" });
  expect(later.endpoints.results).not.toHaveBeenCalled();
});

test("a choice that is not answered says so and keeps the entry token, so that the page loaded again offers the result again", async () => {
  const held = await offered("by_staff");
  held.endpoints.choose.mockResolvedValueOnce(refused(0));
  await held.flow.choose("kept");
  expect(held.views.slice(-2)).toEqual([
    { ...ENDED, result: "awaited" },
    { page: "unanswered" },
  ]);
  expect(held.token()).toBe("ent_secret");
});

test("a choice whose answer was lost is said to be made once the page is loaded again", async () => {
  const held = await offered("by_staff");
  held.endpoints.choose.mockResolvedValueOnce(refused(0));
  await held.flow.choose("kept");
  held.endpoints.follow.mockResolvedValueOnce(
    ok({
      ...CANCELLING,
      state: "completed",
      attempt_open: false,
      result_choice: "kept",
    }),
  );
  await held.flow.retry();
  expect(held.views.at(-1)).toMatchObject({ page: "end", chosen: "kept" });
  expect(endOf(held)).toEqual([undefined, false]);
});
