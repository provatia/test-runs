/** What the tests of the shell's components share. */
import type { Snapshot } from "@provatia/attempt-controller";
import type { AvailableMoves, ItemKey } from "@provatia/kernel-client";

import { snapshotOf } from "../samples/attempts.ts";

/** The items of a test part navigated in nonlinear mode. */
export const ITEMS = ["I1", "I2", "I3", "I4"] as ItemKey[];

/** The moves of the first of `ITEMS`, but for `changed`. */
export function movesWith(changed: Partial<AvailableMoves>): AvailableMoves {
  return {
    next: true,
    previous: false,
    items: ITEMS,
    first_number: 1,
    answered: [],
    chosen_labels: {},
    without_interaction: [],
    closed_unanswered: [],
    end_test_part: false,
    end_test: true,
    next_submits: false,
    next_needs_response: false,
    next_ends_test: false,
    ...changed,
  };
}

/** The snapshot of an attempt at `item` of `ITEMS`, but for `changed`. */
export function snapshotAt(
  item: string,
  changed: Partial<Snapshot> = {},
): Snapshot {
  return snapshotOf(
    {
      item: item as ItemKey,
      number: ITEMS.indexOf(item as ItemKey) + 1,
      moves: movesWith({}),
    },
    changed,
  );
}
