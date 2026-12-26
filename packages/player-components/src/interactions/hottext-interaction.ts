import { css, html, nothing } from "lit";

import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { MarkedSelection } from "./marked-selection.js";
import { slotted } from "./slotted.js";

/**
 * The hottext interaction: runs of text in a passage, each a hottext, of
 * which the candidate selects one, or up to `max-choices`, as a
 * {@link MarkedSelection} selects them. The hottexts stay in the running
 * text, where the item's stylesheets reach them.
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
  readonly #selection: MarkedSelection = new MarkedSelection(this);

  /** Renders the prompt and the passage, whose hottexts it makes selectable. */
  protected override renderContent(): void {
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
    for (const hottext of this.#hottexts) {
      hottext.addEventListener("click", () => {
        this.#selection.activate(hottext.dataset["choiceIdentifier"] ?? "");
      });
      hottext.addEventListener("keydown", (event) => {
        this.#selection.key(event, this.#hottexts);
      });
    }
    this.replaceChildren(...prompt, passage);
    this.groupHost(this.#selection.isOneOf ? "radiogroup" : "group");
  }

  /** Names each hottext, and shows on it whether it is selected or may be. */
  protected override updated(): void {
    for (const hottext of this.#hottexts) {
      hottext.ariaLabel ??= this.nameOf?.(hottext) ?? null;
    }
    this.#selection.mark(this.#hottexts);
  }

  protected override render() {
    return html` ${this.promptTemplate()}
      <div part="passage">
        <slot name="passage"></slot>
      </div>
      ${this.#selection.isOneOf ? this.clearTemplate() : nothing}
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
