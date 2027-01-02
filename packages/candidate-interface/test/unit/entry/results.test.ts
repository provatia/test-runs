/** Results, reviews, and score reports, of an examination and of the attempts before. */
import type {
  AttemptAccess,
  CandidateEntry,
  CandidateResults,
} from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import { reportDocument } from "../../../src/entry/api.ts";
import {
  ACCESS,
  AT_COMPLETION,
  CANCELLING,
  CHECKING,
  CLOSED,
  ENDED,
  entered,
  later,
  OFFERED,
  ok,
  reading,
  refused,
  RELEASED,
  RESULT,
  RESULTS,
  settle,
  swallowRequests,
  tab,
  useFlowTimers,
} from "./support.ts";

/** The number of a score report. */
const NUMBER = "7K3M9QX2T4HW8RNC";

/** What a page in Indonesian asks of its document. */
const PRINTED = { language: "id", time_zone: "Asia/Jakarta" } as const;

useFlowTimers();

/** platform/candidate-interface#Closed without an attempt */
test("a closed examination shows released results, and that it is closed otherwise", async () => {
  const unreadable = tab();
  unreadable.endpoints.enter.mockResolvedValueOnce(entered(CLOSED));
  await unreadable.flow.enter("7K3M-9QX2-T4HW");
  expect(unreadable.views.at(-1)).toMatchObject({
    page: "closed",
    isTaken: false,
  });

  const taken = tab();
  taken.endpoints.enter.mockResolvedValueOnce(
    entered({ ...CLOSED, attempts: 1 }),
  );
  await taken.flow.enter("7K3M-9QX2-T4HW");
  expect(taken.views.at(-1)).toMatchObject({ page: "closed", isTaken: true });

  const readable: CandidateEntry = { ...CLOSED, results_readable: true };
  const withdrawn = tab();
  withdrawn.endpoints.enter.mockResolvedValueOnce(entered(readable));
  withdrawn.endpoints.results.mockResolvedValueOnce(
    refused(409, "results_not_released"),
  );
  withdrawn.endpoints.follow.mockResolvedValueOnce(ok(CLOSED));
  void withdrawn.flow.enter("7K3M-9QX2-T4HW");
  await vi.advanceTimersByTimeAsync(1000);
  expect(withdrawn.page()).toBe("closed");

  const released = tab();
  released.endpoints.enter.mockResolvedValueOnce(entered(readable));
  released.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  await released.flow.enter("7K3M-9QX2-T4HW");
  expect(released.views).toEqual([CHECKING, RELEASED]);
  expect(released.token()).toBeUndefined();
});

/** platform/results-release#Choice made in another browser */
test("the access code of an entry whose result awaits its choice offers the result to keep or cancel, and that of a cancelled one says it is cancelled, from the end of admission on", async () => {
  const held = tab();
  const completed = { ...CANCELLING, state: "completed" } as const;
  // The results read already may be those of an earlier attempt.
  for (const isReadable of [false, true]) {
    held.endpoints.enter.mockResolvedValueOnce(
      entered({
        ...completed,
        result_choice: "open",
        results_readable: isReadable,
      }),
    );
    held.endpoints.choice.mockResolvedValueOnce(ok(RESULT));
    await held.flow.enter("7K3M-9QX2-T4HW");
    expect(held.views.at(-1)).toEqual({
      ...OFFERED,
      end: undefined,
      allSaved: false,
    });
  }

  for (const state of ["published", "closed"] as const) {
    held.endpoints.enter.mockResolvedValueOnce(
      entered({
        ...completed,
        examination_state: state,
        result_choice: "cancelled",
      }),
    );
    await held.flow.enter("7K3M-9QX2-T4HW");
    expect(held.views.at(-1)).toEqual({
      ...ENDED,
      end: undefined,
      endedAt: undefined,
      allSaved: false,
      chosen: "cancelled",
    });
  }
});

/** platform/candidate-interface#Cancelled result whose score a rescoring corrected */
test("a cancelled result that a rescoring changed is offered again after the close, before those released, which show it once it is kept", async () => {
  const held = tab();
  held.endpoints.enter.mockResolvedValueOnce(
    entered({
      ...CANCELLING,
      state: "completed",
      examination_state: "closed",
      results_readable: true,
      result_choice: "reopened",
    }),
  );
  held.endpoints.choice.mockResolvedValueOnce(ok(RESULT));
  await held.flow.enter("7K3M-9QX2-T4HW");
  expect(held.views.at(-1)).toMatchObject({ page: "end", choice: RESULT });

  held.endpoints.choose.mockResolvedValueOnce(
    ok({ attempt: "att_1", choice: "kept" }),
  );
  held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  await held.flow.choose("kept");
  expect(held.views.at(-1)).toMatchObject({
    page: "end",
    chosen: "kept",
    result: { read: RESULTS },
  });
});

