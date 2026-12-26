import { CHECK } from "@provatia/tokens/parts/check";
import { FRAME } from "@provatia/tokens/parts/frame";
import { css, html, nothing, type PropertyValues } from "lit";
import { ref } from "lit/directives/ref.js";

import type { RenderContext } from "../content/registry.js";

import {
  CHOICE_STATES,
  exposeAria,
  referencedElements,
  SELECTION_STATES,
} from "./aria.js";
import { ChoiceSelection } from "./choice-selection.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { LABEL_STYLES } from "./label-styles.js";
import { slottedContent } from "./slotted.js";
import { VERTICAL_WRITING_STYLES } from "./vertical-writing-styles.js";
import { numberedClass } from "./vocabulary.js";

/** Maximum columns of a row of choices, as the shared vocabulary allows. */
const MAX_COLUMNS = 5;

/**
 * The states of a choice's checkbox that the component sets: those of
 * {@link SELECTION_STATES}, and its descriptions, to which its place in the
 * set belongs.
 */
const CHECKBOX_STATES: ReadonlySet<string> = new Set([
  ...SELECTION_STATES,
  "aria-describedby",
]);

/** A choice as the component shows it. */
interface Choice {
  readonly identifier: string;
  /** The slot that shows the choice's content. */
  readonly slot: string;
  /** The choice's QTI element. */
  readonly element: Element;
}

/**
 * How the choices are laid out: in `columns` columns, read row by row, or,
 * where `byColumn`, column by column.
 */
interface ChoiceLayout {
  readonly columns: number;
  readonly byColumn: boolean;
}

/**
 * The layout of `count` choices that the classes of `interaction` ask for,
 * as the QTI 3 shared vocabulary's sections 1.2.1.4 to 1.2.1.6 define it:
 * `qti-choices-stacking-<n>` takes n columns; without it, the orientation
 * `qti-orientation-horizontal` takes a column for each choice, up to five,
 * and any other one column. The choices are read row by row, unless the
 * orientation is `qti-orientation-vertical`, which reads them column by
 * column. Without an orientation class, the interaction's deprecated
 * `orientation` stands for the class it names, as the QTI 3.0.1
 * information model's section 5.30.4 asks.
 */
function layoutOf(interaction: Element, count: number): ChoiceLayout {
  const stacking = numberedClass(
    interaction,
    "qti-choices-stacking-",
    [1, 2, 3, 4, 5],
  );
  const { classList } = interaction;
  const orientation = classList.contains("qti-orientation-horizontal")
    ? "horizontal"
    : classList.contains("qti-orientation-vertical")
      ? "vertical"
      : interaction.getAttribute("orientation");
  const columns =
    stacking ??
    (orientation === "horizontal" ? Math.min(count, MAX_COLUMNS) : 1);
  return {
    columns,
    byColumn: orientation === "vertical" && columns > 1,
  };
}

/** `items` in groups of `size`, in order, the last holding those left over. */
function chunks<Item>(items: readonly Item[], size: number): Item[][] {
  return Array.from({ length: Math.ceil(items.length / size) }, (_, index) =>
    items.slice(index * size, (index + 1) * size),
  );
}

/**
 * The rendering of the content of `choice`, the choice at `index`, for the
 * slot of that choice, as {@link slottedContent} renders it.
 */
function choiceContent(
  choice: Element,
  index: number,
  context: RenderContext,
): HTMLElement {
  return slottedContent(
    "span",
    `choice-${String(index)}`,
    context.renderChildren(choice),
    choice,
  );
}

