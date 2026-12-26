import { expect, test } from "vitest";

import { answered, delay } from "../lib/waits.ts";

test("the slowest answer is the one held to the bound", () => {
  expect(answered("An end", [10, 50, 20], 50)).toEqual({
    of: "An end",
    measured: "3 answers, median 20.0 ms, slowest 50.0 ms after the change",
    met: true,
  });
  expect(answered("An end", [10, 50.4], 50).met).toBe(false);
});

test("no answer meets no bound", () => {
  expect(answered("An end", [], 50).met).toBe(false);
});

test("a request answered before the change is told apart", async () => {
  const answer = () => Promise.resolve();
  expect(await delay(answer, answer)).toBeLessThan(0);
});

test("a request that fails before the change fails the measurement", async () => {
  const refused = delay(
    () => Promise.reject(new Error("refused")),
    () => Promise.resolve(),
  );
  await expect(refused).rejects.toThrow("refused");
});
