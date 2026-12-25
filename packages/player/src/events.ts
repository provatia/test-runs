import type {
  AttemptId,
  ItemKey,
  PositionChange,
} from "@provatia/kernel-client";
import type { AnnouncedTool } from "@provatia/player-components";

/**
 * The attempt is loaded and its first item is shown, or the attempt is
 * completed already.
 *
 * @example
 * ```ts
 * import { AttemptLoadedEvent } from "@provatia/player";
 *
 * const player = document.createElement("provatia-player");
 * player.addEventListener(AttemptLoadedEvent.type, (event) => {
 *   console.log(event.attempt, event.position);
 * });
 * ```
 */
export class AttemptLoadedEvent extends Event {
  static readonly type = "provatia-attempt-loaded";

  readonly attempt: AttemptId;

  /**
   * The key of the item the candidate is at, or `undefined` when the
   * attempt is completed.
   */
  readonly position: ItemKey | undefined;

  constructor(attempt: AttemptId, position: ItemKey | undefined) {
    super(AttemptLoadedEvent.type, { bubbles: true, composed: true });
    this.attempt = attempt;
    this.position = position;
  }
}

/**
 * The candidate is at another item, by their own move or by the kernel's.
 *
 * @example
 * ```ts
 * import { PositionChangedEvent } from "@provatia/player";
 *
 * const player = document.createElement("provatia-player");
 * player.addEventListener(PositionChangedEvent.type, (event) => {
 *   console.log(event.position);
 * });
 * ```
 */
export class PositionChangedEvent extends Event {
  static readonly type = "provatia-position-changed";

  /** The key of the item the candidate is now at. */
  readonly position: ItemKey;

  constructor(position: ItemKey) {
    super(PositionChangedEvent.type, { bubbles: true, composed: true });
    this.position = position;
  }
}

/**
 * The attempt is completed, by the candidate or by the kernel.
 *
 * @example
 * ```ts
 * import { AttemptCompletedEvent } from "@provatia/player";
 *
 * const player = document.createElement("provatia-player");
 * player.addEventListener(AttemptCompletedEvent.type, (event) => {
 *   console.log(`attempt ${event.attempt} is completed: ${event.change}`);
 * });
 * ```
 */
export class AttemptCompletedEvent extends Event {
  static readonly type = "provatia-attempt-completed";

  readonly attempt: AttemptId;

  /**
   * What completed it, as the kernel names it, such as `ended` for the
   * candidate and `delivery_ended` for the delivery's end.
   */
  readonly change: PositionChange;

  /**
   * Whether the kernel took every answer, and what was typed last of a
   * comment: false where the candidate gave one after the end, such as the
   * last keys before the time was up.
   */
  readonly allSaved: boolean;

  constructor(attempt: AttemptId, change: PositionChange, allSaved: boolean) {
    super(AttemptCompletedEvent.type, { bubbles: true, composed: true });
    this.attempt = attempt;
    this.change = change;
    this.allSaved = allSaved;
  }
}

/**
 * A failure of the attempt, dispatched once for each new one, or of a move,
 * an end, a play, or a comment's save the candidate asked for, other than
 * the kernel's refusal of a comment, which the comment shows. When `error`
 * is a `ProblemError` with status 401, the kernel refused the candidate
 * session token, and a host that obtains a new candidate session token
 * gives it to the player. After a failed move or end the attempt is as the
 * kernel has it, and the candidate may ask again. Any other error is one
 * the attempt's `Snapshot.failure` describes, a failure to open the
 * attempt, or content a component cannot show.
 *
 * @example
 * ```ts
 * import { PlayerFailedEvent, ProblemError } from "@provatia/player";
 *
 * declare function newCandidateSessionToken(): Promise<string>;
 *
 * const player = document.createElement("provatia-player");
 * player.addEventListener(PlayerFailedEvent.type, (event) => {
 *   if (event.error instanceof ProblemError && event.error.status === 401) {
 *     newCandidateSessionToken().then(
 *       (candidateSessionToken) => {
 *         player.setAttribute("token", candidateSessionToken);
 *       },
 *       (error: unknown) => {
 *         console.log(`the attempt cannot be reopened: ${String(error)}`);
 *       },
 *     );
 *   } else {
 *     console.log(event.error.message);
 *   }
 * });
 * ```
 */
export class PlayerFailedEvent extends Event {
  static readonly type = "provatia-player-failed";