/** platform/results-release#Code entered again after the attempt */
test("the access code of an entry whose result was released as its last attempt ended shows the result before the close", async () => {
  const held = tab();
  held.endpoints.enter.mockResolvedValueOnce(
    entered({ ...AT_COMPLETION, state: "completed", results_readable: true }),
  );
  held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  await held.flow.enter("7K3M-9QX2-T4HW");
  expect(held.page()).toBe("result");
});

/**
 * platform/ranks#Result read before the ranks are computed
 * platform/candidate-interface#Rank computed after the page
 */
test("a rank still to be computed is asked for again until it comes, four times at most, also after a review, and never while a mark is awaited", async () => {
  const readable = { ...CLOSED, results_readable: true };
  const read = { ...RESULTS, rank_to_come: true };
  const rank = {
    rank: 3,
    ranked: 812,
    attempt: "att_1",
    final: false,
    to_rank: 4,
  };
  const ranked = { ...read, rank, rank_to_come: false };
  const shown = async (...answers: readonly CandidateResults[]) => {
    const { flow, endpoints, views } = tab();
    endpoints.enter.mockResolvedValueOnce(entered(readable));
    for (const answer of answers) {
      endpoints.results.mockResolvedValueOnce(ok(answer));
    }
    void flow.enter("7K3M-9QX2-T4HW");
    await settle();
    return { flow, endpoints, last: () => views.at(-1) };
  };

  const soon = await shown(read, read, ranked);
  expect(soon.last()).toMatchObject({ page: "result", read });
  await vi.advanceTimersByTimeAsync(60_000);
  expect(soon.last()).toMatchObject({ page: "result", read: ranked });
  expect(soon.endpoints.results).toHaveBeenCalledTimes(3);

  const never = await shown(read, read, read, read, read, ranked);
  await vi.advanceTimersByTimeAsync(600_000);
  expect(never.endpoints.results).toHaveBeenCalledTimes(5);
  void never.flow.showResults();
  await vi.advanceTimersByTimeAsync(60_000);
  expect(never.last()).toMatchObject({ page: "result", read: ranked });

  const results = [{ ...RESULT, status: "awaiting_marking" as const }];
  const awaited = await shown({ ...read, results });
  await vi.advanceTimersByTimeAsync(600_000);
  expect(awaited.endpoints.results).toHaveBeenCalledTimes(1);
});

/** platform/candidate-interface#Second attempt of three */
test("a candidate who waits for another attempt is shown the results released of the earlier ones", async () => {
  const held = tab();
  const waiting = {
    ...AT_COMPLETION,
    state: "waiting",
    results_readable: true,
  } as const;
  held.endpoints.enter.mockResolvedValueOnce(entered(waiting));
  held.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  void held.flow.enter("7K3M-9QX2-T4HW");
  await settle();
  expect(held.views.at(-1)).toEqual({
    page: "waiting",
    entry: waiting,
    isOffline: false,
    earlier: RELEASED,
  });
});

/** platform/candidate-interface#Answers of the first attempt before the second */
test("a candidate who waits for another attempt opens the review of an earlier one, and goes back to waiting, as the entry then stands", async () => {
  const { flow, endpoints, page, views, token } = tab();
  const waiting = {
    ...AT_COMPLETION,
    state: "waiting",
    results_readable: true,
  } as const;
  endpoints.enter.mockResolvedValueOnce(entered(waiting));
  endpoints.results.mockResolvedValue(ok(RESULTS));
  void flow.enter("7K3M-9QX2-T4HW");
  await settle();

  endpoints.reviewAccess.mockResolvedValueOnce(refused(503));
  endpoints.follow.mockResolvedValueOnce(ok(waiting));
  void flow.review("att_1");
  await settle();
  expect(views.at(-1)).toMatchObject({
    page: "waiting",
    earlier: { unopened: "att_1" },
  });

  endpoints.reviewAccess.mockResolvedValueOnce(ok(ACCESS));
  await flow.review("att_1");
  expect(views.at(-1)).toEqual({ page: "review", access: ACCESS });
  expect(token()).toBe("ent_secret");

  endpoints.follow.mockResolvedValueOnce(
    ok({ ...waiting, state: "admitted", attempt_open: false }),
  );
  void flow.showResults();
  await settle();
  expect(page()).toBe("start");
  expect(views.at(-1)).toMatchObject({ earlier: { unopened: undefined } });
});

/** platform/candidate-interface#Answers of the first attempt while the kernel does not answer */
test.each([
  [refused(503, "kernel_unavailable"), undefined],
  [refused(403, "organization_suspended"), true],
])(
  "the results of earlier attempts stay beside Start where neither their answers nor they themselves are given",
  async (refusal, isSuspended) => {
    const { flow, endpoints, views } = tab();
    const start = {
      ...AT_COMPLETION,
      state: "admitted",
      attempt_open: false,
      results_readable: true,
    } as const;
    endpoints.enter.mockResolvedValueOnce(entered(start));
    endpoints.results.mockResolvedValueOnce(ok(RESULTS));
    void flow.enter("7K3M-9QX2-T4HW");
    await settle();
    endpoints.reviewAccess.mockResolvedValueOnce(refusal);
    endpoints.results.mockResolvedValueOnce(refusal);
    endpoints.follow.mockResolvedValueOnce(ok(start));
    void flow.review("att_1");
    await settle();
    expect(views.at(-1)).toMatchObject({
      page: "start",
      earlier: { ...RELEASED, unopened: "att_1", isSuspended },
    });
  },
);

