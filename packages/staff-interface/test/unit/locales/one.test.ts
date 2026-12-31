import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { ENGLISH as QUESTION } from "../../../src/locales/question/english.ts";

test("of one the English strings speak in the singular", () => {
  const { examinations, invigilation, marking } = EXAMINATIONS;
  expect(examinations.breaksLimited("1")).toContain("after 1 minute of");
  expect(examinations.breaksLimited("10")).toContain("after 10 minutes of");
  expect([1, 2].map((count) => marking.allMarked(count))).toEqual([
    "The only one is marked.",
    "All 2 are marked.",
  ]);
  expect([1, 2].map((count) => invigilation.allPaused(count))).toEqual([
    "1 person is paused",
    "All 2 are paused",
  ]);
  expect([1, 2].map((count) => invigilation.writingCount(count, 3))).toEqual([
    "1 of 3 is writing.",
    "2 of 3 are writing.",
  ]);
  expect([1, 2].map((count) => QUESTION.paste.keptOf(count, 3))).toEqual([
    "1 of 3 is saved.",
    "2 of 3 are saved.",
  ]);
  const { characters, high } = QUESTION.look;
  expect(["1", "20"].map(characters)).toEqual(["1 character", "20 characters"]);
  expect(["1", "5"].map(high)).toEqual(["1 line", "5 lines"]);
});
