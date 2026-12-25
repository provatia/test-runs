import { css, html, svg } from "lit";
import { ref } from "lit/directives/ref.js";

import { CHOICE_STATES, exposeChoice, SELECTION_STATES } from "./aria.js";
import {
  ChoiceSelection,
  keyedChoice,
  markSelection,
} from "./choice-selection.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import { drawnHotspots } from "./graphic.js";

/**
 * The hotspot interaction: areas of an image, each a hotspot, of which the
 * candidate selects one, or, bound to a response of multiple cardinality,
 * up to `max-choices`. Each hotspot is drawn over the image in the image's
 * coordinates, named by its `hotspot-label` and carrying the `id`,
 * language, and ARIA attributes it declares: one to select is a radio
 * button of a group whose focus moves with the arrow keys, several are
 * checkboxes, and a selected hotspot is drawn with the stroke of a
 * selection. Once `max-choices` are selected, the others are marked
 * `aria-disabled` and refuse their activation. In an interaction of the
 * class `qti-unselected-hidden` of the QTI 3 shared vocabulary, a hotspot
 * is drawn only once selected or focused.
 */
class ProvatiaHotspotInteraction extends GraphicInteraction {
  static override styles = [
    ...GraphicInteraction.styles,
    css`
      :host(.qti-unselected-hidden)
        .hotspot:not([aria-checked="true"], :focus-visible)
        :is(.halo, .line) {
        stroke: transparent;
      }
    `,
  ];

  readonly #selection: ChoiceSelection = new ChoiceSelection(this);

  /** The hotspots, in the order of the content. */
  get #hotspots(): Element[] {
    return this.hotspotsOf("qti-hotspot-choice");
  }

  protected override groupRole(): "group" | "radiogroup" {
    return this.#selection.rules.allowsMultiple ? "group" : "radiogroup";
  }

  /** Shows on each hotspot drawn whether it is selected or may be. */
  protected override updated(): void {
    markSelection(
      [...this.renderRoot.querySelectorAll<SVGElement>(".hotspot")].map(
        (hotspot) => [hotspot, hotspot.dataset["choiceIdentifier"] ?? ""],
      ),
      this.#selection.selected,
      this.#selection.rules,
      this.readOnly,
    );
  }

  /**
   * Answers a key pressed on the hotspot at `index`: the space bar and
   * Enter activate it, and, among radio buttons, an arrow key selects and
   * focuses the next or the previous hotspot, or only focuses it while the
   * interaction is read-only.
   */
  #key(index: number, event: KeyboardEvent): void {
    const hotspots = this.#hotspots;
    const keyed = keyedChoice(
      event,
      index,
      hotspots.length,
      this.#selection.rules,
    );
    if (keyed === undefined) {
      return;
    }
    const identifier = hotspots[keyed]?.getAttribute("identifier") ?? "";
    this.#selection.activate(identifier);
    if (keyed !== index) {
      this.keepFocusAfterUpdate(
        `.hotspot[data-choice-identifier="${CSS.escape(identifier)}"]`,
      );
    }
  }

  protected override render() {
    // A checkbox reports whether it is read-only; a radio button, which
    // takes no such state, keeps what content declares.
    const states = this.#selection.rules.allowsMultiple
      ? SELECTION_STATES
      : CHOICE_STATES;
    return html` ${this.promptTemplate()}
    ${this.stageTemplate(
      svg`${drawnHotspots(this.#hotspots, this.size).map(
        ({ element: hotspot, outline }, index) => {
          const identifier = hotspot.getAttribute("identifier") ?? "";
          return svg`<g
                  class="hotspot"
                  data-choice-identifier=${identifier}
                  aria-label=${this.hotspotName(hotspot)}
                  @click=${() => {
                    this.#selection.activate(identifier);
                  }}
                  @keydown=${(event: KeyboardEvent) => {
                    this.#key(index, event);
                  }}
                  ${ref((shown) => {
                    if (shown !== undefined) {
                      exposeChoice(hotspot, shown, this, states);
                    }
                  })}
                >${outline}</g>`;
        },
      )}`,
    )}
    ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-hotspot-interaction",
  ProvatiaHotspotInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-hotspot-interaction": ProvatiaHotspotInteraction;
  }
}
