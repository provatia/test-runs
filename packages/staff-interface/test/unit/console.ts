/**
 * Fails a test while which something wrote an error to the console, as React
 * does of a list without keys and of a hook called where none may be. A test
 * that brings an error about empties the calls it expected.
 */
import { beforeEach, expect, vi } from "vitest";

beforeEach(({ onTestFinished }) => {
  const errors = vi.spyOn(console, "error");
  onTestFinished(() => {
    const { calls } = errors.mock;
    errors.mockRestore();
    expect(calls).toEqual([]);
  });
});
