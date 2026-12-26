/**
 * Calls `due` once `milliseconds` have passed while the page is shown, and
 * at once when a page that was hidden meanwhile is shown again, since a page
 * nobody sees asks for nothing on a timer, or when the device of one that is
 * shown comes online, since what failed without a connection may succeed
 * now. Returns a function that calls it off.
 *
 * @example
 * ```ts
 * import { whenShownAfter } from "@provatia/platform-client";
 *
 * const callOff = whenShownAfter(2000, () => {
 *   console.log("2 seconds have passed, and the page is shown");
 * });
 * window.addEventListener("pagehide", callOff);
 * ```
 */
export function whenShownAfter(
  milliseconds: number,
  due: () => void,
): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const following = new AbortController();
  const callOff = () => {
    clearTimeout(timer);
    following.abort();
  };
  const call = () => {
    callOff();
    due();
  };
  if (document.visibilityState !== "hidden") {
    timer = setTimeout(call, milliseconds);
  }
  document.addEventListener(
    "visibilitychange",
    () => {
      if (document.visibilityState === "hidden") {
        clearTimeout(timer);
      } else {
        call();
      }
    },
    { signal: following.signal },
  );
  window.addEventListener(
    "online",
    () => {
      if (document.visibilityState !== "hidden") {
        call();
      }
    },
    { signal: following.signal },
  );
  return callOff;
}
