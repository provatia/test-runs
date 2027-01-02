/** An attempt taken in the player. */
import type { AttemptAccess } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { attemptAccess } from "../../../src/entry/api.ts";
import {
  ACCESS,
  admitted,
  ADMITTED,
  CLOSED,
  COMPLETED,
  endOf,
  entered,
  later,
  MOVED_TO,
  ok,
  REFUSED,
  refused,
  REPLACED,
  RESULTS,
  settle,
  tab,
  taking,
  TAKING,
  UNKNOWN_TOKEN,
  useFlowTimers,
  WAITING,
} from "./support.ts";

useFlowTimers();

test("an attempt the kernel refuses a token of is taken with another", async () => {
  const { flow, views, endpoints } = await taking();
  const next = { ...ACCESS, candidate_session_token: "cst_2" };
  endpoints.attemptAccess.mockResolvedValueOnce(ok(next));
  void flow.retake();
  await settle();
  expect(views.at(-1)).toEqual({ page: "attempt", access: next });
});

test("an attempt whose entry token a readmission replaced continues elsewhere", async () => {
  const { flow, page, endpoints, token } = await taking();
  endpoints.attemptAccess.mockResolvedValueOnce(
    refused(401, "unauthenticated"),
  );
  endpoints.follow.mockResolvedValueOnce(ok(REPLACED));
  void flow.retake();
  await settle();
  expect(page()).toBe("elsewhere");
  expect(token()).toBeUndefined();
});

/** platform/candidate-interface#Attempt left open overnight */
test("an attempt whose entry token is no longer known asks for the access code again, and does not continue elsewhere", async () => {
  const { flow, views, endpoints, token } = await taking();
  endpoints.attemptAccess.mockResolvedValueOnce(
    refused(401, "unauthenticated"),
  );
  endpoints.follow.mockResolvedValueOnce(refused(401, "unauthenticated"));
  void flow.retake();
  await settle();
  expect(views.at(-1)).toEqual(UNKNOWN_TOKEN);
  expect(views).not.toContainEqual({ page: "elsewhere" });
  expect(token()).toBeUndefined();
});

/** platform/candidate-interface#Moved to another examination during the attempt */
test("an attempt that the move of its entry completed ended by the move, and does not continue elsewhere", async () => {
  const held = await taking();
  held.endpoints.attemptAccess.mockResolvedValueOnce(
    refused(401, "unauthenticated"),
  );
  held.endpoints.follow.mockResolvedValueOnce(
    ok({ ...REFUSED, ended: "completed", moved_to: MOVED_TO }),
  );
  void held.flow.retake();
  await settle();
  expect(held.views.at(-1)).toMatchObject({
    page: "end",
    end: "moved",
    allSaved: false,
    movedTo: MOVED_TO,
  });
  expect(held.token()).toBeUndefined();
});

/** platform/candidate-interface#Attempt lost again and again */
test("a page that keeps losing the attempt it has just taken again takes it after a pause that grows, once for all the requests refused meanwhile", async () => {
  vi.spyOn(Math, "random").mockReturnValue(0);
  const { flow, endpoints } = await taking();
  endpoints.follow.mockResolvedValue(ok(TAKING));
  const begun = Date.now();
  const asked: number[] = [];
  endpoints.attemptAccess.mockImplementation(() => {
    asked.push(Date.now() - begun);
    return Promise.resolve(ok(ACCESS));
  });
  for (const pause of [0, 1000, 2000, 4000]) {
    void flow.retake();
    await vi.advanceTimersByTimeAsync(pause / 2);
    void flow.retake();
    await vi.advanceTimersByTimeAsync(pause / 2);
  }
  expect(asked).toEqual([0, 1000, 3000, 7000]);

  await vi.advanceTimersByTimeAsync(5000);
  void flow.retake();
  await settle();
  expect(asked).toEqual([0, 1000, 3000, 7000, 12_000]);
});

