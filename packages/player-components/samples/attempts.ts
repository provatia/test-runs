/** An attempt as the components are given it, for their tests and their gallery. */
import type { Snapshot } from "@provatia/attempt-controller";
import type {
  AttemptId,
  AttemptReview,
  AvailableMoves,
  ItemKey,
  ItemView,
} from "@provatia/kernel-client";

const ATTEMPT = "att_06hzp1s9q4d4m8qz7v3d5r8tvw" as AttemptId;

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

/**
 * The snapshot of an attempt in progress at `item` of `ITEMS`, but for
 * `changed`. Of the item, the components read its key, its number, and its
 * moves alone.
 */
export function snapshotAt(
  item: string,
  changed: Partial<Snapshot> = {},
): Snapshot {
  return {
    attempt: ATTEMPT,
    pnpDocument: undefined,
    supports: { active: [], offered: [], prohibited: [] },
    state: "in_progress",
    positionChange: "moved",
    isAwaitingStage: false,
    isConnected: true,
    isUnavailable: false,
    isTenantSuspended: false,
    timers: [],
    untilDeliveryEnd: undefined,
    deliveryEndComesFirst: changed.untilDeliveryEnd !== undefined,
    untilOpening: undefined,
    breaks: undefined,
    timeWarningMinutes: 5,
    item: {
      item: item as ItemKey,
      number: ITEMS.indexOf(item as ItemKey) + 1,
      moves: movesWith({}),
    } as ItemView,
    responses: {},
    states: {},
    comment: undefined,
    saves: {},
    isHolding: false,
    hasUnstored: false,
    unsentItems: [],
    hasRefused: false,
    refusedItems: [],
    refusals: [],
    brokenConstraints: {},
    review: undefined,
    highlights: [],
    failure: undefined,
    ...changed,
  };
}

/** The test feedback shown at the end of the reviewed attempt. */
const FINISHED = `<qti-test-feedback xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" access="atEnd" outcome-identifier="DONE" show-hide="show" identifier="done"><qti-content-body><p>You have finished the planets test.</p></qti-content-body></qti-test-feedback>`;

/**
 * A review of a completed attempt that holds `items`, and in which the
 * candidate opened none of the questions `unopened`, and which may not show the
 * questions `withheld`.
 */
export function reviewOf(
  items: AttemptReview["items"],
  unopened: number[] = [],
  withheld: number[] = [],
): AttemptReview {
  return {
    attempt: ATTEMPT,
    state: "completed",
    version: 4,
    position_change: "ended",
    awaiting_stage: false,
    remaining_times: [],
    time_warning_minutes: 5,
    asset_urls_valid_seconds: 5400,
    result_status: "final",
    review_policy: items.length === 0 ? "none" : "responses_and_solutions",
    test_feedback: [FINISHED],
    items,
    not_presented: unopened,
    not_reviewable: withheld,
  };
}
