/**
 * What the components dispatch. Each event leaves the shadow roots and
 * bubbles to the host, which listens for it by the `type` of its class, as
 * the example of {@link ResponseChangedEvent} does.
 */
import type { Move } from "@provatia/attempt-controller";
import type {
  FileId,
  ItemKey,
  QtiValue,
  ResponseId,
} from "@provatia/kernel-client";

import type { ToggledSupport } from "./accessibility/toggled-supports.js";

/**
 * A response the candidate gave through an interaction: dispatched by the
 * interaction's component, it bubbles out of the item renderer to the host.
 * A portable custom interaction reports its state with it, which the
 * kernel keeps for the interaction. The item renderer names in `item` the
 * item that showed the interaction.
 *
 * @example
 * ```ts
 * import { ResponseChangedEvent, loadLocale } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(ResponseChangedEvent.type, (event) => {
 *   console.log(event.identifier, event.value, event.state);
 * });
 * ```
 */
export class ResponseChangedEvent extends Event {
  static readonly type = "provatia-response-changed";

  /** The identifier of the response the interaction is bound to. */
  readonly identifier: ResponseId;

  /**
   * The response, in the JSON binding of QTI values, or `undefined` where a
   * portable custom interaction reported its state alone, as the one it
   * starts in: the response is then the one before, and a default of the
   * content is no answer of the candidate's.
   */
  readonly value: QtiValue | undefined;

  /**
   * The state a portable custom interaction reported with the response,
   * opaque, where it reported one.
   */
  readonly state: string | undefined;

  /**
   * The key of the item whose rendering showed the interaction, which the
   * item renderer sets as the event leaves it where the host gave it one:
   * the renderer keeps showing an item until its portable custom
   * interactions complete, after the host gives it the next.
   */
  item: ItemKey | undefined;

  constructor(
    identifier: ResponseId,
    value: QtiValue | undefined,
    state?: string,
  ) {
    super(ResponseChangedEvent.type, { bubbles: true, composed: true });
    this.identifier = identifier;
    this.value = value;
    this.state = state;
    this.item = undefined;
  }
}

/**
 * The candidate began to change a response whose component reports it once
 * the change pauses, as a field of text does, or ends, as a recording does:
 * dispatched by the component with the first change it has not reported, it
 * bubbles out of the item renderer to the host, and a
 * {@link ResponseChangedEvent} for the component's response follows it, or a
 * {@link ResponseKeptEvent} where the change does not come.
 */
export class ResponseDelayedEvent extends Event {
  static readonly type = "provatia-response-delayed";

  constructor() {
    super(ResponseDelayedEvent.type, { bubbles: true, composed: true });
  }
}

/**
 * The change a component told of by a {@link ResponseDelayedEvent} did not
 * come, and its response stays as it was: as when a file chosen cannot be
 * read, and the one chosen before is held by the kernel alone. It bubbles
 * out of the item renderer to the host.
 */
export class ResponseKeptEvent extends Event {
  static readonly type = "provatia-response-kept";

  constructor() {
    super(ResponseKeptEvent.type, { bubbles: true, composed: true });
  }
}

/**
 * The candidate began a play of the media of a media interaction: dispatched by
 * the interaction's component in place of a `ResponseChangedEvent`, since the
 * kernel counts the plays itself, it bubbles out of the item renderer to the
 * host, which has the play counted. The item renderer names in `item` the item
 * that showed the interaction, as it does for a `ResponseChangedEvent`.
 */
export class MediaPlayedEvent extends Event {
  static readonly type = "provatia-media-played";

  /** The identifier of the response the interaction is bound to. */
  readonly identifier: ResponseId;

  /** The plays the interaction has counted, this one included. */
  readonly plays: number;

  /** The key of the item whose rendering showed the interaction. */
  item: ItemKey | undefined;

  constructor(identifier: ResponseId, plays: number) {
    super(MediaPlayedEvent.type, { bubbles: true, composed: true });
    this.identifier = identifier;
    this.plays = plays;
    this.item = undefined;
  }
}

/**
 * A component shows a file that a response names by its `id` alone, as the
 * kernel gives one, and asks for its bytes: dispatched by the drawing
 * interaction, and by the recording interaction as the candidate plays their
 * recording, it bubbles out of the item renderer to the host, whose listener
 * sets {@link RetrieveFileEvent.bytes}. Where none does, or the promise
 * rejects, the interaction says that the drawing could not be loaded, or the
 * recording not played, and asks again as the candidate does.
 *
 * @example
 * ```ts
 * import { CandidateClient } from "@provatia/kernel-client";
 * import { RetrieveFileEvent } from "@provatia/player-components";
 *
 * const client = await CandidateClient.connect({
 *   baseUrl: "https://kernel.example",
 *   candidateSessionToken: "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>",
 * });
 * const item = document.createElement("provatia-item");
 * item.addEventListener(RetrieveFileEvent.type, (event) => {
 *   event.bytes = client.file(event.file);
 * });
 * ```
 */
export class RetrieveFileEvent extends Event {
  static readonly type = "provatia-retrieve-file";

  readonly file: FileId;

  /** The bytes of the file, which the host sets as the event reaches it. */
  bytes: Promise<Blob> | undefined;

  constructor(file: FileId) {
    super(RetrieveFileEvent.type, { bubbles: true, composed: true });
    this.file = file;
  }
}

/**
 * The candidate asks to move to another item: dispatched by the navigation,
 * the progress, and the answer check, it bubbles to the host, which makes the
 * move. One that names the item on screen asks to go back to it.
 */
export class NavigateEvent extends Event {
  static readonly type = "provatia-navigate";