/** platform/candidate-interface#Attempt lost beside a duplicate while the candidate works */
test("a page the candidate has pressed something in takes the attempt at once, also during a pause, and once for each press", async () => {
  vi.spyOn(Math, "random").mockReturnValue(0);
  const { flow, endpoints } = await taking();
  endpoints.follow.mockResolvedValue(ok(TAKING));
  let asked = 0;
  endpoints.attemptAccess.mockImplementation((_, signal) => {
    asked += signal.aborted ? 0 : 1;
    return Promise.resolve(ok(ACCESS));
  });
  const lose = async () => {
    void flow.retake();
    await settle();
  };
  await lose();
  for (let moves = 1; moves <= 5; moves += 1) {
    flow.press();
    await lose();
    expect(asked).toBe(1 + moves);
  }

  await lose();
  expect(asked).toBe(6);
  flow.press();
  await lose();
  expect(asked).toBe(7);
  // The pause that the press ended takes nothing any more.
  await vi.advanceTimersByTimeAsync(5000);
  expect(asked).toBe(7);
});

test("a press while the attempt is being taken at once does not begin that anew", async () => {
  const { flow, views, endpoints } = await taking();
  const access = later<AttemptAccess>();
  endpoints.attemptAccess.mockClear();
  endpoints.attemptAccess.mockReturnValueOnce(access.answer);
  void flow.retake();
  await settle();
  flow.press();
  void flow.retake();
  await settle();
  expect(endpoints.attemptAccess).toHaveBeenCalledTimes(1);
  const next = { ...ACCESS, candidate_session_token: "cst_2" };
  access.give(ok(next));
  await settle();
  expect(views.at(-1)).toEqual({ page: "attempt", access: next });
});

/** platform/candidate-interface#Readmission right after the attempt was taken again */
test("an attempt readmitted elsewhere right after the page took it again continues elsewhere without a pause", async () => {
  const { flow, page, endpoints } = await taking();
  endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  void flow.retake();
  await settle();
  endpoints.follow.mockResolvedValueOnce(ok(REPLACED));
  void flow.retake();
  await settle();
  expect(page()).toBe("elsewhere");
});

/** Hides the tab `held`; returns what shows it. */
function hide({ schedule }: ReturnType<typeof tab>): () => void {
  let show: () => void = () => undefined;
  schedule.mockImplementationOnce((_, due) => {
    show = due;
    return () => undefined;
  });
  return () => {
    show();
  };
}

/** platform/candidate-interface#Tab duplicated */
test("a tab the candidate does not see leaves the attempt to the one they see, which may be its duplicate", async () => {
  const held = await taking();
  const { flow, page, endpoints } = held;
  const show = hide(held);
  endpoints.attemptAccess.mockClear();
  endpoints.attemptAccess.mockResolvedValueOnce(
    refused(401, "unauthenticated"),
  );
  endpoints.follow.mockResolvedValueOnce(ok(REPLACED));
  void flow.retake();
  await settle();
  expect(endpoints.attemptAccess).not.toHaveBeenCalled();
  show();
  await settle();
  expect(page()).toBe("elsewhere");
});

/** platform/candidate-interface#Duplicate loaded behind the tab */
test("a tab that loads behind the one the candidate sees takes the open attempt once it is shown, and not before", async () => {
  const held = tab("ent_secret");
  const { flow, page, endpoints } = held;
  const show = hide(held);
  endpoints.follow.mockResolvedValueOnce(ok(TAKING));
  endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  void flow.start();
  await settle();
  expect(endpoints.follow).toHaveBeenCalledTimes(1);
  expect(endpoints.attemptAccess).not.toHaveBeenCalled();
  show();
  await settle();
  expect(page()).toBe("attempt");
});

