import type {
  QtiValue,
  ResponseConstraint,
  ResponseId,
} from "@provatia/kernel-client";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { moveFocus } from "@provatia/tokens/presses";
import {
  css,
  type CSSResultGroup,
  html,
  nothing,
  type PropertyValues,
} from "lit";

import {
  type ActiveSupports,
  NO_SUPPORTS,
} from "../accessibility/active-supports.js";
import { ResponseChangedEvent } from "../events.js";
import type { Strings } from "../locales/locale.js";
import type { RenderContext } from "../content/registry.js";
import type { ResponseDeclaration } from "../content/response-declaration.js";
import { referencedElements } from "./aria.js";
import type { InteractionComponent } from "./renderer.js";
import { slotted } from "./slotted.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * The styles the built-in interactions share: the ring of the focus, the
 * prompt, which asks the question, and the messages of the constraints
 * beneath the interaction.
 */
export const INTERACTION_STYLES: CSSResultGroup = [
  FOCUS,
  css`
    [part="prompt"] {
      margin-block-end: var(--provatia-semantic-space-gap-large);
      font-size: var(--provatia-semantic-font-size-question);
      font-weight: var(--provatia-semantic-font-weight-strong);
      line-height: var(--provatia-semantic-font-line-height-question);
    }
    ::slotted([slot="messages"]) {
      display: block;
      margin-block-start: var(--provatia-semantic-space-gap-small);
      color: var(--provatia-semantic-color-status-error);
    }
  `,
];

/** The interactions that stand in the text as its gaps. */
const GAPS = "qti-text-entry-interaction, qti-inline-choice-interaction";

/**
 * The layout of an interaction in the running text, its first child the
 * line of its controls: that line sits on the baseline of the text around
 * it, as the first item of a column does, and the messages of the
 * constraints beneath it. The controls alone set the interaction's width,
 * so that a message moves no text of the line; a message wider than the
 * controls runs on past their end, or, where that is past the end of the
 * content, past their start, below the text of the line. It wraps at half the
 * width of the narrowest column, so that one of the two has room for it. A
 * field fills the width of the interaction, which a class
 * `qti-input-width-<n>` of the shared vocabulary may set.
 */
export const INLINE_INTERACTION_STYLES = css`
  :host {
    display: inline-flex;
    flex-direction: column;
    max-width: 100%;
  }
  .provatia-field-control {
    min-inline-size: max(var(--provatia-semantic-size-target), 100%);
  }
  .messages {
    display: flex;
    contain: inline-size;
  }
  ::slotted([slot="messages"]) {
    flex-shrink: 0;
    max-inline-size: max(100%, 0.5 * var(--provatia-semantic-size-column));
  }
  :host([data-message-before]) .messages {
    justify-content: flex-end;
  }
`;

/**
 * The attribute of the QTI 3 shared vocabulary that declares the author's
 * message of each constraint that has one, as sections 1.2.1.8 to
 * 1.2.10.4 of the vocabulary define them for the minimum and the maximum
 * of choices or associations and for the pattern mask.
 */
const AUTHOR_MESSAGES: Partial<Record<ResponseConstraint, string>> = {
  min_choices: "data-min-selections-message",
  min_associations: "data-min-selections-message",
  max_choices: "data-max-selections-message",
  max_associations: "data-max-selections-message",
  pattern_mask: "data-patternmask-message",
};

/**
 * Why a component refuses an action of the candidate: a selection past
 * `max-choices` or `max-associations`, the constraint it would break; a pair,
 * or a choice placed in a gap, that the match groups forbid, that is made
 * already, or for which a choice's `match-max` leaves no room; a choice that
 * its `match-max` leaves out of any further one; and text that is not the
 * number, or the whole number, that the response holds.
 */
export type Refusal =
  | "max_choices"
  | "max_associations"
  | "unpairable"
  | "used_up"
  | "not_number"
  | "not_whole";

