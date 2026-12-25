/** Whether the window is as narrow as a phone's, below 40 times the text. */
import { useSyncExternalStore } from "react";

/** The same condition as the layout's of `staff.css`. */
const NARROW = "(width < 40rem)";

/** Calls `listener` when the window becomes narrow or wide. */
function subscribe(listener: () => void): () => void {
  const narrow = window.matchMedia(NARROW);
  narrow.addEventListener("change", listener);
  return () => {
    narrow.removeEventListener("change", listener);
  };
}

/** Whether the window is narrow now. */
export function useIsNarrow(): boolean {
  return useSyncExternalStore(
    subscribe,
    () => window.matchMedia(NARROW).matches,
  );
}
