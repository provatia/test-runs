/** How an attempt ends, and the result it may show at once. */
import type {
  Answer,
  CandidateEntry,
  CandidateResult,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { platformNow } from "../../../src/entry/platform-clock.ts";
import {
  ACCESS,
  AT_COMPLETION,
  CANCELLING,
  CLOSED,
  COMPLETED,
  ENDED,
  endOf,
  later,
  MOVED_TO,
  OFFERED,
  ok,
  refused,
  REFUSED,
  RELEASED,
  RESULT,
  RESULTS,
  settle,
  taking,
  TAKING,
  useFlowTimers,
} from "./support.ts";

vi.mock("../../../src/entry/platform-clock.ts", { spy: true });

useFlowTimers();

/**
 * platform/candidate-interface#Test that its CAT engine ends
 * platform/candidate-interface#CAT engine that failed to the end
 * platform/candidate-interface#Attempt ended at the examination's end
 * platform/candidate-interface#Time up while the page slept
 */
test("each way an attempt ends has its page, with what the player says of the answers, what the candidate will read, and the time only where the candidate ended it, and the tab forgets the entry", async () => {
  const ends = [
    ["ended", "ended"],
    ["time_limit_elapsed", "timeElapsed"],
    ["delivery_ended", "over"],
    ["terminated", "terminated"],
    ["section_ended", "ended"],
    ["section_cut_short", "cutShort"],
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

/** platform/candidate-interface#Device whose clock is wrong */
test("the end of an attempt has the hour of the platform's clock, on a device whose clock is wrong", async () => {
  const ended = "2027-01-11T08:00:00.000Z";
  vi.mocked(platformNow).mockReturnValue(Date.parse(ended));
  onTestFinished(() => {
    vi.mocked(platformNow).mockReset();
  });
  const held = await taking();
  void held.flow.complete("ended", true);
  await settle();
  expect(held.views.at(-1)).toMatchObject({ page: "end", endedAt: ended });
});

/** platform/candidate-interface#Clock set right during an attempt */
test("the hour of the end is told by the platform's answer after it, where the device's clock was set during the attempt", async () => {
  const now = vi.mocked(platformNow);
  onTestFinished(() => {
    now.mockReset();
  });
  // As the platform's last answer has it, a day behind.
  now.mockImplementation(() => Date.now() - 86_400_000);
  const held = await taking();
  const answered = later<CandidateEntry>();
  held.endpoints.follow.mockReturnValueOnce(answered.answer);
  const ended = new Date().toISOString();
  const completed = held.flow.complete("ended", true);
  await vi.advanceTimersByTimeAsync(90_000);
  now.mockImplementation(() => Date.now());
  answered.give(ok(COMPLETED));
  await completed;
  expect(held.views.at(-1)).toMatchObject({ page: "end", endedAt: ended });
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
    expect.objectContaining({ state: "admitted" }),
    expect.any(AbortSignal),
  );
  close.give(ok({ ...CLOSED, attempt_end: "delivery_ended" }));
  await completed;
  expect(endOf(held)).toEqual(["over", true]);
});

/** platform/candidate-interface#Close told before the end of the attempt */
test("a page asks on until an answer says how its attempt ended, also past a close and past a wait that elapsed", async () => {
  for (const read of [TAKING, AT_COMPLETION]) {
    const held = await taking(read);
    held.endpoints.follow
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

/** platform/candidate-interface#Moved to another examination during the attempt */
test("an attempt that a move of its entry completed is said to have ended by it, whatever the kernel told and earlier results there are", async () => {
  for (const end of [{ attempt_end: "delivery_ended" }, {}] as const) {
    const held = await taking({ ...AT_COMPLETION, results_readable: true });
    held.endpoints.follow.mockResolvedValueOnce(
      ok({ ...REFUSED, ended: "completed", moved_to: MOVED_TO, ...end }),
    );
    await held.flow.complete("terminated", true);
    expect(held.views.at(-1)).toMatchObject({
      page: "end",
      end: "moved",
      allSaved: true,
      movedTo: MOVED_TO,
    });
    expect(held.token()).toBeUndefined();
  }
});

test("an attempt whose entry token says that the delivery ended is said to be over, whatever the kernel told", async () => {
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
    ["section_ended", "ended"],
    ["section_cut_short", "cutShort"],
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

/** platform/candidate-interface#Close brought forward during the attempt */
test("the end page tells the hours that the entry has as the attempt ends, whoever releases the results", async () => {
  const held = await taking();
  const closes = "2027-01-11T09:00:00Z";
  held.endpoints.follow.mockResolvedValueOnce(
    ok({
      ...COMPLETED,
      closes_at: closes,
      examination_closes_at: closes,
      attempt_end: "ended",
    }),
  );
  await held.flow.complete("ended", true);
  expect(held.views.at(-1)).toMatchObject({
    page: "end",
    end: "ended",
    allSaved: true,
    entry: { closes_at: closes, examination_closes_at: closes },
  });
});

/** platform/candidate-interface#Attempt that ends while its page is offline */
test("a page that shows the attempt as it ends elsewhere has the player leave it, and the end page says which last change may not be saved, beside a released result too", async () => {
  const left = { allSaved: false, unconfirmed: [{ first: 1, last: 1 }] };
  for (const read of [
    { ...COMPLETED, attempt_end: "time_limit_elapsed" },
    {
      ...COMPLETED,
      attempt_end: "time_limit_elapsed",
      results_readable: true,
    },
  ] as const) {
    const held = await taking();
    held.leaveAttempt.mockResolvedValueOnce(left);
    held.endpoints.attemptAccess.mockResolvedValueOnce(
      refused(409, "entry_not_admitted"),
    );
    held.endpoints.follow.mockResolvedValueOnce(ok(read));
    held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
    void held.flow.retake();
    await vi.advanceTimersByTimeAsync(1000);
    expect(held.views.at(-1)).toMatchObject({
      page: "end",
      end: "timeElapsed",
      ...left,
    });
  }
});

/** platform/candidate-interface#Attempt that ends while its page is offline */
test("an attempt whose player learns that it is over, and not that every answer is saved, ends with the page that says which last change may not be", async () => {
  const left = { allSaved: false, unconfirmed: [{ first: 1, last: 1 }] };
  const held = await taking();
  held.leaveAttempt.mockResolvedValueOnce(left);
  held.endpoints.follow.mockResolvedValueOnce(
    ok({ ...COMPLETED, attempt_end: "terminated" }),
  );
  await held.flow.complete("terminated", false);
  expect(held.views.at(-1)).toMatchObject({
    page: "end",
    end: "terminated",
    ...left,
  });
});

/**
 * platform/candidate-interface#Score at the end
 * platform/candidate-interface#Attempt ended by the candidate
 */
test("an attempt whose result is released as it ends shows the result on the end page once released, and keeps the entry token only for its review", async () => {
  const held = await taking(AT_COMPLETION);
  held.endpoints.follow.mockResolvedValueOnce(
    ok({
      ...AT_COMPLETION,
      state: "completed",
      attempt_open: false,
      results_readable: true,
    }),
  );
  held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));

  await held.flow.complete("ended", true);

  expect(held.views.slice(-2)).toEqual([
    { ...ENDED, result: "awaited" },
    { ...ENDED, endedAt: RESULT.completed_at, result: RELEASED },
  ]);
  expect(held.endpoints.follow).toHaveBeenLastCalledWith(
    "ent_secret",
    expect.objectContaining({ state: "admitted" }),
    expect.anything(),
  );
  expect(held.token()).toBeUndefined();
  held.endpoints.reviewAccess.mockResolvedValueOnce(ok(ACCESS));
  await held.flow.review("att_1");
  expect(held.views.at(-1)).toEqual({ page: "review", access: ACCESS });
});

test("an attempt whose result is not released as it ends says how the result is learnt later", async () => {
  const held = await taking(AT_COMPLETION);
  held.endpoints.follow.mockResolvedValueOnce(
    ok({ ...AT_COMPLETION, state: "completed", attempt_open: false }),
  );

  await held.flow.complete("ended", true);

  expect(held.views.at(-1)).toEqual(ENDED);
  expect(held.endpoints.results).not.toHaveBeenCalled();
  expect(held.token()).toBeUndefined();
});

test("an attempt whose result would be released as it ends, and that the close terminated, is said to be over", async () => {
  const held = await taking(AT_COMPLETION);
  held.endpoints.follow.mockResolvedValueOnce(
    ok({
      ...AT_COMPLETION,
      state: "completed",
      attempt_open: false,
      attempt_end: "delivery_ended",
    }),
  );

  await held.flow.complete("terminated", true);

  expect(endOf(held)).toEqual(["over", true]);
});

/** The entity tag of the result that {@link offered} offers. */
const READ = '"read"';

/** The answer that reads `result` with the entity tag `tag`. */
function tagged(result: CandidateResult, tag: string): Answer<CandidateResult> {
  return { ok: true, value: result, tag };
}

/**
 * A tab whose candidate ended an attempt of an examination whose results
 * are released `released`, and is offered its result to keep or cancel.
 */
async function offered(released: CandidateEntry["results_released"]) {
  const entry = { ...CANCELLING, results_released: released };
  const held = await taking(entry);
  held.endpoints.follow.mockResolvedValueOnce(
    ok({
      ...entry,
      state: "completed",
      attempt_open: false,
      result_choice: "open",
    }),
  );
  held.endpoints.choice.mockResolvedValueOnce(tagged(RESULT, READ));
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
      const held = await taking({
        ...entry,
        state: "admitted",
        attempt_open: true,
      });
      const { choice, follow, results } = held.endpoints;
      follow.mockResolvedValue(ok(entry));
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
    { ...OFFERED, tag: READ },
  ]);
  expect(held.token()).toBe("ent_secret");

  held.endpoints.choose.mockResolvedValueOnce(
    ok({ attempt: "att_1", choice: "cancelled" }),
  );
  await held.flow.choose("cancelled");

  expect(held.endpoints.choose).toHaveBeenCalledWith(
    "ent_secret",
    ["att_1", "cancelled", READ],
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

/** platform/candidate-interface#Cancel after the close */
test("a result cancelled once the examination has closed is said to be kept, and shown where it is released", async () => {
  for (const [isReadable, result] of [
    [false, undefined],
    [true, RELEASED],
  ] as const) {
    const held = await offered("by_staff");
    held.endpoints.choose.mockResolvedValueOnce(refused(409, "choice_closed"));
    held.endpoints.follow.mockResolvedValueOnce(
      ok({ ...CLOSED, results_readable: isReadable }),
    );
    held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
    await held.flow.choose("cancelled");
    expect(held.views.at(-1)).toMatchObject({
      page: "end",
      chosen: "tooLate",
      entry: { examination_state: "closed" },
      ...(result === undefined ? {} : { result }),
    });
  }
});

/** platform/candidate-interface#Rescoring that leaves a score alone */
test("a choice refused while the scores are given again leads to the result as it awaits them, asked for until it holds them, and nobody says that it changed", async () => {
  const held = await offered("by_staff");
  held.endpoints.choose.mockResolvedValueOnce(
    refused(409, "rescoring_in_progress"),
  );
  const awaiting = { ...RESULT, status: "awaiting_rescoring" } as const;
  held.endpoints.choice
    .mockResolvedValueOnce(ok(awaiting))
    .mockResolvedValueOnce(ok(awaiting))
    .mockResolvedValueOnce(ok(RESULT));

  void held.flow.choose("cancelled");
  await vi.advanceTimersByTimeAsync(60_000);

  expect(
    held.views.flatMap((view) => (view.page === "end" ? [view.choice] : [])),
  ).toEqual([undefined, RESULT, undefined, awaiting, awaiting, RESULT]);
  // The scores are there, so nothing is asked for any more.
  expect(held.endpoints.choice).toHaveBeenCalledTimes(4);
  expect(held.views.at(-1)).toMatchObject({ unsaved: "scoredAgain" });
  expect(held.token()).toBe("ent_secret");
});

/** platform/candidate-interface#Cancelled result kept while cohort scores are computed */
test("a choice refused while the cohort scores are computed says that it was not saved, and offers the result again", async () => {
  const held = await offered("by_staff");
  held.endpoints.choose.mockResolvedValueOnce(
    refused(409, "cohort_scoring_in_progress"),
  );
  held.endpoints.choice.mockResolvedValueOnce(tagged(RESULT, '"now"'));

  await held.flow.choose("kept");

  expect(held.views.at(-1)).toEqual({
    ...OFFERED,
    tag: '"now"',
    unsaved: "scoredAgain",
  });
});

/** platform/candidate-interface#Score corrected while the page is open */
test("a choice made on a score that has changed since leads to the new score, on which the next choice is made", async () => {
  const held = await offered("by_staff");
  held.endpoints.choose.mockResolvedValueOnce(
    refused(412, "precondition_failed"),
  );
  const corrected = {
    ...RESULT,
    outcomes: [{ identifier: "SCORE", value: { base: { float: 33 } } }],
  };
  held.endpoints.choice.mockResolvedValueOnce(tagged(corrected, '"now"'));

  await held.flow.choose("cancelled");

  expect(held.views.at(-1)).toEqual({
    ...OFFERED,
    choice: corrected,
    tag: '"now"',
    unsaved: "changed",
  });
  held.endpoints.choose.mockResolvedValueOnce(
    ok({ attempt: "att_1", choice: "kept" }),
  );
  await held.flow.choose("kept");
  expect(held.endpoints.choose).toHaveBeenLastCalledWith(
    "ent_secret",
    ["att_1", "kept", '"now"'],
    expect.anything(),
  );
  expect(held.views.at(-1)).toMatchObject({ chosen: "kept" });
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
