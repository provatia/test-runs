import type {
  QtiValue,
  ResponseConstraint,
  ResponseId,
} from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { moveFocus } from "@provatia/tokens/presses";
import {
  css,
  type CSSResultGroup,
  html,
  nothing,
  type PropertyValues,
} from "lit";
import { keyed } from "lit/directives/keyed.js";

import {
  type ActiveSupports,
  NO_SUPPORTS,
} from "../accessibility/active-supports.js";
import { ResponseChangedEvent } from "../events.js";
import type { Writing } from "../content/formula-on-one-line.js";
import type { Locale } from "../locales/locale.js";
import type { RenderContext } from "../content/registry.js";
import type { ResponseDeclaration } from "../content/response-declaration.js";
import { isNull, responseOf } from "../content/response-values.js";
import type { InteractionComponent } from "./renderer.js";
import { slotted } from "./slotted.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * The styles the built-in interactions share: the ring of the focus, buttons,
 * the prompt, which asks the question, beneath the interaction the control
 * that takes the answer back and the messages of the constraints, and what is
 * told to a screen reader alone.
 */
export const INTERACTION_STYLES: CSSResultGroup = [
  FOCUS,
  BUTTON,
  css`
    [part="prompt"] {
      margin-block-end: var(--provatia-semantic-space-gap-large);
      font-size: var(--provatia-semantic-font-size-question);
      font-weight: var(--provatia-semantic-font-weight-strong);
      line-height: var(--provatia-semantic-font-line-height-question);
    }
    .clear {
      margin-block-start: var(--provatia-semantic-space-gap-small);
    }
    .clear:not([data-shown]) {
      visibility: hidden;
    }
    ::slotted([slot="messages"]) {
      display: block;
      margin-block-start: var(--provatia-semantic-space-gap-small);
    }
    /* Text in a colour of the theme stands on the theme's background too,
       since the content may bring a dark one. */
    [role="alert"],
    ::slotted([slot="messages"]) {
      background: var(--provatia-semantic-color-surface-default);
      color: var(--provatia-semantic-color-status-error);
    }
    ::slotted([data-hint]) {
      color: var(--provatia-semantic-color-text-muted);
    }
    .provatia-button[data-variant="text"] {
      background: var(--provatia-semantic-color-surface-default);
    }
    @media (hover: hover) {
      .provatia-button[data-variant="text"]:hover {
        background: var(--provatia-semantic-color-surface-sunken);
      }
    }
    .told {
      position: absolute;
      width: var(--provatia-semantic-size-border-default);
      height: var(--provatia-semantic-size-border-default);
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  `,
];

/** The attributes that ask for an answer, of an interaction or its choices. */
const MINIMA = ["min-choices", "min-associations", "match-min"];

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

/** What a component says in the words of the locale. */
export type Words = (locale: Locale) => string;

/**
 * Why a component refuses an action of the candidate: the constraint it would
 * break, for which content may have a message of its own, or what the locale
 * says of it.
 */
export type Refusal = ResponseConstraint | Words;