/**
 * The choice interaction: the candidate selects one of its choices, or up to
 * `max-choices`, as a {@link ChoiceSelection} selects them. Once that many are
 * selected, each other stays in the order of focus, marked `aria-disabled`, so
 * that the candidate reaches it and learns that it is unavailable. Each
 * control carries the ARIA attributes its choice declares, but the role and
 * states it reports. A checkbox is also described by its choice's place in the
 * set, after the descriptions its choice declares: WAI-ARIA 1.2 gives a
 * checkbox no `aria-posinset`, while a radio button's place comes from its
 * group.
 *
 * The classes of the QTI 3 shared vocabulary lay the choices out in
 * columns, label them, and hide their controls: with
 * `qti-input-control-hidden` a control is transparent, still focused and
 * read by assistive technology, and its choice shows the focus.
 *
 * While answer masking is on, the content of each choice is hidden until the
 * candidate reveals or selects it: its control stays in the group of choices,
 * in a label of a target's least size, at its place in the set, named by its
 * place, marked `aria-disabled`, and refusing its activation, and a button
 * beside it, `[data-reveal]` naming the choice, reveals the content and moves
 * the focus to the control.
 */
class ProvatiaChoiceInteraction extends InteractionElement {
  static override properties = {
    ...InteractionElement.properties,
    finalOnceChosen: { attribute: false },
  };

  static override styles = [
    INTERACTION_STYLES,
    CHECK,
    FRAME,
    LABEL_STYLES,
    VERTICAL_WRITING_STYLES,
    css`
      :host {
        display: block;
      }
      .choices,
      .column {
        display: grid;
        align-content: start;
        gap: var(--provatia-semantic-space-gap-small);
      }
      .choices {
        counter-reset: choice-label;
      }
      /* As many columns as the content asks for, or as a narrow screen has
         room for, each wide enough for a word beside its control. */
      .choices[data-columns="2"] {
        grid-template-columns: repeat(
          auto-fill,
          minmax(
            max(
              0.38 * var(--provatia-semantic-size-column),
              (100% - var(--provatia-semantic-space-gap-small)) / 2
            ),
            1fr
          )
        );
      }
      .choices[data-columns="3"] {
        grid-template-columns: repeat(
          auto-fill,
          minmax(
            max(
              0.38 * var(--provatia-semantic-size-column),
              (100% - 2 * var(--provatia-semantic-space-gap-small)) / 3
            ),
            1fr
          )
        );
      }
      .choices[data-columns="4"] {
        grid-template-columns: repeat(
          auto-fill,
          minmax(
            max(
              0.38 * var(--provatia-semantic-size-column),
              (100% - 3 * var(--provatia-semantic-space-gap-small)) / 4
            ),
            1fr
          )
        );
      }
      .choices[data-columns="5"] {
        grid-template-columns: repeat(
          auto-fill,
          minmax(
            max(
              0.38 * var(--provatia-semantic-size-column),
              (100% - 4 * var(--provatia-semantic-space-gap-small)) / 5
            ),
            1fr
          )
        );
      }
      .choice {
        display: flex;
        align-items: center;
        gap: var(--provatia-semantic-space-inset-control);
        box-sizing: border-box;
        min-height: var(--provatia-component-choice-min-height);
        padding-block: var(--provatia-semantic-space-inset-control);
        padding-inline: var(--provatia-semantic-space-inset-control-wide);
        border: var(--provatia-semantic-size-border-default) solid
          var(--provatia-semantic-color-border-subtle);
        border-radius: var(--provatia-semantic-radius-control);
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-text-default);
        overflow-wrap: anywhere;
        cursor: pointer;
        transition-property: background-color, border-color, box-shadow;
        transition-duration: var(--provatia-semantic-motion-duration-short);
        transition-timing-function: var(
          --provatia-semantic-motion-easing-standard
        );
      }
      .choices:not([data-columns="1"]) .choice {
        gap: var(--provatia-semantic-space-gap-small);
        padding-inline: var(--provatia-semantic-space-inset-control);
      }
      @media (hover: hover) {
        .choice:hover {
          border-color: var(--provatia-semantic-color-border-default);
        }
      }
      .choice:has(input:checked) {
        border-color: var(--provatia-semantic-color-selected-border);
        background: var(--provatia-semantic-color-selected-surface);
        box-shadow: inset 0 0 0
          calc(
            var(--provatia-semantic-size-border-selected) - var(
                --provatia-semantic-size-border-default
              )
          )
          var(--provatia-semantic-color-selected-border);
      }
      .choice:has(input[aria-disabled="true"]) {
        background: var(--provatia-semantic-color-surface-disabled);
        color: var(--provatia-semantic-color-text-disabled);
        cursor: not-allowed;
      }
      /* The system's colours replace every other, and leave out shadows. An
         edge marks what is selected, and no background: behind a text whose
         colour is forced, Chromium paints the page's, and unforced the text
         could have a colour of the author's. */
      @media (forced-colors: active) {
        .choice:has(input[aria-disabled="true"]) {
          color: GrayText;
        }
        .choice:has(input:checked) {
          position: relative;
        }
        .choice:has(input:checked)::after {
          position: absolute;
          inset: 0;
          border: calc(2 * var(--provatia-semantic-size-border-selected)) solid
            SelectedItem;
          border-radius: inherit;
          content: "";
          pointer-events: none;
        }
      }
      .choice-label {
        flex: none;
      }
      .masked {
        display: flex;
        flex: none;
        align-items: center;
        justify-content: center;
        min-width: var(--provatia-semantic-size-target);
        min-height: var(--provatia-semantic-size-target);
      }
      .reveal {
        flex: 1;
        text-align: start;
      }
      /* Without its control, the edge alone shows that a choice is one. */
      :host(.qti-input-control-hidden) .choice {
        position: relative;
        border-color: var(--provatia-semantic-color-border-default);
      }
      :host(.qti-input-control-hidden) input {
        position: absolute;
        opacity: 0;
      }
    `,
  ];

