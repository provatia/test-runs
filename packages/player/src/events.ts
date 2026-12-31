import type {
  AttemptId,
  ItemKey,
  PositionChange,
} from "@provatia/kernel-client";

/**
 * The attempt is loaded and its first item is shown, or the attempt is
 * completed already.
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
 * A failure of the attempt, which its `Snapshot.failure` describes, dispatched
 * once for each new one; a failure to open the attempt, as `isOpening` says;
 * one of a move, a submission, an end, a break, a play, or the save of a
 * comment or a highlight that the candidate asked for; or content that a
 * component cannot show, or code that does not load. A refusal that the player
 * explains to the candidate is none: that of a comment or a break, and that of
 * a move, a submission, or an end which waits for time, for an answer, or for
 * one to be changed. When `error` is a `ProblemError` with status 401, the
 * kernel refused the candidate session token, and a host that obtains a new
 * candidate session token gives it to the player. After a failed move or end
 * the attempt is as the kernel has it, and the candidate may ask again.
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

  /** Whether the attempt could not be opened, so that the player shows none. */
  readonly isOpening: boolean;

  constructor(error: Error, isOpening = false) {
    super(PlayerFailedEvent.type, { bubbles: true, composed: true });
    this.error = error;
    this.isOpening = isOpening;
  }
}

declare global {
  interface HTMLElementEventMap {
    "provatia-attempt-loaded": AttemptLoadedEvent;
    "provatia-position-changed": PositionChangedEvent;
    "provatia-attempt-completed": AttemptCompletedEvent;
    "provatia-player-failed": PlayerFailedEvent;
  }
}