/** platform/candidate-interface#Attempt taken again once the network is back */
test("an attempt that is not answered for keeps its entry token, and is taken by itself once it is, also where its player did not load", async () => {
  const held = tab("ent_secret");
  const { flow, page, endpoints, loadPlayer, token } = held;
  endpoints.follow.mockResolvedValue(refused(0));
  await flow.start();
  expect(page()).toBe("unanswered");
  await vi.advanceTimersByTimeAsync(60_000);
  expect(page()).toBe("unanswered");
  expect(token()).toBe("ent_secret");

  endpoints.follow.mockResolvedValue(ok(TAKING));
  endpoints.attemptAccess
    .mockResolvedValueOnce(refused(503))
    .mockResolvedValue(ok(ACCESS));
  loadPlayer.mockResolvedValueOnce(true).mockResolvedValueOnce(false);
  await vi.advanceTimersByTimeAsync(90_000);
  expect(endpoints.attemptAccess).toHaveBeenCalledTimes(3);
  expect(page()).toBe("attempt");
});

/** platform/candidate-interface#Entry answered for, and the attempt not */
test("the pauses before an attempt is asked for again grow while the entry alone is answered for, and begin anew after another page", async () => {
  vi.spyOn(Math, "random").mockReturnValue(0);
  const { flow, page, endpoints } = await taking();
  endpoints.follow.mockResolvedValue(ok(TAKING));
  const asked: number[] = [];
  const begun = Date.now();
  endpoints.attemptAccess.mockImplementation(() => {
    asked.push(Math.round((Date.now() - begun) / 1000));
    return Promise.resolve(refused(503));
  });
  void flow.retake();
  await vi.advanceTimersByTimeAsync(100_000);
  expect(asked).toEqual([0, 1, 3, 7, 15, 31, 61, 91]);

  endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  await vi.advanceTimersByTimeAsync(30_000);
  expect(page()).toBe("attempt");
  void flow.retake();
  await vi.advanceTimersByTimeAsync(1_500);
  expect(asked.slice(8)).toEqual([130, 131]);
});

test("an attempt that the kernel has completed, and whose entry does not say so yet, is asked after with a pause between two requests", async () => {
  const { flow, endpoints, page } = await taking();
  endpoints.attemptAccess.mockClear();
  // Without a pause the requests would go on for ever: the ninth waits.
  endpoints.attemptAccess.mockReturnValue(later<AttemptAccess>().answer);
  for (let refusals = 0; refusals < 8; refusals += 1) {
    endpoints.attemptAccess.mockResolvedValueOnce(
      refused(409, "entry_not_admitted"),
    );
  }
  endpoints.follow.mockResolvedValue(ok(TAKING));
  void flow.retake();
  await vi.advanceTimersByTimeAsync(3000);
  expect(endpoints.attemptAccess.mock.calls.length).toBeLessThan(8);
  endpoints.follow.mockResolvedValue(ok(COMPLETED));
  await vi.advanceTimersByTimeAsync(1000);
  expect(page()).toBe("end");
});

/** platform/candidate-interface#Platform that asks to be left alone for a time */
test("an attempt is asked for again once the time has passed that its refusal gives, a minute at most, and after a lost answer without one", async () => {
  vi.spyOn(Math, "random").mockReturnValue(0);
  const { flow, page, endpoints } = await taking();
  endpoints.follow.mockResolvedValue(ok(TAKING));
  endpoints.attemptAccess.mockImplementation(attemptAccess);
  const wait = (seconds: string) =>
    new Response("", { status: 503, headers: { "retry-after": seconds } });
  const asked: number[] = [];
  const answers = [
    () => Promise.resolve(wait("45")),
    () => Promise.reject(new TypeError("Failed to fetch")),
    () => Promise.resolve(wait("3600")),
    () => Promise.resolve(Response.json(ACCESS)),
  ];
  const begun = Date.now();
  vi.stubGlobal("fetch", () => {
    asked.push(Math.round((Date.now() - begun) / 1000));
    return answers[asked.length - 1]?.();
  });
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
  void flow.retake();
  await vi.advanceTimersByTimeAsync(120_000);
  // The pauses of 1, 2, and 4 seconds, the first after 45, the last after 60.
  expect(asked).toEqual([0, 46, 48, 112]);
  expect(page()).toBe("attempt");
});

