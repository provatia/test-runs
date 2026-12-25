/** Waiting for the events components dispatch. */
import { eventWithinWait } from "@provatia/kernel-testing/waits";

/**
 * The next event of `type` that `target` dispatches; rejects when none is
 * dispatched within the wait of `@provatia/kernel-testing/waits`.
 */
export function nextEvent<T extends Event>(
  target: EventTarget,
  type: string,
): Promise<T> {
  return eventWithinWait(
    `the event ${type}`,
    (occurred: (event: T) => void) => {
      const listener = (event: Event) => {
        occurred(event as T);
      };
      target.addEventListener(type, listener);
      return () => {
        target.removeEventListener(type, listener);
      };
    },
  );
}
