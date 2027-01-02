import type { CandidateEntry } from "@provatia/platform-client";
import { timeZoneName } from "@provatia/player-components/time-zone";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import {
  aboutTime,
  allowed,
  awaitedBy,
  mayLeave,
  toldOffline,
  whatFollows,
} from "../../../src/entry/accepted-code/told.ts";
import { platformNow } from "../../../src/entry/platform-clock.ts";
import { ATTEMPT_STRINGS } from "../../../src/locales/attempt.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { WAITING } from "../../entry.ts";

vi.mock("../../../src/entry/platform-clock.ts", { spy: true });

const WORDS = ATTEMPT_STRINGS.en;

/** What the time zone of this computer is called, in each language. */
const ZONE = timeZoneName("en");
const ZONA = timeZoneName("id");

/** 16 January 2027 at `hour`:`minute`, on the clock of this computer. */
function at(hour: number, minute = 0): string {
  return new Date(2027, 0, 16, hour, minute).toISOString();
}

/** An entry that may start until 08:30, in an examination open until 17:00. */
const ENTRY = {
  ...WAITING,
  closes_at: at(8, 30),
  examination_closes_at: at(17),
};

beforeEach(() => {
  vi.useFakeTimers({ now: new Date(2027, 0, 16, 8), toFake: ["Date"] });
});

afterEach(() => {
  vi.mocked(platformNow).mockReset();
  vi.useRealTimers();
});

/**
 * platform/candidate-interface#Time, questions, and the last start
 * platform/candidate-interface#Hours beside a clock of another zone
 */
test("before the start a candidate reads their time, their questions, and until when they may start", () => {
  const entry = { ...ENTRY, maximum_seconds: 6_750, questions: 110 };
  expect(allowed(entry, "id")).toEqual([
    ["Waktu", "112,5 menit"],
    ["Soal", "110"],
    ["Mulai paling lambat", `08.30 ${ZONA}`],
  ]);
  expect(aboutTime(entry, "id")).toEqual([ATTEMPT_STRINGS.id.fromStart]);
});

/** platform/results-release#Told what a score asks for */
test("before the start a candidate reads what each score asks for", () => {
  const entry = {
    ...ENTRY,
    to_pass: [
      { identifier: "SCORE", maximum: 100, pass_score: 60 },
      {
        identifier: "S2",
        label: "Mathematics",
        maximum: 10,
        pass_score: 6,
      },
    ],
  };
  expect(allowed(entry, "en")[0]).toEqual([
    "To pass, at least",
    "Score 60 of 100 and Mathematics 6 of 10",
  ]);
  expect(allowed(entry, "id")[0]).toEqual([
    "Batas lulus",
    "Skor 60 dari 100 dan Mathematics 6 dari 10",
  ]);
});

/**
 * platform/candidate-interface#Wrong answers that cost points in one part
 * platform/candidate-interface#Unanswered questions that cost points
 * platform/candidate-interface#Unanswered questions that may cost points
 */
test("before the start a candidate reads where a wrong answer can cost points, and whether no answer can", () => {
  type Penalty = NonNullable<CandidateEntry["penalty"]>;
  const told = (
    sections: readonly string[],
    noAnswer: Penalty["no_answer"],
    wrongAnswer: Penalty["wrong_answer"] = "points",
  ) => {
    const costs = { wrong_answer: wrongAnswer, no_answer: noAnswer };
    const entry = { ...ENTRY, penalty: { ...costs, sections } };
    return [allowed(entry, "en")[0], allowed(entry, "id")[0]];
  };
  expect(told(["Verbal"], "nothing")).toEqual([
    [
      "Wrong answers",
      "Can take points away in Verbal. A question left unanswered takes none.",
    ],
    [
      "Jawaban salah",
      "Bisa mengurangi poin di Verbal. Soal yang tidak dijawab tidak mengurangi poin.",
    ],
  ]);
  expect(told([], "not_shown", "not_shown")).toEqual([
    ["Wrong answers", "Can take points away."],
    ["Jawaban salah", "Bisa mengurangi poin."],
  ]);
  expect(told([], "points")).toEqual([
    [
      "Wrong answers",
      "Can take points away. A question left unanswered can take points away too.",
    ],
    [
      "Jawaban salah",
      "Bisa mengurangi poin. Soal yang tidak dijawab juga bisa mengurangi poin.",
    ],
  ]);
  for (const noAnswer of ["points", "not_shown"] as const) {
    expect(told([], noAnswer, "nothing")).toEqual([
      ["Unanswered questions", "Can take points away."],
      ["Soal tidak dijawab", "Bisa mengurangi poin."],
    ]);
  }
});

