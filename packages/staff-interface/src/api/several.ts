/**
 * An operation of many parts, each a request of its own, such as the photos
 * of a class: a few are under way at once, how many are done is told as they
 * are, and it ends where one is refused for a reason that would refuse the
 * rest. Leaving the screen ends it too.
 */
import { useCallback, useEffect, useRef, useState } from "react";

import type { Refusal } from "./refusal.tsx";

/** The parts under way at once. Chosen, not measured. */
const AT_ONCE = 4;

/** How far an operation of several parts has come. */
interface Progress {
  readonly done: number;
  readonly count: number;
}

/** An operation of several parts. */
export interface Several {
  /** How far it has come, while it is under way. */
  readonly progress: Progress | undefined;
  /** Why it ended before its last part, if it did. */
  readonly refusal: Refusal | undefined;
  /**
   * Has `act` do each of `parts`, which answers with the refusal that ends it
   * all, if any, in the place of what is under way. Resolves with how it ended.
   */
  readonly run: <Part>(
    parts: readonly Part[],
    act: (part: Part, signal: AbortSignal) => Promise<Refusal | undefined>,
  ) => Promise<"done" | "refused" | "stopped">;
  /** Stops it, with the requests under way, and forgets why the last ended. */
  readonly stop: () => void;
}

/** The operation of several parts of the screen that calls this. */
export function useSeveral(): Several {
  const [progress, setProgress] = useState<Progress>();
  const [refusal, setRefusal] = useState<Refusal>();
  const underWay = useRef<AbortController>(undefined);
  const stop = useCallback(() => {
    underWay.current?.abort();
    setProgress(undefined);
    setRefusal(undefined);
  }, []);
  useEffect(() => stop, [stop]);

  const run = useCallback<Several["run"]>(
    async (parts, act) => {
      stop();
      const controller = new AbortController();
      underWay.current = controller;
      const { signal } = controller;
      const { length: count } = parts;
      let done = 0;
      let refused: Refusal | undefined;
      setProgress({ done, count });
      const rest = parts.values();
      const work = async () => {
        for (const part of rest) {
          const answered = await act(part, signal);
          refused ??= answered;
          if (signal.aborted || refused !== undefined) {
            return;
          }
          done += 1;
          setProgress({ done, count });
        }
      };
      await Promise.all(Array.from({ length: AT_ONCE }, work));
      if (signal.aborted) {
        return "stopped";
      }
      setProgress(undefined);
      setRefusal(refused);
      return refused === undefined ? "done" : "refused";
    },
    [stop],
  );
  return { progress, refusal, run, stop };
}
