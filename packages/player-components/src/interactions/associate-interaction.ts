import { ICON } from "@provatia/tokens/parts/icon";
import { BUTTON } from "@provatia/tokens/parts/button";
import { PICK } from "@provatia/tokens/parts/pick";
import { css, html, nothing, type PropertyValues } from "lit";
import { ref } from "lit/directives/ref.js";

import { CHOICE_STATES, exposeAria } from "./aria.js";
import { associable, type Associable } from "./associations.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { Pairing, PAIRING_STYLES } from "./pairing.js";
import { slotted, slottedContent } from "./slotted.js";

/** A choice of the associate interaction, as the component shows it. */
interface AssociateChoice extends Associable {
  /** The choice's QTI element, whose content its rows render. */
  readonly element: Element;
}

/**
 * The associate interaction: the candidate pairs its choices as a
 * {@link Pairing} pairs them. A choice that can take part in no further
 * pair, or any while the interaction is read-only, is marked
 * `aria-disabled` and refuses its activation. Each choice is a toggle
 * button that carries the ARIA attributes its QTI element declares,
 * pressed while it waits for the second of a pair.
 */
class ProvatiaAssociateInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    BUTTON,
    PICK,
    ICON,
    PAIRING_STYLES,
    css`
      :host {
        display: block;
      }
      .choices {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
      }
    `,
  ];

  /** The choices, by identifier, in the order of the content. */
  #choices: ReadonlyMap<string, AssociateChoice> = new Map();
  readonly #pairing: Pairing<AssociateChoice> = new Pairing<AssociateChoice>(
    this,
  );

  /**
   * Renders the prompt and the content of the choices as children of the
   * component, which its slots show, and the content of each pair made.
   */
  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      const choices = [...this.interaction.children]
        .filter((child) => child.localName === "qti-simple-associable-choice")
        .map((choice) => ({ ...associable(choice), element: choice }));
      this.#choices = new Map(
        choices.map((choice) => [choice.identifier, choice]),
      );
      this.replaceChildren(
        ...this.promptContent(),
        ...choices.map((choice, index) =>
          this.#content(choice, `choice-${String(index)}`, true),
        ),
      );
      this.groupHost("group");
    }
    if (changed.has("interaction") || changed.has("response")) {
      for (const shown of this.querySelectorAll('[slot^="pair-"]')) {
        shown.remove();
      }
      this.append(
        ...this.#pairing.associations.pairs.flatMap((pair, index) =>
          pair.map((identifier, side) =>
            this.#content(
              this.#choices.get(identifier),
              `pair-${String(index)}-${String(side)}`,
              false,
            ),
          ),
        ),
      );
    }
  }

  /**
   * The rendering of the content of `choice` for the slot `name`, as
   * {@link slottedContent} renders it, with the choice's `id` where
   * `isFirst`, in the list of choices and not in a pair.
   */
  #content(
    choice: AssociateChoice | undefined,
    name: string,
    isFirst: boolean,
  ): HTMLElement {
    return choice === undefined
      ? slotted("span", name, document.createDocumentFragment())
      : slottedContent(
          "span",
          name,
          this.context.renderChildren(choice.element),
          choice.element,
          isFirst,
        );
  }

  /**
   * Undoes the pair at `index` and focuses the control that takes the
   * place of its own: the next pair's, else the previous pair's, else the
   * first choice.
   */
  #remove(index: number): void {
    if (this.#pairing.remove(index)) {
      this.focusAfterUpdate(
        `#remove-${String(index)}`,
        `#remove-${String(index - 1)}`,
        ".choices button",
      );
    }
  }

  protected override render() {
    const associations = this.#pairing.associations;
    return html` ${this.promptTemplate()}
      <div class="choices">
        ${[...this.#choices.values()].map(
          (choice, index) =>
            html`<button
              class="provatia-pick"
              data-choice-identifier=${choice.identifier}
              aria-pressed=${String(this.#pairing.picked === choice)}
              aria-disabled=${
                this.readOnly || !associations.mayTakePart(choice)
                  ? "true"
                  : nothing
              }
              ${ref((button) => {
                if (button !== undefined) {
                  exposeAria(choice.element, button, this, CHOICE_STATES);
                }
              })}
              @click=${() => {
                this.#pairing.press(choice);
              }}
            >
              <slot name=${`choice-${String(index)}`}></slot>
            </button>`,
        )}
      </div>
      ${this.#pairing.pairsTemplate(
        (_, index, place) =>
          html`<slot name=${`pair-${String(index)}-${String(place)}`}></slot>`,
        (index) => {
          this.#remove(index);
        },
      )}
      ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-associate-interaction",
  ProvatiaAssociateInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-associate-interaction": ProvatiaAssociateInteraction;
  }
}
