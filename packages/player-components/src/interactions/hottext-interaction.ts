import { css, html, type PropertyValues } from "lit";

import {
  ChoiceSelection,
  keyedChoice,
  markSelection,
} from "./choice-selection.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { slotted } from "./slotted.js";

/**
 * The hottext interaction: runs of text in a passage, each a hottext, of
 * which the candidate selects one, or, bound to a response of multiple
 * cardinality, up to `max-choices`. The hottexts stay in the running text,
 * where the item's stylesheets reach them: one to select is a radio button
 * of a group whose focus moves with the arrow keys, several are checkboxes
 * each in the order of focus, and the space bar or Enter selects the one
 * with the focus. Once `max-choices` are selected, the others are marked
 * `aria-disabled` and refuse their activation, as a choice does.
 */
class ProvatiaHottextInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    css`
      :host {
        display: block;
      }
    `,
  ];

  /** The hottexts of the passage, in the order of the text. */
  #hottexts: readonly HTMLElement[] = [];
  readonly #selection: ChoiceSelection = new ChoiceSelection(this);

  /**
   * Renders the prompt and the passage as children of the component, which
   * its slots show, and makes each hottext of the passage selectable.
   */
  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      const prompt = this.promptContent();
      const passage = slotted(
        "div",
        "passage",
        this.context.renderChildren(
          this.interaction,
          [...this.interaction.children].filter(
            (child) => child.localName === "qti-prompt",
          ),
        ),
      );
      this.#hottexts = [
        ...passage.querySelectorAll<HTMLElement>("[data-choice-identifier]"),
      ];
      this.#hottexts.forEach((hottext, index) => {
        hottext.addEventListener("click", () => {
          this.#selection.activate(hottext.dataset["choiceIdentifier"] ?? "");
        });
        hottext.addEventListener("keydown", (event) => {
          this.#key(index, event);
        });
      });
      this.replaceChildren(...prompt, passage);
      this.groupHost(
        this.#selection.rules.allowsMultiple ? "group" : "radiogroup",
      );
    }
  }

  /** Shows on each hottext whether it is selected or may be. */
  protected override updated(): void {
    markSelection(
      this.#hottexts.map((hottext) => [
        hottext,
        hottext.dataset["choiceIdentifier"] ?? "",
      ]),
      this.#selection.selected,
      this.#selection.rules,
      this.readOnly,
    );
  }

  /**
   * Answers a key pressed on the hottext at `index`: the space bar and
   * Enter activate it, and, among radio buttons, an arrow key selects and
   * focuses the next or the previous hottext of the passage, or only
   * focuses it while the interaction is read-only.
   */
  #key(index: number, event: KeyboardEvent): void {
    const keyed = keyedChoice(
      event,
      index,
      this.#hottexts.length,
      this.#selection.rules,
    );
    const hottext = keyed === undefined ? undefined : this.#hottexts[keyed];
    if (hottext !== undefined) {
      this.#selection.activate(hottext.dataset["choiceIdentifier"] ?? "");
      hottext.focus();
    }
  }

  protected override render() {
    return html` ${this.promptTemplate()}
      <div part="passage">
        <slot name="passage"></slot>
      </div>
      ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-hottext-interaction",
  ProvatiaHottextInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-hottext-interaction": ProvatiaHottextInteraction;
  }
}
