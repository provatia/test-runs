/** Listening to the events of the window, the browser's and those made here. */

/** Calls `listener` at each of `events`; returns its removal. */
export function listenTo(
  events: readonly string[],
  listener: () => void,
): () => void {
  for (const event of events) {
    window.addEventListener(event, listener);
  }
  return () => {
    for (const event of events) {
      window.removeEventListener(event, listener);
    }
  };
}
