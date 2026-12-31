import type {
  AttemptId,
  AttemptReview,
  AttemptState,
  AttemptStatus,
  ItemKey,
  ItemView,
  PositionChange,
  Problem,
  QtiValue,
  RemainingTime,
  ResponseConstraint,
  ResponseId,
  Supports,
} from "@provatia/kernel-client";

import type { Highlight } from "./highlights.js";

/**
 * How far a response has come on its way to the kernel: `accepted` by the
 * controller, `held` on the device, `saved` by the kernel, or `refused` by it.
 */
export type SaveState = "accepted" | "held" | "saved" | "refused";

/**
 * A scheduled test part whose opening an attempt awaits: its QTI
 * identifier, its title where it declares one, and when it opens, as
 * `opens_at`, an RFC 3339 time.
 */
export type AwaitedTestPart = NonNullable<AttemptStatus["awaiting_test_part"]>;

/**
 * A test part as the candidate is told of it: its QTI identifier, and its
 * title where it declares one.
 */
export type NamedTestPart = NonNullable<
  AttemptStatus["test_parts_closed_before_start"]
>[number];

/**
 * A response the kernel refused, and why, or one that was not sent, as the
 * candidate had given another elsewhere since.
 */
export interface Refusal {
  readonly item: ItemKey;
  readonly response: ResponseId;
  /**
   * The response; `undefined` where a state was sent alone, or where the device
   * no longer held it once the attempt had ended.
   */
  readonly value: QtiValue | undefined;
  /**
   * The kernel's problem document, whose `detail` states the reason;
   * `undefined` for a response that was not sent.
   */
  readonly problem: Problem | undefined;
}

/**
 * The breaks of a candidate who is granted them.
 */
export interface Breaks {
  /**
   * `running` while the candidate is on a break; `asked_for` from the moment
   * they ask for one until the kernel has started it, during which the time
   * of the attempt runs; and otherwise `none`.
   */
  readonly state: "none" | "asked_for" | "running";
  /**
   * The seconds left of the breaks of the attempt, counted down during one,
   * or `undefined` where the delivery does not limit them. A new snapshot
   * follows each whole second it reaches.
   */
  readonly secondsLeft: number | undefined;
}

/**
 * The state of an attempt as the controller exposes it. Each change
 * replaces the snapshot with a new one; a snapshot itself never changes.
 */