/** platform/candidate-interface#Attempt opened again while the service is suspended */
test("an attempt opened again while the organisation is suspended says so, keeps its entry token, and opens at a press once it is not", async () => {
  const { flow, endpoints, page, token } = tab("ent_secret");
  endpoints.follow.mockResolvedValue(ok(TAKING));
  endpoints.attemptAccess
    .mockResolvedValueOnce(refused(403, "organization_suspended"))
    .mockResolvedValueOnce(ok(ACCESS));
  void flow.start();
  await settle();
  expect(page()).toBe("serviceSuspended");
  expect(token()).toBe("ent_secret");
  void flow.retry();
  await settle();
  expect(page()).toBe("attempt");
});

/** platform/candidate-interface#Player that does not load */
test("a player that does not load at Start starts no attempt, keeps the entry token, and is loaded again at a press", async () => {
  const { flow, endpoints, loadPlayer, page, token } = await admitted();
  // Read again by the page that tries again.
  endpoints.follow.mockResolvedValueOnce(ok(ADMITTED));
  endpoints.start.mockResolvedValue(ok(ACCESS));
  loadPlayer.mockResolvedValueOnce(false);
  await flow.startAttempt();
  expect(page()).toBe("unanswered");
  expect(endpoints.start).not.toHaveBeenCalled();
  expect(token()).toBe("ent_secret");
  void flow.retry();
  await settle();
  await flow.startAttempt();
  expect(page()).toBe("attempt");
});

test("a player that does not load for an open attempt keeps the entry token, and is loaded again at a press", async () => {
  const { flow, endpoints, loadPlayer, page, token } = tab("ent_secret");
  endpoints.follow.mockResolvedValue(ok(TAKING));
  endpoints.attemptAccess.mockResolvedValue(ok(ACCESS));
  loadPlayer.mockResolvedValueOnce(false);
  void flow.start();
  await settle();
  expect(page()).toBe("unanswered");
  expect(token()).toBe("ent_secret");
  void flow.retry();
  await settle();
  expect(page()).toBe("attempt");
});

test("the player loads while the candidate waits, and not for an access code refused or a result", async () => {
  const waiting = tab();
  waiting.endpoints.enter.mockResolvedValue(entered(WAITING));
  void waiting.flow.enter("0000-AAAA-0000");
  await settle();
  expect(waiting.page()).toBe("waiting");
  expect(waiting.loadPlayer).toHaveBeenCalledTimes(1);
  waiting.flow.stop();

  const refusedTab = tab();
  refusedTab.endpoints.enter.mockResolvedValue(
    refused(422, "unknown_access_code"),
  );
  await refusedTab.flow.enter("0000-AAAA-0000");
  expect(refusedTab.loadPlayer).not.toHaveBeenCalled();

  const reading = tab();
  reading.endpoints.enter.mockResolvedValue(
    entered({ ...CLOSED, results_readable: true }),
  );
  reading.endpoints.results.mockResolvedValue(ok(RESULTS));
  await reading.flow.enter("0000-AAAA-0000");
  expect(reading.page()).toBe("result");
  expect(reading.loadPlayer).not.toHaveBeenCalled();
});

test("an attempt whose token is being replaced when it is terminated says that it was ended", async () => {
  const held = await taking();
  const access = later<AttemptAccess>();
  held.endpoints.attemptAccess.mockReturnValueOnce(access.answer);
  void held.flow.retake();
  void held.flow.complete("terminated", true);
  held.endpoints.follow.mockResolvedValue(ok(COMPLETED));
  access.give(refused(409, "entry_not_admitted"));
  // A page goes on from such a refusal after a second at most.
  await vi.advanceTimersByTimeAsync(1000);
  expect(endOf(held)).toEqual(["terminated", true]);
});