test("what the kernel did not tell in time is left out, and a start on another day has its date", () => {
  const tomorrow = new Date(2027, 0, 17, 8, 30).toISOString();
  expect(allowed({ ...ENTRY, closes_at: tomorrow }, "en")).toEqual([
    [WORDS.startBy, `Jan 17, 2027, 08:30 ${ZONE}`],
  ]);
});

/** platform/candidate-interface#Paused before the start */
test("until when a candidate may start is told once the examination is not paused", () => {
  const entry = { ...ENTRY, closes_at: at(10) };
  expect(allowed({ ...entry, examination_suspended: true }, "en")).toEqual([]);
  expect(allowed({ ...entry, closes_at: at(10, 20) }, "en")).toEqual([
    [WORDS.startBy, `10:20 ${ZONE}`],
  ]);
});

/**
 * platform/candidate-interface#Everyone stops at one time
 * platform/candidate-interface#Test without a time limit
 */
test("a candidate who starts late reads when everyone stops, and of a time of their own only where there is one", () => {
  const entry = { ...ENTRY, ends_at: at(12, 30) };
  expect(aboutTime({ ...entry, maximum_seconds: 3_600 }, "en")).toEqual([
    WORDS.fromStart,
    WORDS.everyoneStops(`12:30 ${ZONE}`),
  ]);
  expect(aboutTime(entry, "en")).toEqual([
    WORDS.begins,
    WORDS.everyoneStops(`12:30 ${ZONE}`),
  ]);
});

/** platform/candidate-interface#Time limit of some parts alone */
test("where some parts have no time limit, a candidate reads how long the others are, and not that their time begins at Start", () => {
  const entry = { ...ENTRY, limited_parts_seconds: 8_280 };
  const time = (language: "en" | "id") => allowed(entry, language)[0];
  expect(time("en")).toEqual([
    "Time",
    "138 minutes, and parts without a time limit",
  ]);
  expect(time("id")).toEqual([
    "Waktu",
    "138 menit, ditambah bagian tanpa batas waktu",
  ]);
  expect(aboutTime(entry, "en")).toEqual([WORDS.begins]);
});

/**
 * platform/candidate-interface#Parts that follow the clock
 * platform/candidate-interface#Second part without a title
 */
test("where the parts follow the clock, their times stand in place of a time that begins at Start", () => {
  const entry = {
    ...ENTRY,
    part_schedule: [
      { test_part: "p1", title: "Reading", opens_at: at(8), closes_at: at(9) },
      { test_part: "p2", opens_at: at(9), closes_at: at(9, 45) },
    ],
  };
  expect(allowed(entry, "en")).toEqual([
    ["Reading", `08:00 – 09:00 ${ZONE}`],
    ["Part 2", `09:00 – 09:45 ${ZONE}`],
    [WORDS.startBy, `08:30 ${ZONE}`],
  ]);
  expect(aboutTime(entry, "en")).toEqual([WORDS.byTheClock]);
});

/** platform/candidate-interface#Second attempt of a ranked examination */
test("where there are several attempts, the page says which one this is and which one the rank counts", () => {
  const entry = {
    ...ENTRY,
    attempts: 1,
    attempt_limit: 3,
    ranked_attempt: "last",
  } as const;
  expect(allowed(entry, "en").at(-1)).toEqual([
    WORDS.attempt,
    WORDS.attemptOf(2, 3),
  ]);
  expect(aboutTime(entry, "en")).toContain(WORDS.ranked.last);
  expect(aboutTime({ ...entry, attempt_limit: 1 }, "en")).toEqual([
    WORDS.begins,
  ]);
});

