/**
 * The fake clock of a test beside what answers in real time: the device's
 * store in a browser, and the reading of an answer's body. A clock moved on by
 * itself leaves them behind, and the limits that the controller sets for them
 * elapse before they could answer.
 */
import { vi } from "vitest";

/** The runtime's own timer, taken before a test fakes it. */
const { setTimeout: realTimeout } = globalThis;

/** What has not answered yet. */
const working = new Set<Promise<unknown>>();

/** Has {@link pass} wait for `work`, which answers in real time. */
export function inRealTime<T>(work: Promise<T>): Promise<T> {
  const answered = () => {
    working.delete(work);
  };
  working.add(work);
  work.then(answered, answered);
  return work;
}

// The client makes a `Response` of its own of each answer, and reads that.
globalThis.Response = class extends Response {
  override text(): Promise<string> {
    return inRealTime(super.text());
  }

  override blob(): Promise<Blob> {
    return inRealTime(super.blob());
  }
};

/** Resolves once all that answers in real time has, with what that set off. */
async function answered(): Promise<void> {
  do {
    await Promise.allSettled(working);
    await new Promise((resolve) => {
      realTimeout(resolve, 0);
    });
  } while (working.size > 0);
}

/**
 * Moves the fake clock on by `milliseconds`, a timer at a time, and lets what
 * answers in real time answer before each.
 */
export async function pass(milliseconds: number): Promise<void> {
  const time = { isOver: false };
  setTimeout(() => {
    time.isOver = true;
  }, milliseconds);
  await answered();
  while (!time.isOver) {
    await vi.advanceTimersToNextTimerAsync();
    await answered();
  }
  // The timers set meanwhile for this very moment.
  await vi.advanceTimersByTimeAsync(0);
  await answered();
}
