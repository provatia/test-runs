import { afterEach, beforeEach, expect, test, vi } from "vitest";

import {
  fileMoment,
  minutesSince,
  printedMoment,
  printedWindow,
  shownAt,
  shownDay,
  shownDuration,
  shownEnd,
  shownMinutes,
  shownMoment,
  shownRemaining,
  shownTime,
  shownWindow,
} from "../../../src/time/shown.ts";
import { timeZoneName } from "@provatia/player-components/time-zone";

/** The time `hour` on the day `days` after Wednesday, 16 December 2026. */
function at(days: number, hour: number): string {
  return new Date(2026, 11, 16 + days, hour).toISOString();
}

beforeEach(() => {
  vi.useFakeTimers({ now: new Date(2026, 11, 16, 9, 30) });
});

afterEach(() => {
  vi.useRealTimers();
});

test("a day is called as a person calls it: by its place beside today, its weekday, or its year", () => {
  expect([-1, 0, 1, 2].map((days) => shownDay(at(days, 8), "en"))).toEqual([
    "yesterday",
    "today",
    "tomorrow",
    "Fri 18 Dec",
  ]);
  expect([0, 1, 2].map((days) => shownDay(at(days, 8), "id"))).toEqual([
    "hari ini",
    "besok",
    "Jum, 18 Des",
  ]);
  expect(shownDay(new Date(2027, 0, 11, 15).toISOString(), "en")).toBe(
    "Mon, 11 Jan 2027",
  );
});

test("a time names its day unless it is today, and a window names a day it keeps to once", () => {
  expect(shownMoment(at(1, 8), "en")).toBe("tomorrow, 08:00");
  expect(shownEnd(at(0, 11), "en")).toBe("11:00");
  expect(shownEnd(at(1, 11), "en")).toBe("tomorrow, 11:00");
  expect(shownAt(at(0, 11), "en")).toBe("at 11:00");
  expect(shownAt(at(1, 1), "id")).toBe("besok pukul 01.00");
  expect(shownWindow(at(1, 8), at(1, 11), "en")).toBe(
    "tomorrow, 08:00 – 11:00",
  );
  expect(shownWindow(at(0, 8), at(1, 11), "id")).toBe(
    "hari ini, 08.00 – besok, 11.00",
  );
  expect(shownTime(at(0, 8), "en", "second")).toBe("16 Dec 2026, 08:00:00");
});

test("what is printed has its weekday, its date, and the time zone, also when it is today", () => {
  const zone = timeZoneName("en");
  expect(printedMoment(at(0, 8), "en")).toBe(`Wed, 16 Dec 2026, 08:00 ${zone}`);
  expect(printedWindow(at(0, 8), at(0, 11), "en")).toEqual({
    day: `Wed, 16 Dec 2026, ${zone}`,
    from: "08:00",
    to: "11:00",
  });
  expect(printedWindow(at(0, 8), at(1, 11), "en")).toEqual({
    day: zone,
    from: "Wed, 16 Dec 2026, 08:00",
    to: "Thu, 17 Dec 2026, 11:00",
  });
});

test("a time in the name of a file sorts by when it was, and has no colon", () => {
  expect([at(0, 8), at(20, 16)].map(fileMoment)).toEqual([
    "2026-12-16 08.00",
    "2027-01-05 16.00",
  ]);
});

test("minutes are hours where they are whole or a half, and what is left is shown as a clock", () => {
  expect(
    [1, 4, 60, 90, 100, 120].map((minutes) => shownMinutes(minutes, "en")),
  ).toEqual([
    "1 minute",
    "4 minutes",
    "1 hour",
    "1.5 hours",
    "100 minutes",
    "2 hours",
  ]);
  expect([0, 61.9, 5397].map(shownRemaining)).toEqual([
    "0:00:00",
    "0:01:01",
    "1:29:57",
  ]);
});

test("a wait is counted in whole minutes, and never below none by a clock that is behind", () => {
  expect(minutesSince(new Date(2026, 11, 16, 9, 25, 30).toISOString())).toBe(4);
  expect(minutesSince(at(0, 10))).toBe(0);
});

test("a time limit is shown in minutes and seconds, and in minutes alone where they are whole", () => {
  expect(
    [2550, 6000, 30, 0, 599.6].map((seconds) => shownDuration(seconds, "en")),
  ).toEqual([
    "42 minutes 30 seconds",
    "100 minutes",
    "30 seconds",
    "0 minutes",
    "10 minutes",
  ]);
  expect(shownDuration(2550, "id")).toBe("42 menit 30 detik");
});