/** The page of the attempt of `entry` that its candidate ended. */
function ended(entry: typeof ENTRY & object) {
  return { page: "end", end: "ended", allSaved: true, entry } as const;
}

/**
 * platform/candidate-interface#Attempt ended by the candidate
 * platform/candidate-interface#Result told by the institution
 */
test("after the end a candidate reads that the result comes after the close, and when that is due", () => {
  const words = ATTEMPT_STRINGS.id;
  const closes = `Sabtu, 16 Januari 2027 pukul 17.00 ${ZONA}`;
  expect(whatFollows(ended(ENTRY), "id")).toEqual([
    `Hasil Anda ada di sini setelah dirilis, sesudah ujian ditutup. Penutupannya dijadwalkan ${closes}. Masukkan kode yang sama.`,
    words.mayClose,
  ]);
  const read = "score_responses_and_solutions" as const;
  expect(whatFollows(ended({ ...ENTRY, candidates_read: read }), "id")).toEqual(
    [words.readLater(true, closes), words.mayClose],
  );
  vi.setSystemTime(new Date(2027, 0, 16, 18));
  expect(whatFollows(ended(ENTRY), "id")).toEqual([
    words.readLater(false, undefined),
    words.mayClose,
  ]);
  const nothing = { ...ENTRY, candidates_read: "nothing" } as const;
  expect(whatFollows(ended(nothing), "id")).toEqual([
    words.toldLater,
    words.mayClose,
  ]);
});

/** platform/candidate-interface#Solutions after the close */
test("beside a result released at once stands when the solutions are, until they are there", () => {
  const entry = {
    ...ENTRY,
    candidates_read: "score_responses_and_solutions",
    solutions_shown: "at_close",
  } as const;
  const view = { ...ended(entry), result: "awaited" } as const;
  const closes = `Saturday, January 16, 2027 at 17:00 ${ZONE}`;
  expect(whatFollows(view, "en")).toEqual([
    `The solutions are here once the examination has closed, which is due on ${closes}. Enter the same code.`,
  ]);
  const atOnce = { ...entry, solutions_shown: "at_completion" } as const;
  expect(whatFollows({ ...view, entry: atOnce }, "en")).toEqual([]);
});

/**
 * platform/safe-exam-browser#Browser left at the end
 * platform/safe-exam-browser#Choice still open
 */
test("the end page offers to leave Safe Exam Browser however the attempt ended, once no result is left to choose", () => {
  const entry = { ...ENTRY, safe_exam_browser: true };
  const outcomes = {
    attempt: "att_1",
    examination_title: "Mars",
    completed_at: at(9),
    status: "final",
    cut_short: false,
    terminated: false,
    outcomes: [],
  } as const;
  for (const allSaved of [false, true]) {
    const view = { ...ended(entry), allSaved };
    expect(mayLeave(view)).toBe(true);
    expect(mayLeave({ ...view, result: "awaited" })).toBe(true);
    expect(mayLeave(ended(ENTRY))).toBe(false);
    const cancelling = {
      ...view,
      entry: { ...entry, candidates_may_cancel: true },
    };
    expect(mayLeave({ ...cancelling, result: "awaited" })).toBe(false);
    expect(mayLeave({ ...cancelling, choice: outcomes })).toBe(false);
    expect(mayLeave({ ...cancelling, chosen: "cancelled" })).toBe(true);
    // One cancelled before stays so, and may be kept from anywhere.
    const reopened = {
      ...cancelling.entry,
      result_choice: "reopened",
    } as const;
    const offered = { ...cancelling, entry: reopened, choice: outcomes };
    expect(mayLeave(offered)).toBe(true);
  }
});

