/**
 * A callback for parts of a screen that are rendered again only when what
 * they are given changes, such as the rows of a table.
 */
import { useCallback, useLayoutEffect, useRef } from "react";

/**
 * A function that is the same at every render and calls the `callback` of
 * the last one. Events call it, and nothing calls it while rendering.
 */
export function useStableCallback<
  Parameters extends readonly unknown[],
  Result,
>(
  callback: (...parameters: Parameters) => Result,
): (...parameters: Parameters) => Result {
  const latest = useRef(callback);
  useLayoutEffect(() => {
    latest.current = callback;
  });
  return useCallback(
    (...parameters: Parameters) => latest.current(...parameters),
    [],
  );
}