  readonly error: Error;

  constructor(error: Error) {
    super(PlayerFailedEvent.type, { bubbles: true, composed: true });
    this.error = error;
  }
}

/**
 * A tool the candidate may use, which the host supplies: an on-screen tool
 * the PNP document activates or offers, announced when the attempt loads,
 * or a companion material of the item shown, announced when the item is.
 * The player shows the element the host assigns to the slot
 * `tool-<name>`, by the tool's name, in its toolbar region while the tool
 * is announced, until a `ToolWithdrawnEvent` withdraws it, and implements
 * none of the tools.
 *
 * @example
 * ```ts
 * import { ToolAnnouncedEvent, ToolWithdrawnEvent } from "@provatia/player";
 *
 * const player = document.createElement("provatia-player");
 * player.addEventListener(ToolAnnouncedEvent.type, (event) => {
 *   if (event.tool.name === "calculator") {
 *     const calculator = document.createElement("button");
 *     calculator.slot = "tool-calculator";
 *     calculator.textContent = `Calculator (${event.tool.calculatorType ?? "basic"})`;
 *     player.append(calculator);
 *   }
 * });
 * player.addEventListener(ToolWithdrawnEvent.type, (event) => {
 *   player.querySelector(`[slot="tool-${event.tool.name}"]`)?.remove();
 * });
 * ```
 */
export class ToolAnnouncedEvent extends Event {
  static readonly type = "provatia-tool-announced";

  readonly tool: AnnouncedTool;

  constructor(tool: AnnouncedTool) {
    super(ToolAnnouncedEvent.type, { bubbles: true, composed: true });
    this.tool = tool;
  }
}

/**
 * A tool the player announced no longer applies as it was announced: a
 * companion material of an item the candidate has left, or one the next
 * item declares otherwise, which a `ToolAnnouncedEvent` then announces
 * again. The player shows nothing in the tool's slot until it announces
 * the tool again, and the host removes the element it assigned there.
 *
 * @example
 * ```ts
 * import { ToolWithdrawnEvent } from "@provatia/player";
 *
 * const player = document.createElement("provatia-player");
 * player.addEventListener(ToolWithdrawnEvent.type, (event) => {
 *   player.querySelector(`[slot="tool-${event.tool.name}"]`)?.remove();
 * });
 * ```
 */
export class ToolWithdrawnEvent extends Event {
  static readonly type = "provatia-tool-withdrawn";

  readonly tool: AnnouncedTool;

  constructor(tool: AnnouncedTool) {
    super(ToolWithdrawnEvent.type, { bubbles: true, composed: true });
    this.tool = tool;
  }
}

/**
 * A companion material the player announced has new asset URLs: the kernel
 * renews the grant in each URL before it expires, and the tool is otherwise
 * as announced. The host keeps the element it assigned to the tool's slot
 * and points it at the files `tool.materials` now names, since the old
 * URLs stop being served.
 *
 * @example
 * ```ts
 * import { ToolRenewedEvent } from "@provatia/player";
 *
 * const player = document.createElement("provatia-player");
 * player.addEventListener(ToolRenewedEvent.type, (event) => {
 *   const material = new DOMParser().parseFromString(
 *     event.tool.materials[0] ?? "<none/>",
 *     "application/xml",
 *   );
 *   const href = material.querySelector("qti-file-href")?.textContent;
 *   player
 *     .querySelector(`[slot="tool-${event.tool.name}"]`)
 *     ?.setAttribute("href", href ?? "");
 * });
 * ```
 */
export class ToolRenewedEvent extends Event {
  static readonly type = "provatia-tool-renewed";

  readonly tool: AnnouncedTool;

  constructor(tool: AnnouncedTool) {
    super(ToolRenewedEvent.type, { bubbles: true, composed: true });
    this.tool = tool;
  }
}

declare global {
  interface HTMLElementEventMap {
    "provatia-attempt-loaded": AttemptLoadedEvent;
    "provatia-position-changed": PositionChangedEvent;
    "provatia-attempt-completed": AttemptCompletedEvent;
    "provatia-player-failed": PlayerFailedEvent;
    "provatia-tool-announced": ToolAnnouncedEvent;
    "provatia-tool-withdrawn": ToolWithdrawnEvent;
    "provatia-tool-renewed": ToolRenewedEvent;
  }
}
