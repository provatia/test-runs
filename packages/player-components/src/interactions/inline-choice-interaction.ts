import { FIELD } from "@provatia/tokens/parts/field";
import { SELECT } from "@provatia/tokens/parts/select";
import { css, html, nothing, type PropertyValues } from "lit";
import { live } from "lit/directives/live.js";
import { ref } from "lit/directives/ref.js";

import { copyAria, copySupportAttributes } from "../content/html-subset.js";
import { responseOf, valuesOf } from "../content/response-values.js";
import { exposeAria } from "./aria.js";
import { exposeChoice, slottedCards } from "./exposed-choice.js";
import { FIELD_STATES, FieldInteraction } from "./field-interaction.js";
import {
  INLINE_INTERACTION_STYLES,
  placeMessages,
} from "./inline-interaction.js";
import { INTERACTION_STYLES } from "./interaction-element.js";
import { slottedContent } from "./slotted.js";
import { textAlternativeOf } from "./text-alternative.js";
import { ON_ONE_LINE } from "../content/formula-on-one-line.js";
import { VERTICAL_WRITING_STYLES } from "./vertical-writing-styles.js";

/** An inline choice as the component shows it. */
interface InlineChoice {
  readonly identifier: string;
  /** The choice's text, its images given by their alternative texts. */
  readonly text: string;
  /** The choice's QTI element. */
  readonly element: Element;
}

/**
 * The inline choice interaction: a list of choices in the running text, of
 * which the candidate picks one, so that the choice is read in the context
 * of the sentence. The first option stands for no choice: it shows the
 * interaction's `data-prompt`, or the locale's `answer.choose`, and picking
 * it again gives NULL. The interaction's `qti-label` is shown before the
 * list as its visible label. The list carries the ARIA attributes the
 * interaction declares, each ID reference as the element it names, and is
 * named, when they name it with none, by the label, or else by the locale's
 * `answer.label`. Each option carries the `id`, language, direction, and
 * ARIA attributes its choice declares; the catalog cards of the choices
 * follow the list.
 */
class ProvatiaInlineChoiceInteraction extends FieldInteraction {
  static override styles = [
    INTERACTION_STYLES,
    INLINE_INTERACTION_STYLES,
    FIELD,
    SELECT,
    VERTICAL_WRITING_STYLES,
    css`
      ::slotted([slot="label"]) {
        margin-inline-end: var(--provatia-semantic-space-gap-small);
      }
      .line {
        display: flex;
        align-items: center;
      }
      .provatia-select {
        flex-grow: 1;
        min-inline-size: 0;
      }
    `,
  ];

  #choices: readonly InlineChoice[] = [];
  /** The visible label of the list, shown through the slot `label`. */
  #label: HTMLElement | undefined;

  protected override renderContent(): void {
    const children = [...this.interaction.children];
    this.#choices = children
      .filter((child) => child.localName === "qti-inline-choice")
      .map((choice) => ({
        identifier: choice.getAttribute("identifier") ?? "",
        text: textAlternativeOf(choice, ON_ONE_LINE),
        element: choice,
      }));
    const label = children.find((child) => child.localName === "qti-label");
    this.#label =
      label === undefined
        ? undefined
        : slottedContent(
            "span",
            "label",
            this.context.renderChildren(label),
            label,
          );
    if (label !== undefined && this.#label !== undefined) {
      // The label carries the role and ARIA attributes, and then the
      // speech it suppresses, which hides it from a screen reader.
      copyAria(label, this.#label);
      copySupportAttributes(label, this.#label);
    }
    this.replaceChildren(
      ...(this.#label === undefined ? [] : [this.#label]),
      ...this.#choices.flatMap(({ element, text }) =>
        slottedCards("span", element, text),
      ),
    );
  }

  protected override describedField(): Element | null {
    return this.renderRoot.querySelector("select");
  }

  protected override update(changed: PropertyValues<this>): void {
    const field = this.renderRoot.querySelector("select");
    const shown = field?.value;
    super.update(changed);
    if (field?.matches(":focus") === true && field.value !== shown) {
      // WebKit tells of no pick of the option it told of last, though another
      // is shown since, until the list takes the focus anew.
      field.blur();
      field.focus({ preventScroll: true });
    }
  }

  protected override updated(): void {
    placeMessages(this);
  }

  protected override render() {
    const [selected] = valuesOf(this.response, "identifier");
    const isNamed = this.isNamed;
    const { language, strings } = this.locale;
    const label = this.#label;
    const named = this.interaction.querySelector(":scope > qti-label");
    const name = isNamed || named === null ? undefined : this.nameOf?.(named);
    const prompt = this.interaction.getAttribute("data-prompt");
    return html`${this.answerLabelTemplate()}<span class="line"
        ><slot name="label"></slot
        ><span class="provatia-select"
          ><select
            part="field"
            class="provatia-field-control"
            aria-label=${name ?? nothing}
            aria-labelledby=${isNamed || label !== undefined ? nothing : "answer-label"}
            ${ref((field) => {
              if (field !== undefined) {
                if (label !== undefined && !isNamed) {
                  field.ariaLabelledByElements =
                    name === undefined ? [label] : null;
                }
                exposeAria(this.interaction, field, this, FIELD_STATES);
              }
            })}
            aria-readonly=${this.readOnly ? "true" : nothing}
            @change=${(event: Event) => {
              const field = event.target as HTMLSelectElement;
              if (this.readOnly) {
                // A list has no read-only state of its own, so the option the
                // candidate picked gives way to the one recorded.
                this.requestUpdate();
                return;
              }
              const { value } = field;
              this.respond(
                responseOf(value === "" ? [] : [value], "identifier", "single"),
              );
            }}
          >
            <option
              value=""
              lang=${prompt === null ? language : nothing}
              .selected=${live(selected === undefined)}
            >
              ${prompt ?? strings.answer.choose}
            </option>
            ${this.#choices.map(
              (choice) =>
                html`<option
                  value=${choice.identifier}
                  data-choice-identifier=${choice.identifier}
                  aria-label=${this.nameOf?.(choice.element) ?? nothing}
                  .selected=${live(selected === choice.identifier)}
                  ${ref((option) => {
                    if (option !== undefined) {
                      exposeChoice(choice.element, option, this);
                    }
                  })}
                >
                  ${choice.text}
                </option>`,
            )}
          </select></span
        ></span
      ><slot name="cards"></slot>${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-inline-choice-interaction",
  ProvatiaInlineChoiceInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-inline-choice-interaction": ProvatiaInlineChoiceInteraction;
  }
}