export interface Snapshot {
  readonly attempt: AttemptId;
  /**
   * The attempt's PNP document, as XML text, whose element of each support
   * gives the support's parameters; `undefined` for an attempt started
   * without one. It never changes during the attempt.
   */
  readonly pnpDocument: string | undefined;
  /**
   * The supports the attempt's PNP document names, which never change
   * during the attempt.
   */
  readonly supports: Supports;
  /**
   * Where the attempt stands, as the kernel last reported: `suspended`
   * while a client has suspended it, when a host takes nothing new from the
   * candidate and the item on screen stays; and while the candidate is on a
   * break, when no item is on screen.
   */
  readonly state: AttemptState;
  /**
   * Why the candidate's position last changed, as the kernel last
   * reported: `time_limit_elapsed` when the end of a timed unit moved the
   * candidate or ended the attempt.
   */
  readonly positionChange: PositionChange;
  /**
   * Whether the kernel last reported that the attempt awaits the next
   * stage of an adaptive section from its CAT engine: no item is on screen
   * until the stage arrives, which the controller then presents.
   */
  readonly isAwaitingStage: boolean;
  /**
   * The attempt's status as the kernel last reported it, of which the
   * other members show the rest: the scheduled test part whose opening the
   * attempt awaits, suspended or not, during which no item is on screen,
   * and the seconds until it opens by the kernel's clock; and the
   * scheduled test parts that closed before the attempt started.
   * `undefined` until the kernel has reported one.
   */
  readonly status?: AttemptStatus;
  /**
   * The seconds until the awaited test part opens: as the kernel last
   * reported them by its clock, counted down by the device's, a suspension
   * included; `undefined` while the attempt awaits no part. A new snapshot
   * follows each whole second it reaches.
   */
  readonly untilOpening: number | undefined;
  /**
   * Whether the latest request to end got an answer, of the kernel or of an
   * intermediary: a refusal is one, and the page of a network that the device
   * has yet to join is none. One that got none, for lack of a connection or
   * within its timeout, is sent again.
   */
  readonly isConnected: boolean;
  /**
   * Whether the latest request to end was answered with 429 or 503: the
   * kernel, or an intermediary, takes none for now, and it is sent again after
   * the answer's `Retry-After` and its pause.
   */
  readonly isUnavailable: boolean;
  /**
   * Whether the latest request to end was refused as the operator has
   * suspended the tenant: the kernel refuses every one, which is sent again
   * after its pause until the tenant is reinstated. The attempt's time goes on
   * meanwhile, and `state` stays what the kernel last reported.
   */
  readonly isTenantSuspended: boolean;
  /**
   * The seconds left in each active timed unit the candidate sees, with the
   * unit's identifier and title, the test's first: those the kernel last
   * reported, counted down by the device's clock while the attempt is in
   * progress. A new snapshot follows each whole second a timer reaches.
   */
  readonly timers: readonly RemainingTime[];
  /**
   * The seconds until the delivery's end, where the kernel reports one: as
   * the kernel last reported it, counted down by the device's clock, a
   * suspension of the attempt included, as the kernel counts it; and
   * `undefined` while the kernel reports none, as once the attempt is
   * completed. A new snapshot follows each whole second it reaches.
   */
  readonly untilDeliveryEnd: number | undefined;
  /**
   * Whether the delivery's end comes before the time limits of the test and
   * its test parts can have ended the attempt, as the kernel last reported it;
   * false while it reports no end.
   */
  readonly deliveryEndComesFirst: boolean;
  /**
   * The breaks the candidate may take, while the attempt is open; `undefined`
   * for a candidate who is granted none.
   */
  readonly breaks: Breaks | undefined;
  /**
   * The minutes before the end of a time limit at which the candidate is
   * warned, as the kernel last stated its delivery's: 5 until it states
   * them.
   */
  readonly timeWarningMinutes: number;
  /**
   * The item on screen, as the kernel last presented it, with the moves
   * available from it, and the labels of its own chosen choices as the
   * kernel last acknowledged a change to it; `undefined` once the attempt
   * is completed, during a break, while an attempt opened when suspended,
   * or suspended during a break, has not resumed, and while the attempt
   * awaits a stage of an adaptive section or the opening of a test part.
   */
  readonly item: ItemView | undefined;
  /**
   * The responses to the item on screen, by response identifier: those the
   * kernel recorded, with the candidate's later ones applied. A file the
   * kernel holds is its file response, whose `id` names the candidate file
   * that `AttemptController.file` gives; one given while the item is on
   * screen keeps its bytes in base64 as `data`.
   */
  readonly responses: Readonly<Record<ResponseId, QtiValue>>;
  /**
   * The states the portable custom interactions of the item on screen
   * reported, by the response each is bound to: those the kernel recorded,
   * as the item view gives them, with the candidate's later ones applied.
   */
  readonly states: Readonly<Record<ResponseId, string>>;
  /**
   * The candidate's comment on the item on screen, as the kernel last
   * recorded it, if the candidate has saved one.
   */
  readonly comment: string | undefined;
  /**
   * How far each response the candidate gave to the item on screen has
   * come, by response identifier; none for a portable custom interaction that
   * has given its state alone, as the one it starts in.
   */
  readonly saves: Readonly<Record<ResponseId, SaveState>>;
  /**
   * Whether a response the candidate gave to any item is held on the
   * device, the kernel having neither acknowledged nor refused it.
   */
  readonly isHolding: boolean;
  /**
   * Whether the device's store did not take one of those responses, or has
   * not within a second, which is then lost if the page closes before the
   * kernel saves it.
   */
  readonly hasUnstored: boolean;
  /**
   * The items with one that is sent no more, as an intermediary refused it, in
   * the order the candidate gave them: they have to give it again.
   */
  readonly unsentItems: readonly ItemKey[];
  /**
   * Whether the kernel lacks the response last given to some item, on screen or
   * left: it refused it, or the candidate can no longer give it again.
   */
  readonly hasRefused: boolean;
  /**
   * The items among those whose response the kernel lacks that still take one,
   * in the order the candidate gave them: the candidate may give it again.
   */
  readonly refusedItems: readonly ItemKey[];
  /**
   * The responses the kernel refused that the candidate had not given again by
   * then, and those that gave way to one given on another device or in another
   * page since, in the order in which that happened.
   */
  readonly refusals: readonly Refusal[];
  /**
   * The constraints of their interactions that responses to the item on
   * screen break, by response identifier, as the kernel last named them in
   * refusing a save or a submission: a response's constraints go once the
   * candidate gives it again, and all go once the item is submitted or
   * another item is shown.
   */
  readonly brokenConstraints: Readonly<
    Record<ResponseId, readonly ResponseConstraint[]>
  >;
  /**
   * What the candidate may see of the attempt once it is completed and the
   * kernel has returned it: the test feedback shown at its end, and the
   * items the delivery's review policy lets the candidate review.
   */
  readonly review: AttemptReview | undefined;
  /**
   * The candidate's highlights of the attempt, each with its note: those the
   * device held as the attempt opened, in no particular order, and those made
   * since; none while no item is on screen. They are sent nowhere.
   */
  readonly highlights: readonly Highlight[];
  /**
   * The latest failure, which each later one replaces. A `ProblemError` with
   * status 401 is the kernel's refusal of the candidate session token, which a
   * new candidate session token from the launching client resolves. Any other
   * `ProblemError` is the kernel's refusal of the waiting request for the
   * attempt's state, after which the controller no longer follows the attempt,
   * of the item at the candidate's position, or of the review of the completed
   * attempt. An `UnexpectedResponseError` is an intermediary's
   * refusal of a save, as of a proxy that takes no upload of a file's size,
   * which stays held. An `UnreadableSavesError` reports saves on the device
   * that the store cannot read. Any other error is a failure of the store,
   * including one that keeps it from listing the saves it holds when the
   * attempt opens, or from holding a highlight or a note: responses are still
   * sent from memory, and the unsaved ones stay held on the device as far as
   * the store holds them.
   */
  readonly failure: Error | undefined;
}