/** platform/candidate-interface#Waiting to go on */
test("whoever waits to go on reads first that their time goes on, where a limit has it do so and nobody paused everyone", () => {
  const { waiting } = ENGLISH;
  const open = { ...ENTRY, attempt_open: true };
  const part = { test_part: "p1", opens_at: at(8), closes_at: at(9) };
  for (const limit of [
    { maximum_seconds: 6_750 },
    { limited_parts_seconds: 1_800 },
    { ends_at: at(10) },
    { part_schedule: [part] },
  ]) {
    expect(awaitedBy({ ...open, ...limit }, ENGLISH)).toBe(
      `${waiting.timeGoesOn} ${waiting.resumes}`,
    );
    const paused = { ...open, ...limit, examination_suspended: true };
    expect(awaitedBy(paused, ENGLISH)).toBe(waiting.resumes);
    expect(awaitedBy({ ...ENTRY, ...limit }, ENGLISH)).toBe(
      waiting.explanation,
    );
  }
  expect(awaitedBy(open, ENGLISH)).toBe(waiting.resumes);
});

/** platform/candidate-interface#Last start that passes without a connection */
test("a page without an answer says that the place is kept until the last start, and nothing of it after that, but to whoever has started", () => {
  const { waiting } = INDONESIAN;
  const locale = { language: "id", strings: INDONESIAN } as const;
  const open = { ...ENTRY, attempt_open: true };
  expect(toldOffline(ENTRY, locale)).toBe(waiting.offline(`08.30 ${ZONA}`));
  expect(toldOffline(open, locale)).toBe(waiting.offline());
  vi.setSystemTime(new Date(2027, 0, 16, 8, 30));
  expect(toldOffline(ENTRY, locale)).toBe(waiting.offlineLate);
  expect(toldOffline(open, locale)).toBe(waiting.offline());
});

/** platform/candidate-interface#Attempts left */
test("a candidate with attempts left reads how many and until when, and one whom staff ended does not", () => {
  const left = ATTEMPT_STRINGS.en.attemptsLeft(1, `08:30 ${ZONE}`);
  const entry = { ...ENTRY, attempt_limit: 2 };
  expect(whatFollows(ended(entry), "en")).toContain(left);
  expect(
    whatFollows({ ...ended(entry), end: "terminated" }, "en"),
  ).not.toContain(left);
  const closed = {
    ...entry,
    examination_state: "closed",
    admission_closed: true,
  } as const;
  expect(whatFollows(ended(closed), "en")).toEqual([
    WORDS.readLater(false, undefined),
    WORDS.mayClose,
  ]);
  const made = { ...entry, state: "completed", attempts: 2 } as const;
  expect(whatFollows(ended(made), "en")).not.toContain(
    ATTEMPT_STRINGS.en.attemptsLeft(0, `08:30 ${ZONE}`),
  );
  vi.setSystemTime(new Date(2027, 0, 16, 9));
  expect(whatFollows(ended(entry), "en")).not.toContain(left);
});

/** platform/candidate-interface#Device whose clock is wrong */
test("a device whose clock is a day ahead tells the attempts left, and the hours of today, by the platform's clock", () => {
  vi.mocked(platformNow).mockReturnValue(Date.now());
  vi.setSystemTime(new Date(2027, 0, 17, 9));
  expect(whatFollows(ended({ ...ENTRY, attempt_limit: 2 }), "en")).toEqual([
    WORDS.readLater(false, `Saturday, January 16, 2027 at 17:00 ${ZONE}`),
    WORDS.attemptsLeft(1, `08:30 ${ZONE}`),
    WORDS.mayClose,
  ]);
});

/** platform/candidate-interface#Result cancelled before an early close */
test("whoever cancelled a result reads of no further attempt once staff closed the examination before its hour", () => {
  const entry = {
    ...ENTRY,
    state: "completed",
    attempts: 1,
    attempt_limit: 2,
    examination_state: "closed",
    admission_closed: true,
  } as const;
  const view = {
    ...ended(entry),
    end: undefined,
    chosen: "cancelled",
  } as const;
  expect(whatFollows(view, "en")).toEqual([WORDS.mayClose]);
});
