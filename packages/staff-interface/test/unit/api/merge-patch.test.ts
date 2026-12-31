import { expect, test } from "vitest";

import {
  disputed,
  isMerged,
  mergePatch,
} from "../../../src/api/merge-patch.ts";

test("a patch names what differs alone, and removes what is gone", () => {
  expect(
    mergePatch(
      { title: "Mars", limit: 2, items: ["q1"], room: "4B" },
      { title: "Mars", limit: 3, items: ["q1", "q2"], room: undefined },
    ),
  ).toEqual({ limit: 3, items: ["q1", "q2"], room: null });
});

test("an object is changed member by member, so that a value of another type is rid of the one before", () => {
  expect(
    mergePatch(
      { values: { room: { base: { integer: 4 } }, cohort: "north" } },
      { values: { room: { base: { string: "4B" } }, cohort: "north" } },
    ),
  ).toEqual({ values: { room: { base: { integer: null, string: "4B" } } } });
});

const HELD = {
  title: "Mars",
  rank: ["total", "essay"],
  opens_at: "2027-01-11T08:00:00Z",
  assignments: [
    { room: "4B", examination: "exm_1" },
    { room: null, examination: "exm_2" },
  ],
};

test.each([
  ["the members it names alone", { title: "Mars" }],
  ["what is gone or not given", { room: null, note: undefined }],
  ["a name without the space around it", { title: " Mars " }],
  ["a time to the millisecond", { opens_at: "2027-01-11T08:00:00.000Z" }],
  [
    "entries in the order they were added",
    {
      assignments: [
        { examination: "exm_2", room: null },
        { examination: "exm_1", room: "4B" },
      ],
    },
  ],
])("a patch is known as made by %s", (_, patch) => {
  expect(isMerged(HELD, patch)).toBe(true);
});

test.each([
  ["however its accents are written", "Ren\u{e9}e", "Rene\u{301}e"],
  ["without what is not seen of it", "Year 12", " Ye\u{200B}ar\u{A0}12"],
])("a name is known %s", (_, held, given) => {
  expect(isMerged({ name: held }, { name: given })).toBe(true);
});

test.each([
  ["another value", { title: "Venus" }],
  ["a member taken out", { title: null }],
  ["a member added", { title: "Mars", room: "4B" }],
  ["a value of another type", { title: { base: "Mars" } }],
  ["another time", { opens_at: "2027-01-11T08:00:00.500Z" }],
  ["words ranked anew", { rank: ["essay", "total"] }],
  ["a list cut short", { rank: ["total"] }],
  ["an entry taken out", { assignments: [HELD.assignments[0]] }],
  [
    "an entry in the place of another",
    {
      assignments: [HELD.assignments[0], { examination: "exm_3", room: null }],
    },
  ],
])("a patch of %s is known as not made", (_, patch) => {
  expect(isMerged(HELD, patch)).toBe(false);
});

test("what two changed is named where each made something else of it, and nowhere else", () => {
  const before = { title: "Mars", limit: 1, rank: { cut: 10, shown: false } };
  expect(
    disputed(
      { title: "Venus ", limit: 2, rank: { cut: 20, shown: false }, room: "A" },
      before,
      { title: "Venus", limit: 1, rank: { cut: 30, shown: true }, room: "B" },
    ),
  ).toEqual(["/rank/cut", "/room"]);
  expect(disputed({ ...before, rank: undefined }, before, before)).toEqual([]);
  expect(
    disputed({ ...before, rank: undefined }, before, {
      ...before,
      rank: { cut: 30, shown: false },
    }),
  ).toEqual(["/rank"]);
});
