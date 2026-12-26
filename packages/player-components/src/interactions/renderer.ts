import type {
  ItemView,
  QtiValue,
  ResponseConstraint,
  ResponseId,
} from "@provatia/kernel-client";

import type { ActiveSupports } from "../accessibility/active-supports.js";
import { copyGlobalAttributes } from "../content/html-subset.js";
import type { Locale } from "../locales/locale.js";
import type { RenderContext, Renderer } from "../content/registry.js";
import type { ResponseDeclaration } from "../content/response-declaration.js";

/**
 * What the item renderer gives the component of an interaction, a built-in one
 * or one a host registers in its place. The component carries the attribute
 * `data-response-identifier` and the interaction's `id` and ARIA attributes,
 * which override the role and name it gives itself, shows `response`, and
 * reports each response the candidate gives with a `ResponseChangedEvent` for
 * `responseIdentifier`. While `readOnly` is true, as in a review, the component
 * takes no input and reports none but what it told of before by a
 * `ResponseDelayedEvent`: its controls keep the focus and refuse a press, a
 * drag, a key's action, and a change, a text field by its `readonly` attribute
 * and any other control by its own handlers, and tell assistive technology so
 * by `aria-readonly` where their role supports it. Content it renders as its
 * own children, as the built-in components do and show through slots of their
 * shadow roots, takes the stylesheets of the item; content rendered in a shadow
 * root takes only that root's.
 *
 * @example
 * ```ts
 * import {
 *   ResponseChangedEvent,
 *   type InteractionComponent,
 *   type Locale,
 *   NO_SUPPORTS,
 *   type QtiValue,
 *   type RenderContext,
 *   type ResponseConstraint,
 *   type ResponseDeclaration,
 *   type ResponseId,
 * } from "@provatia/player-components";
 *
 * // A choice interaction shown as a list box.
 * class ListBoxChoice extends HTMLElement implements InteractionComponent {
 *   responseIdentifier!: ResponseId;
 *   interaction!: Element;
 *   context!: RenderContext;
 *   declaration: ResponseDeclaration | undefined;
 *   response: QtiValue | undefined;
 *   brokenConstraints: readonly ResponseConstraint[] = [];
 *   readOnly = false;
 *   supports = NO_SUPPORTS;
 *   locale!: Locale;
 *
 *   connectedCallback(): void {
 *     const select = document.createElement("select");
 *     for (const choice of this.interaction.querySelectorAll("qti-simple-choice")) {
 *       select.add(new Option(choice.textContent, choice.getAttribute("identifier") ?? ""));
 *     }
 *     let chosen = select.value;
 *     select.addEventListener("change", () => {
 *       if (this.readOnly) {
 *         select.value = chosen;
 *         return;
 *       }
 *       chosen = select.value;
 *       this.dispatchEvent(
 *         new ResponseChangedEvent(this.responseIdentifier, {
 *           base: { identifier: select.value },
 *         }),
 *       );
 *     });
 *     this.append(select);
 *   }
 * }
 * customElements.define("school-list-box-choice", ListBoxChoice);
 * ```
 */
export interface InteractionComponent extends HTMLElement {
  /** The identifier of the response the interaction is bound to. */
  responseIdentifier: ResponseId;
  /** The interaction's QTI element. */
  interaction: Element;
  /** The context the interaction is rendered in, which renders its content. */
  context: RenderContext;
  /** The declaration of the response the interaction is bound to. */
  declaration: ResponseDeclaration | undefined;
  /** The response recorded so far, if any. */
  response: QtiValue | undefined;
  /**
   * The constraints of the response the kernel named when it last refused
   * the item's submission, whose messages the component shows beside the
   * interaction, as the item's content declares them or else as the
   * locale words them, until the candidate changes the response.
   */
  brokenConstraints: readonly ResponseConstraint[];
  /** Whether the item is shown read-only, as the contract above asks. */
  readOnly: boolean;
  /**
   * The supports turned on for the candidate, with their parameters, which
   * the component applies where they concern it, as the built-in choice
   * interaction hides each choice while answer masking is on until the
   * candidate reveals it.
   */
  supports: ActiveSupports;
  /** The locale of the strings the component shows beside the content. */
  locale: Locale;
  /**
   * Whether the first option the candidate confirms is the item's final
   * answer, which a choice interaction is told: once it is `readOnly` too, it
   * shows that no other option can be chosen.
   */
  finalOnceChosen?: boolean;
  /**
   * Whether the component shows an answer that it did not give, as text that
   * is no number where one is asked for, and says beside itself that it is not
   * saved. The complete player then says so of the answers as a whole, and
   * keeps the candidate at the item where that is so only since they asked to
   * leave it, until they ask again.
   */
  readonly isUnsaved?: boolean;
  /**
   * Reports the response with a `ResponseChangedEvent` now, where the
   * component has told by a `ResponseDelayedEvent` that it reports a change
   * later, as the built-in text interactions do while the candidate types.
   * Resolves once it has. The item renderer calls it before the candidate
   * leaves the item, and, without waiting, before it removes the component;
   * a component that reports each response as it is given has none.
   */
  readResponse?(): Promise<void>;
  /**
   * Asks again for an image that the component loads itself, not as an `img`
   * of the content, where it failed to load.
   */
  loadImageAgain?(): void;
}

