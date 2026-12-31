import type { ListedContent } from "@provatia/platform-client";
import { expect, test } from "vitest";

import {
  sectionOf,
  sectionOfSet,
} from "../../../../../src/screens/item-bank/assembly/draft.ts";
import { paperPointsOf } from "../../../../../src/screens/item-bank/assembly/paper-points.ts";

/** What the item bank lists of `id`, whose latest version is the second. */
const listed = (id: string, points: number): [string, ListedContent] => [
  id,
  {
    id,
    kind: "item",
    title: id,
    qti_identifier: id,
    version: 2,
    created_at: "2026-12-05T09:00:00Z",
    points,
  },
];

/** platform/staff-interface/tests#Earlier version of a question set beside a draw */
test("the worth of papers is not known with a question set in an earlier version", () => {
  const contents = new Map([
    listed("one", 1),
    listed("five", 5),
    listed("set", 12),
  ]);
  const draw = { ...sectionOf(["one", "five"]), select: "1" };
  const worthWith = (version: number | undefined) => {
    const set = sectionOfSet({ id: "set", version }, "Planets");
    const worth = paperPointsOf([draw, set], contents);
    return worth && [worth.least, worth.most];
  };
  expect([undefined, 2, 1].map(worthWith)).toEqual([
    [13, 17],
    [13, 17],
    undefined,
  ]);
});