test("a review opens with the entry token the tab no longer keeps, and leads back to the results", async () => {
  const { flow, views, endpoints, page } = await reading();
  endpoints.reviewAccess.mockResolvedValueOnce(ok(ACCESS));
  await flow.review("att_1");
  expect(endpoints.reviewAccess.mock.calls[0]?.slice(0, 2)).toEqual([
    "ent_secret",
    "att_1",
  ]);
  expect(views.at(-1)).toEqual({ page: "review", access: ACCESS });
  await flow.showResults();
  expect(page()).toBe("result");
});

test("a review that is not answered for leaves the results, saying so once", async () => {
  const { flow, views, endpoints } = await reading();
  endpoints.reviewAccess
    .mockResolvedValueOnce(refused(503))
    .mockResolvedValueOnce(ok(ACCESS));
  await flow.review("att_1");
  expect(views.at(-1)).toMatchObject({ page: "result", unopened: "att_1" });
  await flow.review("att_1");
  await flow.showResults();
  expect(views.at(-1)).toMatchObject({ page: "result", unopened: undefined });
});

test("a review refused while the organisation is suspended leaves the results, saying why", async () => {
  const { flow, views, endpoints } = await reading();
  endpoints.reviewAccess.mockResolvedValueOnce(
    refused(403, "organization_suspended"),
  );
  await flow.review("att_1");
  expect(views.at(-1)).toMatchObject({
    page: "result",
    unopened: "att_1",
    isSuspended: true,
  });
});

test("a score report is downloaded with the entry token the tab no longer keeps, beside the results, and one whose token is refused asks for the access code", async () => {
  const { flow, views, endpoints, page } = await reading();
  const document = new Blob(["%PDF-"]);

  for (const answer of [ok(document), refused(503)]) {
    endpoints.reportDocument.mockResolvedValueOnce(answer);
    expect(await flow.downloadReport(NUMBER, PRINTED)).toBe(answer);
  }
  expect(endpoints.reportDocument.mock.calls[0]?.slice(0, 3)).toEqual([
    "ent_secret",
    NUMBER,
    PRINTED,
  ]);
  expect(views).toEqual([CHECKING, RELEASED]);

  endpoints.reportDocument.mockResolvedValueOnce(
    refused(401, "unauthenticated"),
  );
  expect(await flow.downloadReport(NUMBER, PRINTED)).toBeUndefined();
  expect(page()).toBe("entry");
});

test("a score report that comes after its candidate left the results is dropped", async () => {
  const { flow, endpoints } = await reading();
  const document = later<Blob>();
  endpoints.reportDocument.mockReturnValueOnce(document.answer);
  const downloaded = flow.downloadReport(NUMBER, PRINTED);
  void flow.review("att_1");
  document.give(ok(new Blob(["%PDF-"])));
  expect(await downloaded).toBeUndefined();
});

test("a score report's document is asked for with the hashes of Safe Exam Browser, and is not downloaded where no answer comes for 30 seconds", async () => {
  vi.stubGlobal("location", new URL("https://ujian.example.org/candidate/"));
  vi.stubGlobal("SafeExamBrowser", {
    security: { configKey: "c0", browserExamKey: "b0" },
  });
  swallowRequests();
  const answer = reportDocument(
    "ent_secret",
    NUMBER,
    PRINTED,
    new AbortController().signal,
  );
  await vi.advanceTimersByTimeAsync(0);
  const headers = vi.mocked(fetch).mock.lastCall?.[1]?.headers as Headers;
  expect(headers.get("Safe-Exam-Browser-Config-Key-Hash")).toBe("c0");
  await vi.advanceTimersByTimeAsync(30_000);
  expect(await answer).toMatchObject({ ok: false, status: 0 });
});

test("a review whose entry token is refused asks for an access code, and forgets the results", async () => {
  const { flow, page, endpoints } = await reading();
  endpoints.reviewAccess.mockResolvedValueOnce(refused(401, "unauthenticated"));
  await flow.review("att_1");
  expect(page()).toBe("entry");
  await flow.showResults();
  expect(page()).toBe("entry");
});

test("a review that opens after its candidate went back leaves the results shown", async () => {
  const { flow, page, endpoints } = await reading();
  endpoints.reviewAccess.mockResolvedValueOnce(ok(ACCESS));
  await flow.review("att_1");
  const access = later<AttemptAccess>();
  endpoints.reviewAccess.mockReturnValueOnce(access.answer);
  void flow.review("att_1");
  // The control that asked is gone, so that it does not ask twice.
  expect(page()).toBe("reading");
  await flow.showResults();
  access.give(ok(ACCESS));
  await settle();
  expect(page()).toBe("result");
});