/** An answer that the control beneath an interaction gives. */
interface OfferedAnswer {
  readonly value: QtiValue;
  /** What the control says, and what is told once it is pressed. */
  readonly control: string;
  readonly told: string;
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
    nameOf: { attribute: false },
  };

  declare responseIdentifier: ResponseId;
  declare interaction: Element;
  declare context: RenderContext;
  declare declaration: ResponseDeclaration | undefined;
  declare response: QtiValue | undefined;
  declare brokenConstraints: readonly ResponseConstraint[];
  declare readOnly: boolean;
  declare supports: ActiveSupports;

  /**
   * What names a control by its words and content, and what the prompt names,
   * where a browser would leave a formula out, and how text gives a formula:
   * all given by `nameFormulas`, whose code loads where the interaction holds
   * one.
   */
  declare nameOf:
    | ((...parts: readonly (Element | string)[]) => string | undefined)
    | undefined;
  declare promptName: string | undefined;
  declare writing: Writing | undefined;

  /** Whether the interaction has a prompt, which the slot `prompt` shows. */
  protected hasPrompt = false;

  /**
   * Whether the interaction has taken answers since the component was created:
   * it is only read until then, as in a review or by a marker.
   */
  protected wasOpen = false;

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
  /** Whether that action was an answer, which the interaction still shows. */
  #isUnsaved = false;
  /** What the status region says to a screen reader. */
  #told: Words | undefined;
  /** The answer taken back, which the control beneath would restore. */
  #cleared: QtiValue | undefined;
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
   * Whether the interaction shows an answer that it did not give, and says
   * beside itself why.
   */
  get isUnsaved(): boolean {
    return this.#isUnsaved;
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
   * refused the candidate's action: `refusal`; or the answer it shows, which
   * then is unsaved.
   */
  refuse(refusal: Refusal, isUnsaved = false): void {
    this.#refused = refusal;
    this.#isUnsaved = isUnsaved;
    this.requestUpdate();
  }

  /**
   * Has a screen reader hear `words`, until the candidate's next accepted
   * change: what an action did that the control it was done by does not say.
   */
  tell(words: Words): void {
    this.#told = words;
    this.requestUpdate();
  }

  /**
   * Focuses, once the component has updated, the first element of its
   * shadow root that one of `selectors` names, tried in order: the control
   * that takes the place of one the update removes, so that the focus stays
   * in the interaction.
   */
  focusAfterUpdate(...selectors: readonly string[]): void {
    // An update rejects only where rendering throws, which the browser then
    // reports.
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
   * Renders what the interaction shows of its content as children of the
   * component, which its slots show: its prompt, and what a subclass adds.
   * Called once, before the component first renders.
   */
  protected renderContent(): void {
    this.replaceChildren(...this.promptContent());
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    this.wasOpen ||= !this.readOnly;
    if (!this.hasUpdated) {
      this.renderContent();
      this.append(this.#messages);
      if (this.interaction.querySelector("math, sup, sub") !== null) {
        this.context.waitFor(async () => {
          const { nameFormulas } = await import("./formula-names.js");
          nameFormulas(this, this.internals);
        });
      }
    }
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
    const focused = this.shadowRoot?.activeElement;
    const isByKeyboard = focused?.matches(":focus-visible") === true;
    super.update(changed);
    this.describe(
      this.#messages.hasChildNodes() ? [this.#messages] : [],
      this.#broken.length > 0 || this.#isUnsaved,
    );
    if (focused) {
      this.#keepFocus(focused as HTMLElement | SVGElement, isByKeyboard);
    }
  }

  /**
   * Hides the messages of the constraints and what the status region says,
   * which the candidate's change of the response answers, and lets go of the
   * answer taken back.
   */
  protected noteChange(): void {
    this.#broken = [];
    this.#refused = undefined;
    this.#isUnsaved = false;
    this.#told = undefined;
    this.#cleared = undefined;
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
   * The message of `refusal`: the one the interaction declares for the
   * constraint, in the language of the content, or the locale's, in the
   * locale's.
   */
  #messageOf(refusal: Refusal): HTMLElement {
    const message = document.createElement("span");
    const attribute =
      typeof refusal === "string" ? AUTHOR_MESSAGES[refusal] : undefined;
    const declared =
      attribute === undefined ? null : this.interaction.getAttribute(attribute);
    if (declared === null) {
      message.lang = this.locale.language;
      message.dir = "auto";
      message.textContent =
        typeof refusal === "string"
          ? this.locale.strings.constraints[refusal]
          : refusal(this.locale);
    } else {
      message.textContent = declared;
    }
    return message;
  }

  /**
   * Shows the message of each constraint to show, each on a line of its own,
   * or else the hint, replaced only when the list changes, so that the live
   * region announces each once.
   */
  #showMessages(): void {
    const refusals = new Set(
      [...this.#broken, this.#refused].filter(
        (refusal) => refusal !== undefined,
      ),
    );
    const { hint } = this;
    const isHint = refusals.size === 0 && hint !== undefined;
    this.#messages.toggleAttribute("data-hint", isHint);
    const messages = (isHint ? [hint] : [...refusals]).map((refusal) =>
      this.#messageOf(refusal),
    );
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
   * Has `messages`, those that show, describe the interaction, marked invalid
   * where it `isInvalid`: the host, through `ElementInternals`.
   */
  protected describe(messages: readonly Element[], isInvalid: boolean): void {
    this.internals.ariaDescribedByElements =
      messages.length === 0 ? null : messages;
    this.internals.ariaInvalid = isInvalid ? "true" : null;
  }

  /**
   * What stands beside the interaction while no message does, such as how the
   * answer is written: nothing by default.
   */
  protected get hint(): Words | undefined {
    return undefined;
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
   * The control beneath an interaction whose answer the candidate replaces and
   * cannot undo, which takes it back, so that they may still leave the
   * question unanswered. Where giving the answer again takes more than one
   * press, `answer` gives what the control then brings back, until the next
   * answer. Before the first one it gives `offered`, if anything. There is none
   * where a minimum asks for an answer, nor where the interaction is only read.
   * Its place is kept while it does not show, so that nothing beneath it moves.
   */
  protected clearTemplate(
    answer?: () => QtiValue | undefined,
    offered?: OfferedAnswer,
  ) {
    const asksForAnswer = [
      this.interaction,
      ...this.interaction.querySelectorAll("[match-min]"),
    ].some((element) =>
      MINIMA.some((name) => Number(element.getAttribute(name)) > 0),
    );
    if (asksForAnswer || !this.wasOpen) {
      return nothing;
    }
    const isAnswered = this.response !== undefined && !isNull(this.response);
    const { strings } = this.locale;
    const { clear, restore, restored } = strings.answer;
    const cleared = this.#cleared;
    const given = isAnswered
      ? undefined
      : cleared === undefined
        ? offered
        : { value: cleared, control: restore, told: restored };
    return html`<button
      class="provatia-button clear"
      data-variant="text"
      ?data-shown=${(isAnswered || given !== undefined) && !this.readOnly}
      lang=${this.locale.language}
      @click=${(event: MouseEvent) => {
        this.#takeBack(event, given, given ? undefined : answer?.());
      }}
    >
      ${given === undefined ? clear : given.control}
    </button>`;
  }

  /** What holds the answer, or else the first control. */
  get #holder(): HTMLElement | SVGElement | undefined {
    return [
      ':checked, [aria-checked="true"]',
      'input:not([type="file"]), button:not(.clear), [tabindex="0"]',
    ]
      .flatMap((selector) =>
        [this.renderRoot, this].map((root) =>
          root.querySelector<HTMLElement | SVGElement>(selector),
        ),
      )
      .find((found) => found !== null);
  }

  /**
   * Keeps the focus of `focused` in an update, which takes it where it moves
   * the row of a control. From a control that goes, as the one that clears does
   * once the interaction closes, and one that belongs to a part of the answer
   * does with it, it moves to what then holds the answer, or else to the first
   * control; the page scrolls there where the candidate goes `isByKeyboard`.
   */
  #keepFocus(focused: HTMLElement | SVGElement, isByKeyboard: boolean): void {
    const isHidden = this.readOnly && focused.matches(".clear");
    if (isHidden || !focused.isConnected) {
      void this.updateComplete.then(() => {
        // The press that removed a control has moved the focus by itself.
        if (isHidden || document.activeElement === document.body) {
          this.#holder?.focus({ preventScroll: !isByKeyboard });
        }
      });
    } else if (this.shadowRoot?.activeElement !== focused) {
      focused.focus();
    }
  }

  /**
   * Takes the answer back, and has the control bring back `answer`, if any; or
   * gives `given`, which the control offered. From a control that goes, the
   * focus moves to what held the answer, or else to the first control; the page
   * does not scroll there under a pointer.
   */
  #takeBack(
    event: MouseEvent,
    given: OfferedAnswer | undefined,
    answer: QtiValue | undefined,
  ): void {
    const holder = (given ?? answer) ? undefined : this.#holder;
    this.respond(
      given?.value ??
        responseOf([], "identifier", this.declaration?.cardinality ?? "single"),
    );
    this.#cleared = answer;
    this.tell(({ strings }) => given?.told ?? strings.answer.cleared);
    // The second of two presses would undo what the first has done.
    moveFocus(() => {
      holder?.focus({ preventScroll: event.detail > 0 });
    });
  }

  /**
   * Beneath the interaction, the messages of the constraints, and the status
   * region that says what {@link tell} was given last.
   */
  protected messagesTemplate() {
    return html`<div class="messages"><slot name="messages"></slot></div>
      <span class="told" role="status" lang=${this.locale.language}
        >${keyed(this.#told, this.#told?.(this.locale))}</span
      >`;
  }

  /**
   * The prompt, shown through its slot, where the interaction has one. What
   * names or describes something by it, as `prompt`, is its `promptName` where
   * it has one.
   */
  protected promptTemplate() {
    const name = this.promptName;
    return this.hasPrompt
      ? html`<div id=${name ? nothing : "prompt"} part="prompt">
            <slot name="prompt"></slot>
          </div>
          ${name && html`<span id="prompt" hidden>${name}</span>`}`
      : nothing;
  }
}
