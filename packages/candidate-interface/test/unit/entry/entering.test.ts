/** An access code entered, and the entry token the tab keeps for it. */
import type { Entered } from "@provatia/platform-client";
import { timeZoneName } from "@provatia/player-components/time-zone";
import { expect, onTestFinished, test, vi } from "vitest";

import { askTime } from "../../../src/entry/accepted-code/ask-time.ts";
import { shownSoon, shownWait } from "../../../src/entry/accepted-code/turn.ts";
import { enter } from "../../../src/entry/api.ts";
import { platformNow } from "../../../src/entry/platform-clock.ts";
import { ENGLISH } from "../../../src/locales/first/english.ts";
import { INDONESIAN } from "../../../src/locales/first/indonesian.ts";
import {
  ASKING,
  CHECKING,
  entered,
  later,
  ok,
  REFUSED,
  refused,
  settle,
  swallowRequests,
  tab,
  useFlowTimers,
  WAITING,
} from "./support.ts";

vi.mock("../../../src/entry/platform-clock.ts", { spy: true });
vi.mock("../../../src/entry/accepted-code/ask-time.ts", () => ({
  askTime: vi.fn(() => Promise.resolve(true)),
}));

useFlowTimers();

test("a tab without an entry token asks for an access code", async () => {
  const { flow, views, endpoints } = tab();
  await flow.start();
  expect(views).toEqual([ASKING]);
  expect(endpoints.follow).not.toHaveBeenCalled();
});

test("a tab with an entry token shows the page of its entry", async () => {
  const { flow, views, endpoints, languages } = tab("ent_secret");
  endpoints.follow.mockResolvedValueOnce(ok(WAITING));
  void flow.start();
  await settle();
  expect(views).toEqual([
    { page: "waiting", entry: WAITING, isOffline: false },
  ]);
  expect(languages).toEqual([["id"]]);
  expect(
    endpoints.follow.mock.calls.map(([token, seen]) => [token, seen]),
  ).toEqual([
    ["ent_secret", undefined],
    ["ent_secret", WAITING],
  ]);
});

/** platform/candidate-interface#Files missing for a while */
test("an accepted code whose next steps do not load says that the page could not be loaded, keeps the entry token, and goes on once they load", async () => {
  const { flow, endpoints, loadEntered, views, token } = tab();
  loadEntered.mockResolvedValue(undefined);
  endpoints.enter.mockResolvedValueOnce(entered(WAITING));
  await flow.enter("7K3M-9QX2-T4HW");
  expect(views).toEqual([CHECKING, { page: "unanswered" }]);
  expect(token()).toBe("ent_secret");
  expect(endpoints.follow).not.toHaveBeenCalled();

  loadEntered.mockReset();
  await vi.advanceTimersByTimeAsync(30_000);
  expect(views.at(-1)).toMatchObject({ page: "waiting" });
});

test("a page whose next steps do not load does not go on once another access code is entered", async () => {
  const { flow, endpoints, loadEntered, views } = tab("ent_secret");
  loadEntered.mockResolvedValue(undefined);
  endpoints.follow.mockResolvedValueOnce(ok(WAITING));
  await flow.start();
  expect(views).toEqual([{ page: "unanswered" }]);
  await flow.enter("7K3M");
  await vi.advanceTimersByTimeAsync(30_000);
  expect(endpoints.follow).toHaveBeenCalledTimes(1);
});

test("the entry page a refused candidate goes back to is in no candidate's language", async () => {
  const { flow, page, endpoints, languages } = tab("ent_secret");
  endpoints.follow.mockResolvedValueOnce(ok(REFUSED));
  await flow.start();
  expect(page()).toBe("refused");
  expect(languages.at(-1)).toEqual(["id"]);
  flow.ask();
  expect(page()).toBe("entry");
  expect(languages.at(-1)).toEqual([]);
});

