/** Start, and what refuses it. */
import type { AttemptAccess, CandidateEntry } from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import {
  ACCESS,
  ADMITTED,
  admitted,
  ASKING,
  later,
  MOVED_TO,
  ok,
  REFUSED,
  refused,
  REPLACED,
  settle,
  startOf,
  tab,
  TAKING,
  unanswered,
  useFlowTimers,
} from "./support.ts";

useFlowTimers();

/** platform/candidate-interface#Details confirmed and started */
test("Start starts the attempt and shows it in the player", async () => {
  const { flow, views, endpoints } = await admitted();
  endpoints.start.mockResolvedValueOnce(ok(ACCESS));
  await flow.startAttempt();
  expect(endpoints.start).toHaveBeenCalledTimes(1);
  expect(views.slice(-2)).toEqual([
    { ...startOf(ADMITTED), isStarting: true },
    { page: "attempt", access: ACCESS },
  ]);
});

/** platform/candidate-interface#Start pressed again before its answer */
test("Start pressed again before the answer to the first press is sent once", async () => {
  const { flow, page, endpoints } = await admitted();
  const started = later<AttemptAccess>();
  endpoints.start.mockReturnValueOnce(started.answer);
  void flow.startAttempt();
  await settle();
  void flow.startAttempt();
  await settle();
  expect(endpoints.start).toHaveBeenCalledTimes(1);
  started.give(ok(ACCESS));
  await settle();
  expect(page()).toBe("attempt");
});

/** platform/candidate-interface#Start after the end of admission */
test("a Start after the end of admission says that the examination no longer admits candidates", async () => {
  const { flow, page, endpoints, token } = await admitted();
  endpoints.start.mockResolvedValueOnce(refused(409, "admission_closed"));
  await flow.startAttempt();
  expect(page()).toBe("admissionOver");
  expect(token()).toBeUndefined();
});

/** platform/candidate-interface#Start during a suspension of the examination */
test("a Start during a suspension says so until the entry reads that the examination goes on, and starts the attempt then", async () => {
  const { flow, views, endpoints } = await admitted();
  endpoints.start
    .mockResolvedValueOnce(refused(409, "examination_suspended"))
    .mockResolvedValueOnce(ok(ACCESS));
  const resumed = later<CandidateEntry>();
  endpoints.follow.mockReturnValueOnce(resumed.answer);
  void flow.startAttempt("K7M2QY");
  await settle();
  const typed = { ...startOf(ADMITTED), startCode: "K7M2QY" };
  expect(views.at(-1)).toEqual({
    ...typed,
    entry: { ...ADMITTED, examination_suspended: true },
  });
  resumed.give(ok(ADMITTED));
  await settle();
  expect(views.at(-1)).toEqual(typed);
  await flow.startAttempt("K7M2QY");
  expect(views.at(-1)).toEqual({ page: "attempt", access: ACCESS });
});

test("a Start during a suspension takes back the refusal of the start code typed before", async () => {
  const { flow, views, endpoints } = await admitted();
  endpoints.start
    .mockResolvedValueOnce(refused(422, "start_code_wrong"))
    .mockResolvedValueOnce(refused(409, "examination_suspended"));
  void flow.startAttempt("K7M2QX");
  await settle();
  expect(views.at(-1)).toMatchObject({ refusal: "startCodeWrong" });
  void flow.startAttempt("K7M2QY");
  await settle();
  expect(views.at(-1)).toMatchObject({
    entry: { examination_suspended: true },
    startCode: "K7M2QY",
    refusal: undefined,
  });
});

/** platform/candidate-interface#Entry changed beside a typed start code */
test("a start code typed stays as the entry changes around it", async () => {
  const { flow, views, endpoints } = await admitted();
  const changed = later<CandidateEntry>();
  endpoints.start.mockResolvedValueOnce(refused(422, "start_code_wrong"));
  endpoints.follow.mockReturnValueOnce(changed.answer);
  void flow.startAttempt("K7M2QY");
  await settle();
  const moved = { ...ADMITTED, room: "Bandung 2" };
  changed.give(ok(moved));
  await settle();
  expect(views.at(-1)).toEqual({ ...startOf(moved), startCode: "K7M2QY" });
});

/**
 * platform/candidate-interface#Start that the kernel refuses
 * platform/candidate-interface#Candidate whose parts nobody entered
 */
test.for([
  ["examination_settings_refused", "notStarted"],
  ["nothing_presented", "nothingPresented"],
] as const)(
  "a Start refused with %s keeps the start page, says why, and offers Start again",
  async ([code, refusal]) => {
    const { flow, views, endpoints, token } = await admitted();
    endpoints.start
      .mockResolvedValueOnce(refused(409, code))
      .mockResolvedValueOnce(ok(ACCESS));
    void flow.startAttempt();
    await settle();
    expect(views.at(-1)).toEqual({ ...startOf(ADMITTED), refusal });
    expect(token()).toBe("ent_secret");
    await flow.startAttempt();
    expect(views.at(-1)).toEqual({ page: "attempt", access: ACCESS });
  },
);

/** platform/candidate-interface#Code left empty */
test("Start pressed without the start code says that the code is not the one announced", async () => {
  const { flow, views, endpoints } = await admitted();
  endpoints.start.mockResolvedValueOnce(refused(422, "invalid_request"));
  void flow.startAttempt("");
  await settle();
  expect(views.at(-1)).toEqual({
    ...startOf(ADMITTED),
    refusal: "startCodeWrong",
    startCode: "",
  });
});

