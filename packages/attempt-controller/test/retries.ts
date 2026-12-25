import { afterEach, beforeEach, vi } from "vitest";

/**
 * Has each pause between retries take its whole ceiling in the tests of a
 * file, so that they count the pauses exactly, and gives each test its own
 * clock; repeated-requests.test.ts tests the draw.
 */
export function takeWholePauses(): void {
  beforeEach(() => {
    vi.spyOn(Math, "random").mockReturnValue(0);
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
  });
}

/** The time between each two of `times`, in order. */
export function pauses(times: readonly number[]): number[] {
  return times.slice(1).map((time, index) => time - (times[index] ?? time));
}