test("an entry token the platform refuses is forgotten, and an access code asked for", async () => {
  const { flow, page, endpoints, token, languages } = tab("ent_old");
  endpoints.follow.mockResolvedValueOnce(refused(401, "unauthenticated"));
  await flow.start();
  expect(page()).toBe("entry");
  expect(token()).toBeUndefined();
  expect(languages.at(-1)).toEqual([]);
});

test("a tab whose entry is not answered for keeps its token, and asks again at a press", async () => {
  const { flow, page, endpoints, token } = tab("ent_secret");
  endpoints.follow.mockResolvedValueOnce(refused(0));
  await flow.start();
  expect(page()).toBe("unanswered");
  expect(token()).toBe("ent_secret");

  endpoints.follow.mockResolvedValueOnce(ok(WAITING));
  void flow.retry();
  await settle();
  expect(page()).toBe("waiting");
});

/**
 * platform/safe-exam-browser#Code entered in an ordinary browser
 * platform/candidate-interface#Moved to another examination
 * platform/candidate-interface#Attempt ended by an invigilator
 * platform/candidate-interface#Entry withdrawn
 */
test("each refusal of an access code has its reason", async () => {
  const opensAt = "2027-01-11T08:00:00Z";
  const reasons = [
    [refused(422, "unknown_access_code"), { reason: "unknownCode" }],
    [refused(422, "invalid_request"), { reason: "unknownCode" }],
    [refused(409, "entry_withdrawn"), { reason: "withdrawn" }],
    [refused(409, "attempt_limit_reached"), { reason: "noAttemptLeft" }],
    [refused(409, "attempt_terminated"), { reason: "terminated" }],
    [
      refused(409, "examination_not_open", {
        opens_at: opensAt,
        room: "Lab 2",
      }),
      { reason: "notOpen", opensAt, room: "Lab 2" },
    ],
    [
      refused(409, "entry_moved", {
        examination_title: "Mars, make-up",
        opens_at: opensAt,
      }),
      { reason: "moved", title: "Mars, make-up", opensAt },
    ],
    [refused(503, "temporarily_unavailable"), { reason: "unavailable" }],
    [refused(0), { reason: "unavailable" }],
    [
      refused(403, "safe_exam_browser_required", {
        configuration: "https://platform.example/v1/c/1",
      }),
      { reason: "safeExamBrowser", opening: "sebs://platform.example/v1/c/1" },
    ],
    [
      refused(403, "safe_exam_browser_required", {
        configuration: "http://127.0.0.1:8082/v1/c/1",
      }),
      { reason: "safeExamBrowser", opening: "seb://127.0.0.1:8082/v1/c/1" },
    ],
    [refused(403, "safe_exam_browser_required"), { reason: "otherVersion" }],
  ] as const;
  for (const [answer, refusal] of reasons) {
    const { flow, views, endpoints, token } = tab();
    endpoints.enter.mockResolvedValueOnce(answer);
    await flow.enter("7K3M-9QX2-T4HW");
    expect(views).toEqual([CHECKING, { ...ASKING, refusal }]);
    expect(token()).toBeUndefined();
  }
});

/** platform/candidate-interface#Code of a later session */
test("whoever enters the code of a later session reads when it begins, and in which room", () => {
  vi.setSystemTime(new Date(2027, 0, 16, 8));
  const opensAt = new Date(2027, 0, 16, 13).toISOString();
  expect([
    ENGLISH.entry.notOpen(shownSoon(opensAt, "en"), "Bandung 2"),
    INDONESIAN.entry.notOpen(shownSoon(opensAt, "id"), "Bandung 2"),
  ]).toEqual([
    `Your turn is from 13:00 ${timeZoneName("en")}, in the room Bandung 2. Enter the code again then.`,
    `Giliran Anda mulai 13.00 ${timeZoneName("id")}, di ruang Bandung 2. Masukkan kodenya lagi saat itu.`,
  ]);
  expect(shownSoon(new Date(2027, 0, 17, 9).toISOString(), "en")).toBe(
    `Jan 17, 2027, 09:00 ${timeZoneName("en")}`,
  );
});