/** The locale's message of what breaks no constraint of the kernel's. */
function ownMessage(
  refusal: Exclude<Refusal, ResponseConstraint>,
  { answer, association }: Strings,
): string {
  switch (refusal) {
    case "unpairable":
      return association.unpairable;
    case "used_up":
      return association.usedUp;
    case "not_number":
      return answer.notNumber;
    case "not_whole":
      return answer.notWhole;
  }
}

/** Whether `refusal` is one of {@link ownMessage}'s. */
function isOwn(
  refusal: ResponseConstraint | Refusal,
): refusal is Exclude<Refusal, ResponseConstraint> {
  return ["unpairable", "used_up", "not_number", "not_whole"].includes(refusal);
}

/**
 * The element that shows the messages of the constraints: a child of the
 * component, so that it can describe the host through `ElementInternals`
 * and a field of the shadow root, and a live region, so that a refusal
 * past the maximum is announced as it happens.
 */
function messagesElement(): HTMLElement {
  const element = slotted(
    "span",
    "messages",
    document.createDocumentFragment(),
  );
  element.setAttribute("aria-live", "polite");
  return element;
}

/**
 * What every built-in interaction component is: the properties the item
 * renderer gives an {@link InteractionComponent}, the locale of its
 * interface strings, its prompt, and the report of a response the
 * candidate gives.
 */
