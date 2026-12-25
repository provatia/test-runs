import { expect, test } from "vitest";

import { mergePatch } from "../../../src/api/merge-patch.ts";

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
