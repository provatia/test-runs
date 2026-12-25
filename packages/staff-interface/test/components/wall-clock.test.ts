import { expect, test } from "vitest";

import { instantOf, wallClockOf } from "../../src/components/wall-clock.ts";

/** A wall-clock time from its parts. */
function clock(
  year: number,
  month: number,
  day: number,
  hour: number,
  minute: number,
) {
  return { year, month, day, hour, minute };
}

test("a time entered in Jakarta is the instant seven hours earlier in UTC", () => {
  expect(instantOf(clock(2027, 1, 11, 15, 0), "Asia/Jakarta")).toBe(
    "2027-01-11T08:00:00Z",
  );
});

test("an instant is shown as the clock of the time zone shows it", () => {
  expect(wallClockOf("2027-01-11T08:00:00Z", "Asia/Jakarta")).toEqual(
    clock(2027, 1, 11, 15, 0),
  );
  expect(wallClockOf("2027-01-11T20:30:00Z", "Asia/Jakarta")).toEqual(
    clock(2027, 1, 12, 3, 30),
  );
});

test("a time a clock shows twice is read as the earlier, west and east of UTC", () => {
  // New York's clocks go back from 02:00 to 01:00 on 2027-11-07.
  expect(instantOf(clock(2027, 11, 7, 1, 30), "America/New_York")).toBe(
    "2027-11-07T05:30:00Z",
  );
  // London's clocks go back from 02:00 to 01:00 on 2027-10-31.
  expect(instantOf(clock(2027, 10, 31, 1, 30), "Europe/London")).toBe(
    "2027-10-31T00:30:00Z",
  );
  // Auckland's clocks go back from 03:00 to 02:00 on 2027-04-04.
  expect(instantOf(clock(2027, 4, 4, 2, 30), "Pacific/Auckland")).toBe(
    "2027-04-03T13:30:00Z",
  );
});

test("a time a clock skips is read by the offset before the change, west and east of UTC", () => {
  // New York's clocks go forward from 02:00 to 03:00 on 2027-03-14.
  expect(instantOf(clock(2027, 3, 14, 2, 30), "America/New_York")).toBe(
    "2027-03-14T07:30:00Z",
  );
  expect(instantOf(clock(2027, 3, 14, 3, 30), "America/New_York")).toBe(
    "2027-03-14T07:30:00Z",
  );
  // Berlin's clocks go forward from 02:00 to 03:00 on 2027-03-28.
  expect(instantOf(clock(2027, 3, 28, 2, 30), "Europe/Berlin")).toBe(
    "2027-03-28T01:30:00Z",
  );
  expect(instantOf(clock(2027, 3, 28, 3, 30), "Europe/Berlin")).toBe(
    "2027-03-28T01:30:00Z",
  );
});

test.each([
  ["a day the month lacks", clock(2027, 2, 29, 9, 0)],
  ["a thirteenth month", clock(2027, 13, 1, 9, 0)],
  ["a 24th hour", clock(2027, 1, 11, 24, 0)],
  ["a 60th minute", clock(2027, 1, 11, 9, 60)],
  ["a year before the first", clock(0, 1, 11, 9, 0)],
])("%s names no instant", (_, entered) => {
  expect(instantOf(entered, "Asia/Jakarta")).toBeUndefined();
});