  /** The move the candidate asks for. */
  readonly move: Move;

  constructor(move: Move) {
    super(NavigateEvent.type, { bubbles: true, composed: true });
    this.move = move;
  }
}

/**
 * The candidate asks for the page that comes before the end, which shows
 * what is still open: dispatched by the navigation and the progress, it
 * bubbles to the host, which shows a `<provatia-answer-check>`.
 */
export class CheckAnswersEvent extends Event {
  static readonly type = "provatia-check-answers";

  constructor() {
    super(CheckAnswersEvent.type, { bubbles: true, composed: true });
  }
}

/**
 * The candidate flags a question to come back to it, or takes the flag off:
 * dispatched by the progress, it bubbles to the host, which keeps the flags
 * and gives them to the progress and the answer check.
 */
export class FlagItemEvent extends Event {
  static readonly type = "provatia-flag-item";

  readonly item: ItemKey;

  /** Whether the candidate flags it, or else takes the flag off. */
  readonly isFlagged: boolean;

  constructor(item: ItemKey, isFlagged: boolean) {
    super(FlagItemEvent.type, { bubbles: true, composed: true });
    this.item = item;
    this.isFlagged = isFlagged;
  }
}

/**
 * The candidate asks to end the test: dispatched by the answer check, it
 * bubbles to the host, which ends the attempt.
 */
export class EndTestEvent extends Event {
  static readonly type = "provatia-end-test";

  constructor() {
    super(EndTestEvent.type, { bubbles: true, composed: true });
  }
}

/**
 * The candidate asks to end the attempt at the item on screen: dispatched
 * by an end-attempt interaction, in place of a `ResponseChangedEvent`,
 * since the kernel's submission sets its response to true, and by a
 * portable custom interaction that calls `ondone`, it bubbles out of the
 * item renderer to the host, which submits the item.
 */
export class SubmitItemEvent extends Event {
  static readonly type = "provatia-submit-item";

  /**
   * The identifier of the response the end-attempt interaction that asks
   * is bound to, which the submission sets to true; `undefined` when no
   * end-attempt interaction asks.
   */
  readonly interaction: ResponseId | undefined;

  constructor(interaction?: ResponseId) {
    super(SubmitItemEvent.type, { bubbles: true, composed: true });
    this.interaction = interaction;
  }
}

/**
 * The candidate asks to save a comment on the item on screen: dispatched
 * by the comment component, it bubbles to the host, which saves it.
 */
export class SaveCommentEvent extends Event {
  static readonly type = "provatia-save-comment";

  /** The comment's text, in place of any saved before. */
  readonly comment: string;

  constructor(comment: string) {
    super(SaveCommentEvent.type, { bubbles: true, composed: true });
    this.comment = comment;
  }
}

/**
 * The candidate asked to turn a support on or off: dispatched by a
 * `<provatia-support-toggle>`, it bubbles to the host, which turns the
 * support on or off and gives the components the supports turned on.
 */
export class ToggleSupportEvent extends Event {
  static readonly type = "provatia-toggle-support";

  /** The support, by the name of its element in a PNP document. */
  readonly support: ToggledSupport;

  /** Whether the candidate asks for the support on, or else off. */
  readonly isOn: boolean;

  constructor(support: ToggledSupport, isOn: boolean) {
    super(ToggleSupportEvent.type, { bubbles: true, composed: true });
    this.support = support;
    this.isOn = isOn;
  }
}

/**
 * A component cannot show the content it was given, or part of it: the markup
 * is not one it can show, an {@link InvalidItemMarkupError}; a portable custom
 * interaction cannot be constructed, an {@link InteractionConstructionError},
 * or gives a response that cannot be read, an {@link UnreadableResponseError};
 * an image a component draws cannot be loaded, an {@link UnloadableImageError};
 * code that the content, a support, or the highlights wait for, such as that of
 * an interaction's component, failed to load; or the file of a catalog card
 * cannot be downloaded. Dispatched by the item renderer, the modal feedback,
 * the test feedback, an interaction's component, and the download control of a
 * catalog card, it bubbles to the host.
 *
 * @example
 * ```ts
 * import {
 *   InvalidItemMarkupError,
 *   RenderingFailedEvent,
 *   loadLocale,
 * } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(RenderingFailedEvent.type, (event) => {
 *   console.log(
 *     event.error instanceof InvalidItemMarkupError
 *       ? `the item is not one the player can show: ${event.error.message}`
 *       : `part of the item cannot be shown: ${event.error.message}`,
 *   );
 * });
 * ```
 */
export class RenderingFailedEvent extends Event {
  static readonly type = "provatia-rendering-failed";

  /** Why the content, or part of it, cannot be shown. */
  readonly error: Error;

  constructor(error: Error) {
    super(RenderingFailedEvent.type, { bubbles: true, composed: true });
    this.error = error;
  }
}

declare global {
  interface HTMLElementEventMap {
    "provatia-response-changed": ResponseChangedEvent;
    "provatia-response-delayed": ResponseDelayedEvent;
    "provatia-response-kept": ResponseKeptEvent;
    "provatia-media-played": MediaPlayedEvent;
    "provatia-retrieve-file": RetrieveFileEvent;
    "provatia-navigate": NavigateEvent;
    "provatia-check-answers": CheckAnswersEvent;
    "provatia-flag-item": FlagItemEvent;
    "provatia-end-test": EndTestEvent;
    "provatia-submit-item": SubmitItemEvent;
    "provatia-save-comment": SaveCommentEvent;
    "provatia-toggle-support": ToggleSupportEvent;
    "provatia-rendering-failed": RenderingFailedEvent;
  }
}