export abstract class InteractionElement
  extends LocalizedElement
  implements InteractionComponent
{
  static override properties = {
    responseIdentifier: { attribute: false },
    interaction: { attribute: false },
    context: { attribute: false },
    declaration: { attribute: false },
    response: { attribute: false },
    brokenConstraints: { attribute: false },
    readOnly: { attribute: false },
    supports: { attribute: false },
  };

  declare responseIdentifier: ResponseId;
  declare interaction: Element;
  declare context: RenderContext;
  declare declaration: ResponseDeclaration | undefined;
  declare response: QtiValue | undefined;
  declare brokenConstraints: readonly ResponseConstraint[];
  declare readOnly: boolean;
  declare supports: ActiveSupports;

  /** Whether the interaction has a prompt, which the slot `prompt` shows. */
  protected hasPrompt = false;

  /**
   * The component's own accessibility semantics, which it gives its host.
   * The ARIA attributes content gives the interaction, which the item
   * renderer gives the host, override them, as an author's attributes
   * override the defaults of a custom element.
   */
  protected readonly internals = this.attachInternals();

  /**
   * The constraints the kernel named whose messages show: those last given,
   * until the candidate changes the response.
   */
  #broken: readonly ResponseConstraint[] = [];
  /**
   * Why the component refused the candidate's last action, whose message
   * shows until the candidate's next accepted change.
   */
  #refused: Refusal | undefined;
  readonly #messages = messagesElement();
  /** The text of the messages shown, which a change of the list replaces. */
  #shown = "";

  constructor() {
    super();
    this.response = undefined;
    this.brokenConstraints = [];
    this.readOnly = false;
    this.supports = NO_SUPPORTS;
  }

  /**
   * Reports `value` as {@link report} does; not while read-only, as a drag
   * begun before may end then.
   */
  respond(value: QtiValue): void {
    if (!this.readOnly) {
      this.report(value);
    }
  }

  /**
   * Shows, until the candidate's next accepted change, why the component
   * refused the candidate's action: `refusal`.
   */
  refuse(refusal: Refusal): void {
    this.#refused = refusal;
    this.requestUpdate();
  }

  /**
   * Records `value` as the response the interaction shows and reports it, with
   * `state` where it has one, with a `ResponseChangedEvent`: also one that the
   * candidate gave before the interaction became read-only.
   */
  protected report(value: QtiValue, state?: string): void {
    this.response = value;
    this.noteChange();
    this.dispatchEvent(
      new ResponseChangedEvent(this.responseIdentifier, value, state),
    );
  }

  /**
   * Marks a host that is a radio group read-only while the interaction is,
   * since WAI-ARIA 1.2 gives `aria-readonly` to a radio group, not to its
   * radio buttons, nor to a group, whose controls each carry their own
   * state; and shows the messages of the constraints, which describe the
   * interaction once it is rendered.
   */
  protected override update(changed: PropertyValues<this>): void {
    if (changed.has("brokenConstraints")) {
      this.#broken = this.brokenConstraints;
    }
    this.internals.ariaReadOnly =
      this.readOnly && this.internals.role === "radiogroup" ? "true" : null;
    this.#showMessages();
    super.update(changed);
    this.#placeMessages();
    this.#describe();
  }

  /**
   * The field of the shadow root that carries the interaction's ARIA
   * attributes, once rendered, which the messages describe in place of the
   * host; none by default.
   */
  protected describedField(): Element | null {
    return null;
  }

  /**
   * What the component itself has describe that field, between the
   * descriptions the interaction declares and the messages; nothing by
   * default.
   */
  protected fieldDescriptions(): readonly Element[] {
    return [];
  }

  /**
   * Hides the messages of the constraints, which the candidate's change of
   * the response answers.
   */
  protected noteChange(): void {
    this.#broken = [];
    this.#refused = undefined;
    this.requestUpdate();
  }

  /**
   * The rendering of the interaction's `qti-prompt` for the slot `prompt`,
   * the one item of the list, or no item where it has no prompt.
   */
  protected promptContent(): HTMLElement[] {
    const prompt = [...this.interaction.children].find(
      (child) => child.localName === "qti-prompt",
    );
    const rendered =
      prompt === undefined ? undefined : this.context.renderElement(prompt);
    this.hasPrompt = rendered !== undefined;
    return rendered === undefined ? [] : [slotted("div", "prompt", rendered)];
  }

  /**
   * Gives the host the role `role`, a group of the interaction's controls,
   * named by its prompt, the child the component shows through the slot
   * `prompt`, unless content names the interaction itself.
   */
  protected groupHost(role: "group" | "radiogroup"): void {
    this.internals.role = role;
    const prompt = this.querySelector(':scope > [slot="prompt"]');
    this.internals.ariaLabelledByElements =
      prompt === null || this.isNamed ? null : [prompt];
  }

  /**
   * Focuses, once the component has updated, the first element of its
   * shadow root that one of `selectors` names, tried in order: the control
   * that takes the place of one the update removes, so that the focus stays
   * in the interaction.
   */
  protected focusAfterUpdate(...selectors: readonly string[]): void {
    // An update never rejects, so nothing is lost.
    void this.updateComplete.then(() => {
      moveFocus(() => {
        selectors
          .map((selector) =>
            this.renderRoot.querySelector<HTMLElement | SVGElement>(selector),
          )
          .find((found) => found !== null)
          ?.focus();
      });
    });
  }

  /**
   * Focuses, once the component has updated, the control `selector` names,
   * which the candidate's key moves to, or which the update moved with its
   * choice: the next press is meant for it.
   */
  protected keepFocusAfterUpdate(selector: string): void {
    void this.updateComplete.then(() => {
      this.renderRoot
        .querySelector<HTMLElement | SVGElement>(selector)
        ?.focus();
    });
  }

  /**
   * The message of `constraint`, or of a refusal: the one the interaction
   * declares for it, in the language of the content, or the locale's, in the
   * locale's.
   */
  #messageOf(constraint: ResponseConstraint | Refusal): HTMLElement {
    const attribute = isOwn(constraint)
      ? undefined
      : AUTHOR_MESSAGES[constraint];
    const declared =
      attribute === undefined ? null : this.interaction.getAttribute(attribute);
    const message = document.createElement("span");
    if (declared === null) {
      message.lang = this.locale.language;
      const { strings } = this.locale;
      message.textContent = isOwn(constraint)
        ? ownMessage(constraint, strings)
        : strings.constraints[constraint];
    } else {
      message.textContent = declared;
    }
    return message;
  }

  /**
   * Keeps the element of the messages a child of the component, whose
   * content the component replaces when it renders the interaction again,
   * and shows in it the message of each constraint to show, each on a line
   * of its own, replaced only when the list changes, so that the live
   * region announces each once.
   */
  #showMessages(): void {
    if (this.#messages.parentNode !== this) {
      this.append(this.#messages);
    }
    const messages = [
      ...new Set([
        ...this.#broken,
        ...(this.#refused === undefined ? [] : [this.#refused]),
      ]),
    ].map((constraint) => this.#messageOf(constraint));
    const shown = messages
      .map((message) => `${message.lang} ${message.textContent}`)
      .join("\n");
    if (shown !== this.#shown) {
      this.#shown = shown;
      this.#messages.replaceChildren(
        ...messages.flatMap((message, index) =>
          index === 0 ? [message] : [document.createElement("br"), message],
        ),
      );
    }
  }

  /**
   * Has the messages of an interaction in the running text run past the start
   * of its controls where they would run past the end of the content.
   */
  #placeMessages(): void {
    const root = this.getRootNode();
    if (!(root instanceof ShadowRoot) || !this.#messages.hasChildNodes()) {
      return;
    }
    this.removeAttribute("data-message-before");
    const content = root.host.getBoundingClientRect();
    const messages = this.#messages.getBoundingClientRect();
    this.toggleAttribute(
      "data-message-before",
      messages.right > content.right || messages.left < content.left,
    );
  }

  /**
   * Has the messages describe the interaction, marked invalid while the
   * kernel's show: the host, through `ElementInternals`, or, once rendered,
   * the field that carries the interaction's ARIA attributes, after the
   * descriptions the interaction declares and the component's own, its `aria-invalid` the
   * interaction's while no message of the kernel's shows.
   */
  #describe(): void {
    const field = this.describedField();
    const hasMessages = this.#messages.childElementCount > 0;
    const isInvalid = this.#broken.length > 0;
    this.internals.ariaDescribedByElements =
      field === null && hasMessages ? [this.#messages] : null;
    this.internals.ariaInvalid = field === null && isInvalid ? "true" : null;
    if (field === null) {
      return;
    }
    const descriptions = [
      ...referencedElements(this.interaction, "aria-describedby", this),
      ...this.fieldDescriptions(),
      ...(hasMessages ? [this.#messages] : []),
    ];
    // An empty list would leave an empty attribute on the field.
    field.ariaDescribedByElements =
      descriptions.length === 0 ? null : descriptions;
    field.ariaInvalid = isInvalid
      ? "true"
      : this.interaction.getAttribute("aria-invalid");
  }

  /**
   * Whether content names the interaction, through `aria-label` or
   * `aria-labelledby`, which the item renderer also gives the host, so
   * that no name of the component's replaces it.
   */
  protected get isNamed(): boolean {
    return (
      this.interaction.hasAttribute("aria-label") ||
      this.interaction.hasAttribute("aria-labelledby")
    );
  }

  /**
   * The hidden name of a field that content does not name, the locale's
   * `answer.label`, which the field refers to as `answer-label`; and of one
   * gap of several in the item, its place among them, those the content names
   * counted too.
   */
  protected answerLabelTemplate() {
    const { answer } = this.locale.strings;
    const gaps = [...this.interaction.ownerDocument.querySelectorAll(GAPS)];
    const place = gaps.indexOf(this.interaction) + 1;
    return html`<span id="answer-label" lang=${this.locale.language} hidden
      >${
        place > 0 && gaps.length > 1
          ? answer.place(place, gaps.length)
          : answer.label
      }</span
    >`;
  }

  /** The messages of the constraints, shown beneath the interaction. */
  protected messagesTemplate() {
    return html`<div class="messages"><slot name="messages"></slot></div>`;
  }

  /** The prompt, shown through its slot, where the interaction has one. */
  protected promptTemplate() {
    return this.hasPrompt
      ? html`<div id="prompt" part="prompt"><slot name="prompt"></slot></div>`
      : nothing;
  }
}
