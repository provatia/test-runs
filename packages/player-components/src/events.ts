import type { Move } from "@provatia/attempt-controller";
import type { ItemKey, QtiValue, ResponseId } from "@provatia/kernel-client";

import type { AppliedSupport } from "./accessibility/active-supports.js";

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

  /** The response, in the JSON binding of QTI values. */
  readonly value: QtiValue;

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

  constructor(identifier: ResponseId, value: QtiValue, state?: string) {
    super(ResponseChangedEvent.type, { bubbles: true, composed: true });
    this.identifier = identifier;
    this.value = value;
    this.state = state;
    this.item = undefined;
  }
}

/**
 * The candidate began to change a response whose component reports it once
 * the change pauses, as a field of text does: dispatched by the component
 * with the first change it has not reported, it bubbles out of the item
 * renderer to the host, and a {@link ResponseChangedEvent} for the
 * component's response follows it, or a {@link ResponseKeptEvent} where
 * the change does not come.
 *
 * @example
 * ```ts
 * import { ResponseDelayedEvent, loadLocale } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(ResponseDelayedEvent.type, () => {
 *   console.log("the candidate is typing");
 * });
 * ```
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
 * The candidate began a play of the media of a media interaction: dispatched by the interaction's component in place of a
 * `ResponseChangedEvent`, since the kernel counts the plays itself, it
 * bubbles out of the item renderer to the host, which has the play
 * counted. The item renderer names in `item` the item that showed the
 * interaction, as it does for a `ResponseChangedEvent`.
 *
 * @example
 * ```ts
 * import { MediaPlayedEvent, loadLocale } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(MediaPlayedEvent.type, (event) => {
 *   console.log(`${event.identifier} played ${event.plays} times`);
 * });
 * ```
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
 * The candidate asks to move to another item: dispatched by the navigation,
 * the progress, and the answer check, it bubbles to the host, which makes the
 * move. One that names the item on screen asks to go back to it.
 *
 * @example
 * ```ts
 * import { NavigateEvent, loadLocale } from "@provatia/player-components";
 *
 * const navigation = document.createElement("provatia-navigation");
 * navigation.locale = await loadLocale(["en"]);
 * navigation.addEventListener(NavigateEvent.type, (event) => {
 *   console.log(event.move);
 * });
 * ```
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
 *
 * @example
 * ```ts
 * import { CheckAnswersEvent, loadLocale } from "@provatia/player-components";
 *
 * const navigation = document.createElement("provatia-navigation");
 * navigation.locale = await loadLocale(["en"]);
 * navigation.addEventListener(CheckAnswersEvent.type, () => {
 *   console.log("the candidate asks what is still open");
 * });
 * ```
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
 *
 * @example
 * ```ts
 * import { FlagItemEvent, loadLocale } from "@provatia/player-components";
 *
 * const progress = document.createElement("provatia-progress");
 * progress.locale = await loadLocale(["en"]);
 * progress.addEventListener(FlagItemEvent.type, (event) => {
 *   console.log(`${event.item} ${event.isFlagged ? "flagged" : "not flagged"}`);
 * });
 * ```
 */
export class FlagItemEvent extends Event {
  static readonly type = "provatia-flag-item";

  /** The key of the item. */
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
 *
 * @example
 * ```ts
 * import { EndTestEvent, loadLocale } from "@provatia/player-components";
 *
 * const check = document.createElement("provatia-answer-check");
 * check.locale = await loadLocale(["en"]);
 * check.addEventListener(EndTestEvent.type, () => {
 *   console.log("the candidate asks to end the test");
 * });
 * ```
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
 *
 * @example
 * ```ts
 * import { SubmitItemEvent, loadLocale } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(SubmitItemEvent.type, (event) => {
 *   console.log("the candidate asks to submit the item", event.interaction);
 * });
 * ```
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
 *
 * @example
 * ```ts
 * import { SaveCommentEvent, loadLocale } from "@provatia/player-components";
 *
 * const comment = document.createElement("provatia-comment");
 * comment.locale = await loadLocale(["en"]);
 * comment.addEventListener(SaveCommentEvent.type, (event) => {
 *   console.log(`the candidate comments: ${event.comment}`);
 * });
 * ```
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
 *
 * @example
 * ```ts
 * import { ToggleSupportEvent, loadLocale } from "@provatia/player-components";
 * import "@provatia/player-components/support-toggle";
 *
 * const toggle = document.createElement("provatia-support-toggle");
 * toggle.locale = await loadLocale(["en"]);
 * toggle.addEventListener(ToggleSupportEvent.type, (event) => {
 *   console.log(`${event.support} turned ${event.isOn ? "on" : "off"}`);
 * });
 * ```
 */
export class ToggleSupportEvent extends Event {
  static readonly type = "provatia-toggle-support";

  /** The support, by the name of its element in a PNP document. */
  readonly support: AppliedSupport;

  /** Whether the candidate asks for the support on, or else off. */
  readonly isOn: boolean;

  constructor(support: AppliedSupport, isOn: boolean) {
    super(ToggleSupportEvent.type, { bubbles: true, composed: true });
    this.support = support;
    this.isOn = isOn;
  }
}

/**
 * A component cannot show the content it was given, or part of it: the
 * markup is not one it can show, an {@link InvalidItemMarkupError}; a
 * module a renderer waits for, such as that of an interaction's component,
 * failed to load; an image a component draws cannot be loaded, an
 * {@link UnloadableImageError}; or the file of a catalog card cannot be
 * downloaded. Dispatched by the item renderer, the modal feedback, the
 * test feedback, an interaction's component, and the download control of
 * a catalog card, it bubbles to the host.
 *
 * @example
 * ```ts
 * import { RenderingFailedEvent, loadLocale } from "@provatia/player-components";
 *
 * const item = document.createElement("provatia-item");
 * item.locale = await loadLocale(["en"]);
 * item.addEventListener(RenderingFailedEvent.type, (event) => {
 *   console.log(`part of the item cannot be shown: ${event.error.message}`);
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
