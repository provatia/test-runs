import { ICON } from "@provatia/tokens/parts/icon";
import type { QtiValue } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { css, html, nothing, type PropertyValues } from "lit";
import { ref } from "lit/directives/ref.js";
import { repeat } from "lit/directives/repeat.js";

import { copyAria, copySupportAttributes } from "../item/html-subset.js";
import { applyChoicesContainerWidth } from "../item/shared-css.js";
import { DRAG_STYLES } from "./drag-styles.js";
import { type DragPoint, followDrag, startsDrag } from "./dragging.js";
import { GRIP_ICON } from "./icons.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { LABEL_STYLES } from "./label-styles.js";
import { slottedContent } from "./slotted.js";
import { responseOf, valuesOf } from "./values.js";

/** The lists of the order interaction: the candidate's order and the rest. */
type List = "answer" | "choices";

/**
 * Where a choice is moved to: a list, and the place in it, from 0, before
 * its first row, to the number of its rows, after its last.
 */
interface DropPlace {
  readonly list: List;
  readonly index: number;
}

/**
 * The order interaction: the candidate arranges its choices. By default
 * every choice is in one list, the candidate's order; with `min-choices`,
 * the candidate adds to the order the choices to arrange, up to
 * `max-choices`, from a second list. A choice is dragged by its handle to
 * another place, or moved without dragging by its controls: up, down,
 * added, and taken out, the focus staying on the control pressed, or its
 * counterpart in the choice's new list, in the choice's new place. The
 * response is the order, NULL until the candidate first moves a choice
 * when every choice is ordered, since the order shown first is not the
 * candidate's. The rows of a list always run down the page: `orientation`,
 * which QTI 3.0.1 calls a hint to rendering systems, is not followed, so
 * that the controls up and down keep their meaning.
 *
 * The classes of the QTI 3 shared vocabulary label the places of the
 * candidate's order, and place the second list on the side
 * `qti-choices-<side>` names; it stands below the order without one, and
 * follows it in the reading order.
 */
class ProvatiaOrderInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    BUTTON,
    LABEL_STYLES,
    ICON,
    DRAG_STYLES,
    css`
      :host {
        display: block;
      }
      /* Without a class of a side, the lists are in the flow of the
         component, where the margins of the labels and lists meet. */
      .list {
        display: contents;
      }
      :host(:is(.qti-choices-top, .qti-choices-left, .qti-choices-right))
        .layout {
        display: flex;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      :host(:is(.qti-choices-top, .qti-choices-left, .qti-choices-right))
        .list {
        display: block;
      }
      :host(.qti-choices-top) .layout {
        flex-direction: column-reverse;
      }
      :host(:is(.qti-choices-left, .qti-choices-right)) .layout {
        flex-flow: row-reverse wrap;
        align-items: start;
      }
      :host(.qti-choices-right) .layout {
        flex-direction: row;
      }
      :host(:is(.qti-choices-left, .qti-choices-right)) .list {
        flex: 1 1 var(--provatia-semantic-size-column);
        min-width: 0;
      }
      /* The list of the choices takes the width content gives it. */
      .list[data-sized] {
        display: block;
      }
      :host(:is(.qti-choices-left, .qti-choices-right)) .list[data-sized] {
        flex: none;
      }
      ol,
      ul {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: var(--provatia-semantic-space-gap-small);
        margin: 0;
        padding: 0;
        list-style-type: none;
      }
      /* An order without a choice keeps the height of a row, where a
         choice is dropped. */
      ol {
        min-height: var(--provatia-semantic-size-target);
        counter-reset: choice-label;
      }
      ul {
        margin-block-start: var(--provatia-semantic-space-gap-medium);
      }
      :host(:is(.qti-choices-top, .qti-choices-left, .qti-choices-right)) ul {
        margin-block-start: 0;
      }
      .label {
        margin-block: var(--provatia-semantic-space-gap-small);
        font-weight: var(--provatia-semantic-font-weight-strong);
      }
      li {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-small);
        padding: var(--provatia-semantic-space-inset-control);
        border: var(--provatia-semantic-size-border-default) solid
          var(--provatia-semantic-color-border-subtle);
        border-radius: var(--provatia-semantic-radius-control);
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-text-default);
      }
      li.dragged,
      li.target {
        border-color: var(--provatia-semantic-color-selected-border);
        background: var(--provatia-semantic-color-selected-surface);
      }
      .handle {
        inline-size: var(--provatia-semantic-size-target);
      }
      .grip {
        fill: var(--provatia-semantic-color-text-muted);
      }
      /* The buttons go below a content that has too little room beside them. */
      .content {
        flex: 1 1 calc(var(--provatia-semantic-size-column) / 4);
        min-width: 0;
        overflow-wrap: anywhere;
      }
      .moves {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
      }
    `,
  ];

  /** The identifiers of the choices, in the order they are presented. */
  #choices: readonly string[] = [];
  /** The place of each choice in the order of presentation, by identifier. */
  #places: ReadonlyMap<string, number> = new Map();
  /** The candidate's order, as the component shows it. */
  #order: readonly string[] = [];
  /** The response the component reported last, which it shows. */
  #reported: QtiValue | undefined;
  /** The choice being dragged, if any. */
  #dragged: string | undefined;
  /** Where the dragged choice would be dropped, if anywhere. */
  #target: DropPlace | undefined;

  /**
   * Renders the prompt and the content of the choices as children of the
   * component, which its slots show, and shows the order the response
   * the item renderer gives holds, unless the candidate's moves gave it.
   */
  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      const choices = [...this.interaction.children].filter(
        (child) => child.localName === "qti-simple-choice",
      );
      this.#choices = choices.map(
        (choice) => choice.getAttribute("identifier") ?? "",
      );
      this.#places = new Map(
        this.#choices.map((identifier, place) => [identifier, place]),
      );
      this.replaceChildren(
        ...this.promptContent(),
        ...choices.map((choice, index) => {
          const content = slottedContent(
            "span",
            `choice-${String(index)}`,
            this.context.renderChildren(choice),
            choice,
          );
          // A row of the order holds no one control that shows the choice,
          // so its content carries the role and ARIA attributes, and then
          // the speech it suppresses, which hides it from a screen reader.
          copyAria(choice, content);
          copySupportAttributes(choice, content);
          return content;
        }),
      );
    }
    if (
      changed.has("interaction") ||
      (changed.has("response") && this.response !== this.#reported)
    ) {
      const recorded = valuesOf(this.response, "identifier")
        .map(String)
        .filter((identifier) => this.#places.has(identifier));
      const ordered = new Set(recorded);
      this.#order = this.#isSubset
        ? recorded
        : [
            ...recorded,
            ...this.#choices.filter((choice) => !ordered.has(choice)),
          ];
    }
  }

  /** Whether the candidate orders a subset of the choices. */
  get #isSubset(): boolean {
    return this.interaction.hasAttribute("min-choices");
  }

  /** Whether the order holds as many choices as it may. */
  get #isFull(): boolean {
    const most = Number(this.interaction.getAttribute("max-choices") ?? "0");
    return most > 0 && this.#order.length >= most;
  }

  /** Records `order` as the candidate's and reports it. */
  #arrange(order: readonly string[]): void {
    this.#order = order;
    const response = responseOf(order, "identifier", "ordered");
    this.#reported = response;
    this.respond(response);
  }

  /**
   * Moves `identifier` to `place`: to another place of the order, into it,
   * or out of it; a move into an order that is full is refused with the
   * message of the maximum.
   */
  #move(identifier: string, place: DropPlace): void {
    if (this.readOnly) {
      return;
    }
    const from = this.#order.indexOf(identifier);
    const without = this.#order.filter((choice) => choice !== identifier);
    if (place.list === "choices") {
      if (from !== -1) {
        this.#arrange(without);
      }
      return;
    }
    if (from === -1 && this.#isFull) {
      this.refuse("max_choices");
      return;
    }
    // A place after the choice's own counts the choice, which moves out.
    const index = Math.min(
      from !== -1 && place.index > from ? place.index - 1 : place.index,
      without.length,
    );
    if (index === from) {
      return;
    }
    this.#arrange([
      ...without.slice(0, index),
      identifier,
      ...without.slice(index),
    ]);
  }

  /**
   * The place of a list at `point`: before the row under the pointer, or
   * after it from its lower half on, and after the last row elsewhere in
   * the list.
   */
  #placeAt(point: DragPoint): DropPlace | undefined {
    for (const element of point.stack) {
      const list = element.closest<HTMLElement>("[data-list]");
      if (list === null) {
        continue;
      }
      const row = element.closest<HTMLElement>("li");
      const rows = [...list.querySelectorAll(":scope > li")];
      const box = row?.getBoundingClientRect();
      return {
        list: list.dataset["list"] as List,
        index:
          row === null || box === undefined
            ? rows.length
            : rows.indexOf(row) + (point.y > box.top + box.height / 2 ? 1 : 0),
      };
    }
    return undefined;
  }

  /**
   * Starts dragging `identifier` by its handle, unless the interaction is
   * read-only.
   */
  #drag(event: PointerEvent, identifier: string): void {
    event.preventDefault();
    if (this.readOnly || !startsDrag(event)) {
      return;
    }
    const row = (event.currentTarget as HTMLElement).closest("li") ?? undefined;
    this.#dragged = identifier;
    this.requestUpdate();
    followDrag(
      event,
      this.renderRoot as ShadowRoot,
      {
        moved: (point) => {
          this.#target = this.#placeAt(point);
          this.requestUpdate();
        },
        dropped: (point) => {
          const place = this.#placeAt(point);
          this.#dragged = undefined;
          this.#target = undefined;
          if (place !== undefined) {
            this.#move(identifier, place);
          }
          this.requestUpdate();
        },
        canceled: () => {
          this.#dragged = undefined;
          this.#target = undefined;
          this.requestUpdate();
        },
      },
      row,
    );
  }

  /** The row of `identifier` in the list `list`, at `index` of it. */
  #row(identifier: string, list: List, index: number, count: number) {
    const strings = this.locale.strings.order;
    const choice = this.#places.get(identifier) ?? -1;
    const content = `content-${String(choice)}`;
    const isTarget =
      this.#target !== undefined &&
      this.#target.list === list &&
      (this.#target.index === index || this.#target.index === index + 1);
    // An unavailable control refuses its activation, as `refused` tells.
    const button = (
      move: "up" | "down" | "add" | "remove",
      action: () => void,
      isUnavailable: boolean,
      refused: () => void = () => undefined,
    ) =>
      html`<button
        class="provatia-button"
        id=${`${move}-${String(choice)}`}
        data-move=${move}
        aria-labelledby=${`${move}-${String(choice)} ${content}`}
        aria-disabled=${this.readOnly || isUnavailable ? "true" : nothing}
        lang=${this.locale.language}
        @click=${() => {
          if (this.readOnly) {
            return;
          }
          if (isUnavailable) {
            refused();
          } else {
            action();
          }
        }}
      >
        ${strings[move]}
      </button>`;
    return html`<li
      data-choice-identifier=${identifier}
      class=${[
        identifier === this.#dragged ? "dragged" : "",
        isTarget ? "target" : "",
      ].join(" ")}
    >
      <span
        class="handle"
        aria-hidden="true"
        data-drag-equivalent=${
          list === "answer"
            ? `up-${String(choice)} down-${String(choice)}`
            : `add-${String(choice)}`
        }
        @pointerdown=${(event: PointerEvent) => {
          this.#drag(event, identifier);
        }}
      >
        ${GRIP_ICON}
      </span>
      ${list === "answer" ? html`<span class="choice-label" aria-hidden="true"></span>` : nothing}
      <span id=${content} class="content">
        <slot name=${`choice-${String(choice)}`}></slot>
      </span>
      <span class="moves">
        ${
          list === "answer"
            ? html`${button(
                "up",
                () => {
                  this.#move(identifier, { list, index: index - 1 });
                  this.keepFocusAfterUpdate(`#up-${String(choice)}`);
                },
                index === 0,
              )}${button(
                "down",
                () => {
                  this.#move(identifier, { list, index: index + 2 });
                  this.keepFocusAfterUpdate(`#down-${String(choice)}`);
                },
                index === count - 1,
              )}${
                this.#isSubset
                  ? button(
                      "remove",
                      () => {
                        this.#move(identifier, { list: "choices", index: 0 });
                        this.focusAfterUpdate(`#add-${String(choice)}`);
                      },
                      false,
                    )
                  : nothing
              }`
            : button(
                "add",
                () => {
                  this.#move(identifier, {
                    list: "answer",
                    index: this.#order.length,
                  });
                  this.focusAfterUpdate(`#remove-${String(choice)}`);
                },
                this.#isFull,
                () => {
                  this.refuse("max_choices");
                },
              )
        }
      </span>
    </li>`;
  }

  protected override render() {
    const strings = this.locale.strings.order;
    const order = this.#order;
    const ordered = new Set(order);
    const rest = this.#choices.filter((choice) => !ordered.has(choice));
    return html` ${this.promptTemplate()}
      <div class="layout">
        <div class="list">
          ${
            this.#isSubset
              ? html`<div
                  id="answer-label"
                  class="label"
                  lang=${this.locale.language}
                >
                  ${strings.answer}
                </div>`
              : nothing
          }
          <ol
            data-list="answer"
            aria-labelledby=${
              this.#isSubset
                ? "answer-label"
                : this.hasPrompt
                  ? "prompt"
                  : nothing
            }
          >
            ${repeat(
              order,
              (identifier) => identifier,
              (identifier, index) =>
                this.#row(identifier, "answer", index, order.length),
            )}
          </ol>
        </div>
        ${
          this.#isSubset
            ? html`<div
                class="list"
                ?data-sized=${this.interaction.hasAttribute(
                  "data-choices-container-width",
                )}
                ${ref((list) => {
                  if (list instanceof HTMLElement) {
                    applyChoicesContainerWidth(this.interaction, list);
                  }
                })}
              >
                <div
                  id="choices-label"
                  class="label"
                  lang=${this.locale.language}
                >
                  ${strings.choices}
                </div>
                <ul data-list="choices" aria-labelledby="choices-label">
                  ${repeat(
                    rest,
                    (identifier) => identifier,
                    (identifier, index) =>
                      this.#row(identifier, "choices", index, rest.length),
                  )}
                </ul>
              </div>`
            : nothing
        }
      </div>
      ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-order-interaction", ProvatiaOrderInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-order-interaction": ProvatiaOrderInteraction;
  }
}
