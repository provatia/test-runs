import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import {
  BUDGETS,
  ENTRY,
  MAX_ADMISSION_SECONDS,
  MAX_END_SECONDS,
  MAX_START_SECONDS,
  STARTS_SECONDS,
} from "../k6/budgets.ts";

/** The spec of the performance of `part`. */
function specOf(part: "kernel" | "platform"): string {
  return readFileSync(
    new URL(
      `../../openspec/specs/${part}/performance/spec.md`,
      import.meta.url,
    ),
    "utf8",
  );
}

test("each operation is held to the rate and latency of the spec", () => {
  const rows = specOf("kernel").matchAll(
    /^\| (\w+)[^|]*\| (\d+) \| (\d+) ms \|$/gm,
  );
  const stated = [...rows].map(([, operation = "", rate, latency]) => [
    operation.toLowerCase(),
    { rate: Number(rate), latencyMilliseconds: Number(latency) },
  ]);
  expect(Object.fromEntries(stated)).toEqual(BUDGETS);
});

test.each([
  ["the access codes a second", /codes at (\d+) a second/, ENTRY.rate],
  ["an access code", /codes at .* at most (\d+) ms/, ENTRY.latencyMilliseconds],
  ["the start pages", /start page within (\d+) seconds/, MAX_ADMISSION_SECONDS],
  [
    "the starts",
    /starts that follow, spread over (\d+) seconds/,
    STARTS_SECONDS,
  ],
  ["a start", /each be answered within (\d+) seconds/, MAX_START_SECONDS],
  ["the end of a room", /completed, within (\d+) seconds/, MAX_END_SECONDS],
  ["the end pages", /is over, within (\d+) seconds/, MAX_END_SECONDS],
])("%s: held to what the spec says", (_, sentence, held) => {
  expect(Number(sentence.exec(specOf("platform"))?.[1])).toBe(held);
});
