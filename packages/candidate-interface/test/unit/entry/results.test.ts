/** Results, reviews, and score reports, of an examination and of the attempts before. */
import type {
  AttemptAccess,
  CandidateEntry,
  CandidateReport,
  CandidateResults,
} from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import { type DocumentRequest } from "../../../src/entry/views.ts";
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
  RESULT,
  RESULTS,
  settle,
  tab,
  useFlowTimers,
} from "./support.ts";

useFlowTimers();

test("a closed examination shows released results, and that it is closed otherwise", async () => {
  const unreadable = tab();
  unreadable.endpoints.enter.mockResolvedValueOnce(entered(CLOSED));
  await unreadable.flow.enter("7K3M-9QX2-T4HW");
  expect(unreadable.page()).toBe("closed");

  const readable: CandidateEntry = { ...CLOSED, results_readable: true };
  const withdrawn = tab();
  withdrawn.endpoints.enter.mockResolvedValueOnce(entered(readable));
  withdrawn.endpoints.results.mockResolvedValueOnce(
    refused(409, "results_not_released"),
  );
  await withdrawn.flow.enter("7K3M-9QX2-T4HW");
  expect(withdrawn.page()).toBe("closed");

  const released = tab();
  released.endpoints.enter.mockResolvedValueOnce(entered(readable));
  released.endpoints.results.mockResolvedValueOnce(ok(RESULTS));
  await released.flow.enter("7K3M-9QX2-T4HW");
  expect(released.views).toEqual([
    CHECKING,
    {
      page: "result",
      name: "Ani Wulandari",
      read: RESULTS,
      unopened: undefined,
    },
  ]);
  expect(released.token()).toBeUndefined();
});

/** platform/results-release#Choice made in another browser */
test("the access code of an entry whose result awaits its choice offers the result to keep or cancel, and that of a cancelled one says it is cancelled", async () => {
  const held = tab();
  const completed = { ...CANCELLING, state: "completed" } as const;
  held.endpoints.enter.mockResolvedValueOnce(
    entered({ ...completed, result_choice: "open" }),
  );
  held.endpoints.choice.mockResolvedValueOnce(ok(RESULT));
  await held.flow.enter("7K3M-9QX2-T4HW");
  expect(held.views.at(-1)).toEqual({
    ...OFFERED,
    end: undefined,
    endedAt: undefined,
    allSaved: false,
  });

  held.endpoints.enter.mockResolvedValueOnce(
    entered({
      ...completed,
      examination_state: "closed",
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

/** platform/candidate-interface#Second attempt of three */
/**
 * platform/ranks#Result read before the ranks are computed
 * platform/candidate-interface#Rank computed after the page
 */
test("a rank still to be computed is asked for again until it comes, four times at most, also after a review, and never while a mark is awaited", async () => {
  const readable = { ...CLOSED, results_readable: true };
  const read = { ...RESULTS, rank_given_at: "2027-03-31T16:59:00Z" };
  const ranked = { ...read, rank: { rank: 3, ranked: 812, attempt: "att_1" } };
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
    earlier: {
      page: "result",
      name: "Ani Wulandari",
      read: RESULTS,
      unopened: undefined,
    },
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

test("a score report opens with the entry token the tab no longer keeps, and leads back to the results", async () => {
  const { flow, views, endpoints, page } = await reading();
  const report = { number: "7K3M9QX2T4HW8RNC" } as CandidateReport;
  endpoints.report.mockResolvedValueOnce(ok(report));
  await flow.openReport("7K3M9QX2T4HW8RNC");
  expect(endpoints.report.mock.calls[0]?.slice(0, 2)).toEqual([
    "ent_secret",
    "7K3M9QX2T4HW8RNC",
  ]);
  expect(views.at(-1)).toMatchObject({ page: "report", report });
  await flow.showResults();
  expect(page()).toBe("result");
});

test("a score report's document is asked for with the entry token, and one not downloaded is said to be so, or asks for the access code", async () => {
  const { flow, views, endpoints, page } = await reading();
  endpoints.report.mockResolvedValueOnce(
    ok({ number: "7K3M9QX2T4HW8RNC" } as CandidateReport),
  );
  await flow.openReport("7K3M9QX2T4HW8RNC");
  const view = views.at(-1);
  if (view?.page !== "report") {
    throw new Error("the report is shown");
  }
  const document = new Blob(["%PDF-"]);
  const send = vi.fn<DocumentRequest>();

  send.mockResolvedValueOnce(ok(document));
  expect(await view.download(send)).toBe(document);
  expect(send.mock.calls[0]?.[0]).toBe("ent_secret");
  expect(views.at(-1)).toMatchObject({ isDownloadFailed: false });

  send.mockResolvedValueOnce(refused(503));
  expect(await view.download(send)).toBeUndefined();
  expect(views.at(-1)).toMatchObject({
    page: "report",
    isDownloadFailed: true,
  });

  send.mockResolvedValueOnce(refused(401, "unauthenticated"));
  expect(await view.download(send)).toBeUndefined();
  expect(page()).toBe("entry");
});

test("a score report that is not answered for, or whose page does not load, leaves the results, saying so", async () => {
  const { flow, views, endpoints, loadReport } = await reading();
  endpoints.report.mockResolvedValueOnce(refused(503));
  await flow.openReport("7K3M9QX2T4HW8RNC");
  expect(views.at(-1)).toMatchObject({
    page: "result",
    unopened: "7K3M9QX2T4HW8RNC",
  });
  endpoints.report.mockResolvedValueOnce(
    ok({ number: "7K3M9QX2T4HW8RNC" } as CandidateReport),
  );
  loadReport.mockResolvedValueOnce(false);
  await flow.openReport("7K3M9QX2T4HW8RNC");
  expect(views.at(-1)).toMatchObject({
    page: "result",
    unopened: "7K3M9QX2T4HW8RNC",
  });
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