  declare finalOnceChosen: boolean;

  #choices: readonly Choice[] = [];
  /** The choices the candidate has revealed, or selected. */
  readonly #revealed = new Set<string>();
  #layout: ChoiceLayout = { columns: 1, byColumn: false };
  readonly #selection: ChoiceSelection = new ChoiceSelection(this);

  constructor() {
    super();
    this.finalOnceChosen = false;
  }

  protected override renderContent(): void {
    const choices = [...this.interaction.children].filter(
      (child) => child.localName === "qti-simple-choice",
    );
    this.#choices = choices.map((choice, index) => ({
      identifier: choice.getAttribute("identifier") ?? "",
      slot: `choice-${String(index)}`,
      element: choice,
    }));
    this.#layout = layoutOf(this.interaction, choices.length);
    this.replaceChildren(
      ...this.promptContent(),
      ...choices.map((choice, index) =>
        choiceContent(choice, index, this.context),
      ),
    );
    this.groupHost(this.#selection.isOneOf ? "radiogroup" : "group");
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    for (const identifier of this.#selection.selected) {
      this.#revealed.add(identifier);
    }
  }

  /**
   * Describes each checkbox by the descriptions its choice declares, then
   * by its place in the set, which the element `[data-place]` beside it
   * holds.
   */
  protected override updated(): void {
    for (const description of this.renderRoot.querySelectorAll<HTMLElement>(
      "[data-place]",
    )) {
      const input = description.parentElement?.querySelector("input");
      const choice = this.#choices[Number(description.dataset["place"]) - 1];
      if (input !== null && input !== undefined && choice !== undefined) {
        input.ariaDescribedByElements = [
          ...referencedElements(choice.element, "aria-describedby", this),
          description,
        ];
      }
    }
  }

  /**
   * Reveals the masked choice `identifier`, and moves the focus to its
   * control once it shows.
   */
  #reveal(identifier: string): void {
    this.#revealed.add(identifier);
    this.requestUpdate();
    this.focusAfterUpdate(
      `input[data-choice-identifier="${CSS.escape(identifier)}"]`,
    );
  }

  protected override render() {
    const { isFull, isOneOf } = this.#selection;
    const selected = new Set(this.#selection.selected);
    const masks = this.supports.names.has("answer-masking");
    // A checkbox reports whether it is read-only, and its place; a radio
    // button, which takes no such state, keeps what content declares.
    const states = isOneOf ? CHOICE_STATES : CHECKBOX_STATES;
    const { columns, byColumn } = this.#layout;
    const frame = this.interaction.classList.contains(
      "qti-input-control-hidden",
    )
      ? "choice provatia-frame"
      : "choice";
    const choice = (choice: Choice, place: number) => {
      const checked = selected.has(choice.identifier);
      if (masks && !this.#revealed.has(choice.identifier)) {
        // A control of its own, which the content's ARIA attributes, its
        // name among them, never reach while the choice is hidden.
        return html`<div class="choice" part="choice">
          <label class="masked">
            <input
              class="provatia-check"
              type=${isOneOf ? "radio" : "checkbox"}
              name="choice"
              data-choice-identifier=${choice.identifier}
              aria-disabled="true"
              aria-label=${this.locale.strings.masking.masked(place)}
              lang=${this.locale.language}
              @click=${(event: Event) => event.preventDefault()}
            />
            <slot name=${choice.slot} hidden></slot>
          </label>
          <button
            type="button"
            class="provatia-button reveal"
            data-reveal=${choice.identifier}
            lang=${this.locale.language}
            @click=${() => this.#reveal(choice.identifier)}
          >
            ${this.locale.strings.masking.reveal(place)}
          </button>
        </div>`;
      }
      return html`<label class=${frame} part="choice">
        <input
          class="provatia-check"
          type=${isOneOf ? "radio" : "checkbox"}
          name="choice"
          data-choice-identifier=${choice.identifier}
          aria-label=${this.nameOf?.(choice.element) ?? nothing}
          .checked=${checked}
          aria-disabled=${
            (isFull || (this.finalOnceChosen && this.readOnly)) && !checked
              ? "true"
              : nothing
          }
          aria-readonly=${this.readOnly && !isOneOf ? "true" : nothing}
          ${ref((input) => {
            if (input !== undefined) {
              exposeAria(choice.element, input, this, states);
            }
          })}
          @click=${(event: Event) => {
            // A cancelled click leaves the control as it was, whether the
            // pointer, the space bar, or an arrow key among radio buttons
            // gave it.
            if (this.readOnly) {
              event.preventDefault();
            } else if (isFull && !checked) {
              event.preventDefault();
              this.refuse("max_choices");
            } else if (checked && isOneOf) {
              // No change follows: the candidate makes the choice shown, as
              // the default its author gave, their own.
              this.#selection.activate(choice.identifier);
            }
          }}
          @change=${() => this.#selection.activate(choice.identifier)}
        />
        <span class="choice-label" aria-hidden="true"></span>
        <slot name=${choice.slot}></slot>
        ${
          isOneOf
            ? nothing
            : html`<span data-place=${place} hidden
                >${this.locale.strings.choice.place(
                  place,
                  this.#choices.length,
                )}</span
              >`
        }
      </label>`;
    };
    return html` ${this.promptTemplate()}
      <div class="choices" data-columns=${columns}>
        ${
          byColumn
            ? chunks(
                this.#choices.map((shown, index) => ({
                  shown,
                  place: index + 1,
                })),
                Math.ceil(this.#choices.length / columns),
              ).map(
                (column) =>
                  html`<div class="column">
                    ${column.map(({ shown, place }) => choice(shown, place))}
                  </div>`,
              )
            : this.#choices.map((shown, index) => choice(shown, index + 1))
        }
      </div>
      ${isOneOf && !this.finalOnceChosen ? this.clearTemplate() : nothing}
      ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-choice-interaction", ProvatiaChoiceInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-choice-interaction": ProvatiaChoiceInteraction;
  }
}
