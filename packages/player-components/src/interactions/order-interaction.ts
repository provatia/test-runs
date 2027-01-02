import { ICON } from "@provatia/tokens/parts/icon";
import { css, html, nothing, type PropertyValues } from "lit";
import { repeat } from "lit/directives/repeat.js";

import { copyAria, copySupportAttributes } from "../content/html-subset.js";
import { onPictureLoaded, pictureRooms } from "../content/picture-widths.js";
import { responseOf, valuesOf } from "../content/response-values.js";
import { applyChoicesContainerWidth } from "../content/shared-css.js";
import { labelOf } from "./choice-labels.js";
import { isFull, mostOrdered } from "./choice-selection.js";
import { DRAG_STYLES } from "./drag-styles.js";
import { type DragPoint, followDrag, startsDrag } from "./dragging.js";
import { GRIP_ICON } from "./icons.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { onRender } from "./on-render.js";
import { Room } from "./room.js";
import { slottedContent } from "./slotted.js";
import { choiceName } from "./text-alternative.js";

/**
 * An order interaction whose author asks for its choices side by side: a class
 * of an orientation goes before the attribute (INT-154).
 */
const HORIZONTAL =
  '.qti-orientation-horizontal, [orientation="horizontal"]:not(.qti-orientation-vertical)';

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
 * counterpart in the choice's new list, in the choice's new place, which a
 * status tells. The response is the order, NULL until the candidate first
 * moves a choice when every choice is ordered, since the order shown first is
 * not the candidate's; the words beneath say whether it is the answer, and a
 * control gives it as it stands.
 *
 * Of the class `qti-orientation-horizontal`, or of the `orientation` of that
 * name without a class of one, the choices of each list stand side by side
 * while all have {@link Room} on one line, and the controls that move a choice
 * are named for the sides they move it to. Elsewhere they stand one under
 * another.
 *
 * The classes of the QTI 3 shared vocabulary label the places of the
 * candidate's order, and place the second list on the side
 * `qti-choices-<side>` names; it stands below the order without one, and
 * follows it in the reading order.
 */
class ProvatiaOrderInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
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
      /* On a line of its own, so that the control beneath stays in its place
         whatever either says. */
      .standing {
        margin-block-start: var(--provatia-semantic-space-gap-small);
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-text-muted);
      }
      .standing:not([data-shown]) {
        visibility: hidden;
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
      .choice-label {
        text-orientation: upright;
      }
      /* The buttons go below a content that has too little room beside them,
         which a picture has where it cannot be read. */
      .content {
        flex: 1 1
          max(
            var(--provatia-semantic-size-column) / 4,
            var(--provatia-component-picture-room)
          );
        min-width: 0;
        overflow-wrap: anywhere;
      }
      .moves {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
      }
      /* Side by side, as wide as one another, and none narrower than its
         longest word, or than its picture needs to be read, beside its handle,
         by which they are seen to have no room. */
      .across :is(ol, ul) {
        display: flex;
      }
      .across li {
        display: grid;
        flex: 1 1 0;
        grid-template-columns: auto auto 1fr;
        grid-template-rows: 1fr auto;
        column-gap: 0;
        min-inline-size: min-content;
      }
      /* Its dots, which begin at 6 of the 20 units of the icon, begin where the
         buttons below them do. */
      .across .grip {
        margin-inline: calc(-0.3 * var(--provatia-semantic-size-icon)) auto;
      }
      .across .choice-label {
        margin-inline-end: var(--provatia-semantic-space-gap-small);
      }
      .across .content {
        grid-column: 3;
        min-width: min-content;
        overflow-wrap: normal;
      }
      .across .content slot {
        display: block;
        min-width: var(--provatia-component-picture-room);
      }
      .across .moves {
        grid-column: 1 / -1;
      }
      .across .provatia-button {
        padding-inline: var(--provatia-semantic-space-gap-small);
      }
    `,
  ];

  /** The choices, in the order they are presented, and their identifiers. */
  #elements: readonly Element[] = [];
  #choices: readonly string[] = [];
  /** The place of each choice in the order of presentation, by identifier. */
  #places: ReadonlyMap<string, number> = new Map();
  /** The choice being dragged, if any. */
  #dragged: string | undefined;
  /** Where the dragged choice would be dropped, if anywhere. */
  #target: DropPlace | undefined;
  /** The room of the choices side by side, where the content asks for it. */
  #room: Room | undefined;

  constructor() {
    super();
    onPictureLoaded(this, () => this.requestUpdate());
  }

  protected override renderContent(): void {
    const choices = [...this.interaction.children].filter(
      (child) => child.localName === "qti-simple-choice",
    );
    this.#elements = choices;
    this.#choices = choices.map(
      (choice) => choice.getAttribute("identifier") ?? "",
    );
    this.#places = new Map(
      this.#choices.map((identifier, place) => [identifier, place]),
    );
    if (this.interaction.matches(HORIZONTAL)) {
      this.#room = new Room(this, "ol, ul");
    }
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

  /**
   * The candidate's order: the choices of the response, and after them, where
   * every choice is ordered, the others as they are presented.
   */
  get #order(): readonly string[] {
    const recorded = valuesOf(this.response, "identifier")
      .map(String)
      .filter((identifier) => this.#places.has(identifier));
    return this.#isSubset
      ? recorded
      : [...new Set([...recorded, ...this.#choices])];
  }

  /** Whether the candidate orders a subset of the choices. */
  get #isSubset(): boolean {
    return this.interaction.hasAttribute("min-choices");
  }

  /** Whether the choices of a list stand side by side. */
  get #isAcross(): boolean {
    return this.#room?.isEnough ?? false;
  }

  /** Whether the text runs from right to left. */
  get #isRightToLeft(): boolean {
    return getComputedStyle(this).direction === "rtl";
  }

  /**
   * The words of the interface, by which the controls that move a choice up and
   * down name the sides they move it to where the choices stand side by side.
   */
  get #strings() {
    const strings = this.locale.strings.order;
    if (!this.#isAcross) {
      return strings;
    }
    const { left, right } = strings;
    return this.#isRightToLeft
      ? { ...strings, up: right, down: left }
      : { ...strings, up: left, down: right };
  }

  /** Whether the order holds as many choices as it may. */
  get #isFull(): boolean {
    return isFull(this.#order, mostOrdered(this.interaction));
  }

  /** Gives `order` as the candidate's. */
  #arrange(order: readonly string[]): void {
    this.respond(responseOf(order, "identifier", "ordered"));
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
    const choice = this.#elements[this.#places.get(identifier) ?? -1];
    if (choice !== undefined) {
      const name = choiceName(choice, this);
      this.tell(({ strings }) =>
        strings.order.placed(name, index + 1, without.length + 1),
      );
    }
  }

  /**
   * The place of a list at `point`: before the row under the pointer, or
   * after it from its lower half on, or its further half where the rows stand
   * side by side, and after the last row elsewhere in the list.
   */
  #placeAt(point: DragPoint): DropPlace | undefined {
    for (const element of point.stack) {
      const list = element.closest<HTMLElement>("[data-list]");
      if (list === null) {
        continue;
      }
      const row = element.closest<HTMLElement>("li");
      const rows = [...list.querySelectorAll(":scope > li")];
      if (row === null) {
        return { list: list.dataset["list"] as List, index: rows.length };
      }
      const { height, left, top, width } = row.getBoundingClientRect();
      const isRight = point.x > left + width / 2;
      const isPast = this.#isAcross
        ? isRight !== this.#isRightToLeft
        : point.y > top + height / 2;
      return {
        list: list.dataset["list"] as List,
        index: rows.indexOf(row) + (isPast ? 1 : 0),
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
    const strings = this.#strings;
    const choice = this.#places.get(identifier) ?? -1;
    const content = `content-${String(choice)}`;
    const element = this.#elements[choice];
    const name = element && this.nameOf?.(element);
    // The choices still to be ordered have no place.
    const label =
      list === "answer" ? labelOf(this.interaction, index + 1) : undefined;
    const isTarget =
      this.#target !== undefined &&
      this.#target.list === list &&
      (this.#target.index === index || this.#target.index === index + 1);
    const button = (
      move: "up" | "down" | "add" | "remove",
      action: () => void,
      isUnavailable: boolean,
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
          if (!isUnavailable) {
            action();
          } else if (move === "add") {
            this.refuse("max_choices");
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
        @pointerdown=${(event: PointerEvent) => this.#drag(event, identifier)}
      >
        ${GRIP_ICON}
      </span>
      ${label && html`<span class="choice-label">${label}</span>`}
      <span id=${name ? nothing : content} class="content">
        <slot name=${`choice-${String(choice)}`}></slot>
      </span>
      ${name && html`<span id=${content} hidden>${name}</span>`}
      <span class="moves">
        ${
          list === "answer"
            ? html`${button(
                "up",
                () => {
                  this.#move(identifier, { list, index: index - 1 });
                },
                index === 0,
              )}${button(
                "down",
                () => {
                  this.#move(identifier, { list, index: index + 2 });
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
              )
        }
      </span>
    </li>`;
  }

  /**
   * Beneath a list of every choice, whether `order` is the answer, which it is
   * not until the candidate says so, and the control that gives it, or takes
   * the answer back.
   */
  #wholeTemplate(order: readonly string[]) {
    const { untouched, take, taken } = this.locale.strings.order;
    const isAnswered = valuesOf(this.response, "identifier").length > 0;
    return html`<div
        class="standing"
        ?data-shown=${!this.readOnly}
        lang=${this.locale.language}
      >
        <bdi>${isAnswered ? taken : untouched}</bdi>
      </div>
      ${this.clearTemplate(() => this.response, {
        value: responseOf(order, "identifier", "ordered"),
        control: take,
        told: taken,
      })}`;
  }

  protected override updated(changed: PropertyValues<this>): void {
    super.updated(changed);
    const rooms = pictureRooms(
      this,
      (picture) =>
        picture.closest('[slot^="choice-"]')?.assignedSlot?.parentElement,
    );
    for (const [{ style }, room] of rooms) {
      style.setProperty("--provatia-component-picture-room", room);
    }
  }

  protected override render() {
    const strings = this.locale.strings.order;
    const order = this.#order;
    const ordered = new Set(order);
    const rest = this.#choices.filter((choice) => !ordered.has(choice));
    return html` ${this.promptTemplate()}
      <div class=${this.#isAcross ? "layout across" : "layout"}>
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
                ${onRender((list) => {
                  applyChoicesContainerWidth(this.interaction, list);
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
      ${this.#isSubset || !this.wasOpen ? nothing : this.#wholeTemplate(order)}
      ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-order-interaction", ProvatiaOrderInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-order-interaction": ProvatiaOrderInteraction;
  }
}
