import { css, html, nothing, svg } from "lit";
import { ref } from "lit/directives/ref.js";

import { CHOICE_STATES, SELECTION_STATES } from "./aria.js";
import { exposeChoice } from "./exposed-choice.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import { drawnHotspots } from "./graphic.js";
import { MarkedSelection } from "./marked-selection.js";

/**
 * The hotspot interaction: areas of an image, each a hotspot, of which the
 * candidate selects one, or up to `max-choices`, as a {@link MarkedSelection}
 * selects them. Each hotspot is drawn over the image in the image's
 * coordinates, with the stroke of a selection once selected, named by its
 * `hotspot-label`, and carries the `id`, language, and ARIA attributes it
 * declares. In an interaction of the class `qti-unselected-hidden` of the QTI
 * 3 shared vocabulary, a hotspot is drawn only once selected or focused.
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

  readonly #selection: MarkedSelection = new MarkedSelection(this);

  protected override groupRole(): "group" | "radiogroup" {
    return this.#selection.isOneOf ? "radiogroup" : "group";
  }

  /** The hotspots as drawn, once the size of the image is known. */
  get #drawn(): SVGElement[] {
    return [...this.renderRoot.querySelectorAll<SVGElement>(".hotspot")];
  }

  /** Shows on each hotspot drawn whether it is selected or may be. */
  protected override updated(): void {
    this.#selection.mark(this.#drawn);
  }

  protected override render() {
    // A checkbox reports whether it is read-only; a radio button, which
    // takes no such state, keeps what content declares.
    const states = this.#selection.isOneOf ? CHOICE_STATES : SELECTION_STATES;
    const hotspots = this.hotspotsOf("qti-hotspot-choice");
    return html` ${this.promptTemplate()}
    ${this.stageTemplate(
      svg`${drawnHotspots(hotspots, this.size).map(
        ({ element: hotspot, outline }) => {
          const identifier = hotspot.getAttribute("identifier") ?? "";
          return svg`<g
                  class="hotspot"
                  data-choice-identifier=${identifier}
                  aria-label=${this.hotspotName(hotspot)}
                  @click=${() => this.#selection.activate(identifier)}
                  @keydown=${(event: KeyboardEvent) => {
                    this.#selection.key(event, this.#drawn);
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
    ${this.#selection.isOneOf ? this.clearTemplate() : nothing}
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
