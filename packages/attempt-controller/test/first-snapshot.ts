import { eventWithinWait } from "@provatia/kernel-testing/waits";

import type { AttemptController, Snapshot } from "../src/index.ts";

/**
 * The first snapshot of `controller` that meets `condition`; rejects when
 * none has within the wait of `@provatia/kernel-testing/waits`.
 */
export function firstSnapshot(
  controller: AttemptController,
  condition: (snapshot: Snapshot) => boolean,
): Promise<Snapshot> {
  return eventWithinWait("a snapshot meeting the condition", (occurred) => {
    if (condition(controller.snapshot)) {
      occurred(controller.snapshot);
    }
    return controller.subscribe((snapshot) => {
      if (condition(snapshot)) {
        occurred(snapshot);
      }
    });
  });
}
