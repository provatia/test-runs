/** An attempt as the components are given it, for their tests and their gallery. */
import type { Snapshot } from "@provatia/attempt-controller";
import type {
  AttemptId,
  AttemptReview,
  ItemView,
} from "@provatia/kernel-client";

const ATTEMPT = "att_06hzp1s9q4d4m8qz7v3d5r8tvw" as AttemptId;

/**
 * The snapshot of an attempt in progress, but for `changed`, at `item`, of
 * which the components read its key and its moves alone.
 */
export function snapshotOf(
  item: Pick<ItemView, "item" | "number"> & {
    readonly moves: Partial<ItemView["moves"]>;
  },
  changed: Partial<Snapshot>,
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
    untilOpening: undefined,
    breaks: undefined,
    timeWarningMinutes: 5,
    item: item as ItemView,
    responses: {},
    states: {},
    comment: undefined,
    saves: {},
    isHolding: false,
    hasUnstored: false,
    hasUnsent: false,
    hasRefused: false,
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
    review_policy: items.length === 0 ? "none" : "responses_and_solutions",
    test_feedback: [FINISHED],
    items,
    not_presented: unopened,
    not_reviewable: withheld,
  };
}