/** platform/candidate-interface#Code mistyped */
test("a start code refused keeps the code typed and says whether it is wrong or not yet released", async () => {
  const { flow, views, endpoints } = await admitted();
  endpoints.start
    .mockResolvedValueOnce(refused(422, "start_code_wrong"))
    .mockResolvedValueOnce(refused(409, "start_code_not_released"))
    .mockResolvedValueOnce(ok(ACCESS));
  void flow.startAttempt("K7M2QY");
  await settle();
  expect(endpoints.start).toHaveBeenLastCalledWith(
    "ent_secret",
    expect.any(AbortSignal),
    "K7M2QY",
  );
  expect(views.at(-1)).toEqual({
    ...startOf(ADMITTED),
    refusal: "startCodeWrong",
    startCode: "K7M2QY",
  });
  void flow.startAttempt("K7M2QX");
  await settle();
  expect(views.at(-1)).toEqual({
    ...startOf(ADMITTED),
    refusal: "startCodeNotReleased",
    startCode: "K7M2QX",
  });
  await flow.startAttempt("K7M2QX");
  expect(views.at(-1)).toEqual({ page: "attempt", access: ACCESS });
});

/** platform/candidate-interface#Start while the service is suspended */
test("a Start while the organisation is suspended keeps the start page, which says so, and starts the attempt once it is not", async () => {
  const { flow, views, endpoints, token } = await admitted();
  endpoints.start
    .mockResolvedValueOnce(refused(403, "organization_suspended"))
    .mockResolvedValueOnce(ok(ACCESS));
  void flow.startAttempt();
  await settle();
  expect(views.at(-1)).toEqual({
    ...startOf(ADMITTED),
    refusal: "serviceSuspended",
  });
  expect(token()).toBe("ent_secret");
  await flow.startAttempt();
  expect(views.at(-1)).toEqual({ page: "attempt", access: ACCESS });
});

/** platform/candidate-interface#Session moved while its candidates wait to start */
test("a Start before the hours their room was moved to is answered with when it begins, and the code is asked for again", async () => {
  const { flow, views, endpoints, token } = await admitted();
  const opensAt = "2027-01-11T13:00:00Z";
  endpoints.start.mockResolvedValueOnce(
    refused(409, "examination_not_open", {
      opens_at: opensAt,
      room: "Bandung 2",
    }),
  );
  await flow.startAttempt();
  expect(views.at(-1)).toEqual({
    ...ASKING,
    refusal: { reason: "notOpen", opensAt, room: "Bandung 2" },
  });
  expect(token()).toBeUndefined();
});

/** platform/candidate-interface#Start after a withdrawal */
test("a Start whose entry token is refused says how the token ended, or that the entry waits elsewhere where a later access code replaced it", async () => {
  const ends = [
    [ok(REFUSED), "refused"],
    [ok({ ...REFUSED, admission_closed: true }), "admissionOver"],
    [ok(REPLACED), "waitingElsewhere"],
    [refused(401, "unauthenticated"), "entry"],
  ] as const;
  for (const [answer, page] of ends) {
    const held = await admitted();
    held.endpoints.start.mockResolvedValueOnce(refused(401, "unauthenticated"));
    held.endpoints.follow.mockResolvedValueOnce(answer);
    await held.flow.startAttempt();
    expect(held.page()).toBe(page);
    expect(held.token()).toBeUndefined();
  }
});

/** platform/candidate-interface#Moved to another examination before Start */
test("a candidate moved while the start page is open reads where to on the entry page, in their language, also where they had entered elsewhere since", async () => {
  for (const ended of ["refused", "replaced"] as const) {
    const held = tab("ent_secret");
    held.endpoints.follow
      .mockResolvedValueOnce(ok(ADMITTED))
      .mockResolvedValueOnce(ok({ ...REFUSED, ended, moved_to: MOVED_TO }));
    await held.flow.start();
    expect(held.views.at(-1)).toEqual({
      ...ASKING,
      refusal: {
        reason: "moved",
        title: MOVED_TO.title,
        opensAt: MOVED_TO.opens_at,
      },
    });
    expect(held.languages.at(-1)).toEqual(["id"]);
    expect(held.token()).toBeUndefined();
  }
});

/** platform/candidate-interface#Start whose answer is lost */
test("a Start that was carried out and not answered shows the attempt it began, with no other press", async () => {
  const { flow, endpoints, page } = await admitted();
  endpoints.start.mockResolvedValueOnce(refused(0));
  endpoints.follow.mockImplementation((_, seen) =>
    seen === undefined ? Promise.resolve(ok(TAKING)) : unanswered(),
  );
  endpoints.attemptAccess.mockResolvedValueOnce(ok(ACCESS));
  void flow.startAttempt();
  await settle();
  expect(page()).toBe("attempt");
});

/** platform/candidate-interface#Attempt begun in a duplicate of the tab */
test("the start page leaves an attempt that a duplicate of its tab began there", async () => {
  const { flow, views, endpoints } = tab("ent_secret");
  endpoints.follow
    .mockResolvedValueOnce(ok(ADMITTED))
    .mockResolvedValueOnce(ok(TAKING));
  void flow.start();
  await vi.advanceTimersByTimeAsync(1000);
  expect(endpoints.follow).toHaveBeenCalledTimes(3);
  expect(endpoints.attemptAccess).not.toHaveBeenCalled();
  expect(views).toEqual([startOf(ADMITTED)]);
});

test("a Start that is not answered keeps the start page", async () => {
  const unanswered = await admitted();
  unanswered.endpoints.start.mockResolvedValueOnce(refused(0));
  void unanswered.flow.startAttempt();
  await settle();
  expect(unanswered.views.at(-1)).toEqual({
    ...startOf(ADMITTED),
    refusal: "unavailable",
  });
});