test("a code for a later turn, whose next steps do not load, can be tried again", async () => {
  const { flow, endpoints, loadEntered, views } = tab();
  loadEntered.mockResolvedValue(undefined);
  endpoints.enter.mockResolvedValueOnce(
    refused(409, "examination_not_open", { opens_at: "2027-01-16T06:00:00Z" }),
  );
  await flow.enter("7K3M-9QX2-T4HW");
  expect(views).toEqual([
    CHECKING,
    { ...ASKING, refusal: { reason: "unavailable" } },
  ]);
});

test("the wait for a turn is told in its two longest units, in both languages", () => {
  expect(
    [0, 1, 20, 95, 300, 2879, 5760].map((minutes) => shownWait(minutes, "en")),
  ).toEqual([
    "now",
    "in 1 minute",
    "in 20 minutes",
    "in 1 hour 35 minutes",
    "in 5 hours",
    "in 1 day 23 hours",
    "in 4 days",
  ]);
  expect([0, 95].map((minutes) => shownWait(minutes, "id"))).toEqual([
    "sekarang",
    "dalam 1 jam 35 menit",
  ]);
});

/** platform/candidate-interface#Examination put off while the page slept */
test("a page shown again before the opening time it told asks for it anew, and keeps it where nothing answers", async () => {
  vi.setSystemTime("2027-01-11T07:30:00Z");
  const { flow, views, endpoints, schedule } = tab();
  const showAgain = async () => {
    schedule.mock.lastCall?.[1]();
    await settle();
  };
  const openingAt = (opensAt: string) => {
    endpoints.enter.mockResolvedValueOnce(
      refused(409, "examination_not_open", { opens_at: opensAt }),
    );
    return { ...ASKING, refusal: { reason: "notOpen", opensAt } };
  };
  const told = openingAt("2027-01-11T08:00:00Z");
  await flow.enter("7K3M-9QX2-T4HW");
  await settle();
  endpoints.enter.mockResolvedValueOnce(refused(0));
  await showAgain();
  expect(views).toEqual([CHECKING, told]);

  const putOff = openingAt("2027-01-11T09:00:00Z");
  await showAgain();
  expect(views.at(-1)).toEqual(putOff);

  // Entered from then on, the candidate may sit at another computer.
  vi.setSystemTime("2027-01-11T09:00:00Z");
  await showAgain();
  expect(endpoints.enter).toHaveBeenCalledTimes(3);
});

/** platform/candidate-interface#Device whose clock is wrong */
test("a page on a device whose clock is past the opening time asks for it anew until it has come by the platform's", async () => {
  vi.setSystemTime("2027-01-11T10:30:00Z");
  const now = vi.mocked(platformNow);
  onTestFinished(() => {
    now.mockReset();
  });
  now.mockReturnValue(Date.parse("2027-01-11T07:30:00Z"));
  const { flow, endpoints, schedule } = tab();
  endpoints.enter.mockResolvedValue(
    refused(409, "examination_not_open", { opens_at: "2027-01-11T08:00:00Z" }),
  );
  await flow.enter("7K3M-9QX2-T4HW");
  await settle();
  schedule.mock.lastCall?.[1]();
  await settle();
  expect(endpoints.enter).toHaveBeenCalledTimes(2);
  now.mockReturnValue(Date.parse("2027-01-11T08:00:00Z"));
  schedule.mock.lastCall?.[1]();
  await settle();
  expect(endpoints.enter).toHaveBeenCalledTimes(2);
});

/** platform/candidate-interface#Clock set right before a turn */
test("a page whose clock was set past the opening time asks the platform for its time, and then for the opening time anew", async () => {
  const now = vi.mocked(platformNow);
  onTestFinished(() => {
    now.mockReset();
  });
  now.mockReturnValue(Date.parse("2027-01-11T06:25:00Z"));
  const { flow, endpoints, schedule } = tab();
  endpoints.enter.mockResolvedValue(
    refused(409, "examination_not_open", { opens_at: "2027-01-11T08:00:00Z" }),
  );
  await flow.enter("7K3M-9QX2-T4HW");
  await settle();
  now.mockReturnValue(Date.parse("2027-01-11T09:25:00Z"));
  vi.mocked(askTime).mockImplementationOnce(() => {
    now.mockReturnValue(Date.parse("2027-01-11T06:25:00Z"));
    return Promise.resolve(true);
  });
  schedule.mock.lastCall?.[1]();
  await settle();
  expect(endpoints.enter).toHaveBeenCalledTimes(2);
});

