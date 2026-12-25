import { expect, test } from "vitest";

import { busy, programs } from "../lib/idle.ts";

test("the time of a program is read as macOS and Linux write it", () => {
  expect([
    ...programs(
      "  410 198:42.50 /System/Library/WindowServer\n 1912   1-02:00:05 cargo test\n",
    ),
  ]).toEqual([
    ["WindowServer (410)", 198 * 60 + 42.5],
    ["cargo test (1912)", 26 * 3600 + 5],
  ]);
});

test("a computer whose programs use one CPU together is idle", () => {
  const before = new Map([["WindowServer (410)", 100]]);
  const after = new Map([
    ["WindowServer (410)", 104],
    ["mds (77)", 6],
  ]);
  expect(busy(before, after, 10)).toEqual([]);
});

test("what uses more is named, the most first", () => {
  const before = new Map([
    ["WindowServer (410)", 100],
    ["cargo (9)", 50],
  ]);
  const after = new Map([
    ["WindowServer (410)", 101],
    ["cargo (9)", 75],
  ]);
  expect(busy(before, after, 10)).toEqual([
    "cargo (9) uses 2.5 CPUs",
    "WindowServer (410) uses 0.1 CPUs",
  ]);
});