/**
 * The status of an item, which a portable custom interaction is told: one
 * of the values section 3.7.12.7.1 of the QTI 3 Best Practices and
 * Implementation Guide lists for `status`, those
 * `specs/player/portable-custom-interactions` "Rendering properties"
 * names. An item is `closed` once the attempts at it are over, and shown
 * for `review`, or with its solutions as `solution`, once the attempt is.
 */
export type ItemStatus = "interacting" | "closed" | "review" | "solution";

/**
 * What the item renderer gives the component of a portable custom
 * interaction besides what {@link InteractionComponent} lists, and asks of
 * it: what the item view gives the interaction and the state it last
 * reported, before the component first renders, and the item's status;
 * whether the interaction's response is valid, showing the message of one
 * that is not; to report its response and state as they stand; and to
 * tell the interaction, before the item renderer removes it, that it is
 * removed. The interaction's frame takes the candidate's input itself, so
 * the item renderer makes a read-only item of the status `interacting`, as
 * while the attempt is suspended, `closed` for it, and the component
 * reports nothing entered while read-only.
 */
export interface PortableCustomInteractionComponent extends InteractionComponent {
  /** What the item view gives the interaction, if it gives it anything. */
  portable: ItemView["portable_custom_interactions"][number] | undefined;
  /**
   * The state the interaction last reported, if any, which it is
   * constructed with.
   */
  state: string | undefined;
  /** The status of the item. */
  status: ItemStatus;
  /**
   * Returns the seconds left until the first time limit that holds the item
   * ends, by which an interaction that records has to have reported.
   */
  secondsLeft?: () => number;
  /**
   * Whether the interaction records the candidate now, which `complete` ends;
   * one that records nothing has none.
   */
  readonly isRecording?: boolean;
  /**
   * Resolves whether the interaction's response is valid, or cannot be
   * told invalid, and shows at the interaction the message of one that is
   * not.
   */
  reportValidity(): Promise<boolean>;
  /**
   * Reports the interaction's response and state with a
   * `ResponseChangedEvent` where they changed since it last reported them,
   * and resolves once it has, or once the interaction has had the time to.
   */
  readResponse(): Promise<void>;
  /**
   * Reports the interaction's response and state as `readResponse` does,
   * then tells the interaction it is about to be removed, and resolves once
   * it has had the time to release what it holds.
   */
  complete(): Promise<void>;
}

/**
 * A renderer that shows an interaction with the custom element `tagName`,
 * given the properties of {@link InteractionComponent}, with the classes
 * the interaction declares, such as those of the QTI shared vocabulary,
 * its `id` and ARIA attributes, and in the language and direction it
 * declares. `load` imports the module that defines the element when an
 * item uses the interaction, so an item without it does not load its code;
 * the browser imports a module once. The item waits for `load` as
 * {@link RenderContext.waitFor} says.
 *
 * @example
 * ```ts
 * import {
 *   Registry,
 *   defaultRegistry,
 *   interactionRenderer,
 * } from "@provatia/player-components";
 *
 * // Imports the module that defines <school-choice-interaction>.
 * declare function loadSchoolChoice(): Promise<unknown>;
 *
 * const registry = new Registry(defaultRegistry);
 * registry.define(
 *   "qti-choice-interaction",
 *   interactionRenderer("school-choice-interaction", loadSchoolChoice),
 * );
 * ```
 */
export function interactionRenderer(
  tagName: string,
  load: () => Promise<unknown>,
): Renderer {
  return (element, context) => {
    context.waitFor(load);
    const component = document.createElement(tagName) as InteractionComponent;
    const identifier = (element.getAttribute("response-identifier") ??
      "") as ResponseId;
    component.dataset["responseIdentifier"] = identifier;
    component.className = element.getAttribute("class") ?? "";
    copyGlobalAttributes(element, component);

    component.responseIdentifier = identifier;
    component.interaction = element;
    component.context = context;
    component.declaration = context.declarations.get(identifier);
    component.response = undefined;
    component.brokenConstraints = [];
    component.readOnly = false;
    component.locale = context.locale;
    return component;
  };
}