/** platform/candidate-interface#Entry that is not answered */
test("a candidate whose access code gets no answer for 30 seconds is told that it could not be checked", async () => {
  const { flow, views, endpoints } = tab();
  endpoints.enter.mockImplementation(enter);
  const sent = swallowRequests();
  void flow.enter("7K3M-9QX2-T4HW");
  await vi.advanceTimersByTimeAsync(29_999);
  expect(sent).toEqual(["/v1/entry"]);
  expect(views).toEqual([CHECKING]);
  await vi.advanceTimersByTimeAsync(1);
  expect(views.at(-1)).toEqual({
    ...ASKING,
    refusal: { reason: "unavailable" },
  });
});

test("an access code that is not whole is not sent, and what it lacks is told", async () => {
  const { flow, views, endpoints } = tab();
  await flow.enter("  ");
  await flow.enter("7K3M-9QX2-T4");
  expect(views).toEqual([
    { ...ASKING, refusal: { reason: "incomplete", missing: 12 } },
    { ...ASKING, refusal: { reason: "incomplete", missing: 2 } },
  ]);
  expect(endpoints.enter).not.toHaveBeenCalled();
});

test("an access code is sent as its symbols alone", async () => {
  const { flow, endpoints } = tab();
  endpoints.enter.mockResolvedValueOnce(refused(0));
  await flow.enter("7k3m-9qx2 t4hw");
  expect(endpoints.enter.mock.calls[0]?.[0]).toBe("7K3M9QX2T4HW");
});

test("a code entered after the end of admission says so, and leaves no token", async () => {
  for (const state of ["absent", "refused", "completed"] as const) {
    const { flow, views, endpoints, token } = tab();
    endpoints.enter.mockResolvedValueOnce(
      entered({ ...WAITING, state, admission_closed: true }),
    );
    await flow.enter("7K3M-9QX2-T4HW");
    expect(views).toEqual([CHECKING, { page: "admissionOver" }]);
    expect(token()).toBeUndefined();
  }
});

/** platform/candidate-interface#Enter pressed behind the last symbol */
test("an access code entered again before its answer is sent once, and again once it was refused", async () => {
  const { flow, page, endpoints, token, views } = tab();
  const first = later<Entered>();
  endpoints.enter
    .mockReturnValueOnce(first.answer)
    .mockResolvedValueOnce(entered(WAITING));
  void flow.start("7K3M9QX2T4HW");
  void flow.enter("7K3M-9QX2-T4HW");
  await settle();
  expect(endpoints.enter).toHaveBeenCalledTimes(1);
  expect(views).toEqual([CHECKING]);
  first.give(refused(0));
  await settle();
  expect(page()).toBe("entry");
  void flow.enter("7K3M-9QX2-T4HW");
  await settle();
  expect(page()).toBe("waiting");
  expect(token()).toBe("ent_secret");
});

test("an access code corrected before the answer to the one before is the one that waits", async () => {
  const { flow, page, endpoints, token } = tab();
  const first = later<Entered>();
  endpoints.enter
    .mockReturnValueOnce(first.answer)
    .mockResolvedValueOnce(
      ok({ entry_token: "ent_later", candidate_entry: WAITING }),
    );
  void flow.enter("7K3M-9QX2-T4HV");
  void flow.enter("7K3M-9QX2-T4HW");
  await settle();
  first.give(entered(WAITING));
  await settle();
  expect(page()).toBe("waiting");
  expect(token()).toBe("ent_later");
});
