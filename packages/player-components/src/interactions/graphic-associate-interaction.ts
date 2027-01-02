import { ICON } from "@provatia/tokens/parts/icon";
import { css, html, nothing, svg } from "lit";

import { activates } from "./activation.js";
import { associable } from "./associations.js";
import { exposeChoice } from "./exposed-choice.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import { centerOf, drawnHotspots, type Point } from "./graphic.js";
import { onRender } from "./on-render.js";
import { Pairing, PAIRING_STYLES } from "./pairing.js";

/** The line of an association from `from` to `to`, over a halo. */
function associationLine(from: Point, to: Point) {
  const line = svg`<line x1=${from.x} y1=${from.y} x2=${to.x} y2=${to.y}></line>`;
  return svg`<g class="halo">${line}</g><g class="line">${line}</g>`;
}

/**
 * The graphic associate interaction: the candidate pairs areas of an
 * image, each a hotspot, as a {@link Pairing} pairs choices. Each hotspot
 * is a toggle button named by its `hotspot-label`, pressed while it waits
 * for the second of a pair; each pair made is drawn as a line between the
 * two. A hotspot that can take part in no further pair, or any while the
 * interaction is read-only, is marked `aria-disabled` and refuses its
 * activation.
 */
class ProvatiaGraphicAssociateInteraction extends GraphicInteraction {
  static override styles = [
    ...GraphicInteraction.styles,
    ICON,
    PAIRING_STYLES,
    css`
      .association {
        pointer-events: none;
      }
      .association .line {
        stroke: var(--provatia-semantic-color-selected-border);
      }
    `,
  ];

  #pairing: Pairing = new Pairing(this, []);

  protected override groupRole(): "group" {
    return "group";
  }

  protected override renderContent(): void {
    super.renderContent();
    this.#pairing = new Pairing(
      this,
      this.hotspotsOf("qti-associable-hotspot").map((element) =>
        associable(this, element, () => this.hotspotName(element)),
      ),
    );
  }

  protected override render() {
    const associations = this.#pairing.associations;
    const { pairs } = associations;
    const { choices } = this.#pairing;
    const hotspots = [...choices.values()];
    const drawn = new Map(
      drawnHotspots(
        hotspots.map((hotspot) => hotspot.element),
        this.size,
      ).map((it) => [it.element, it]),
    );
    const centers = pairs.map((pair) =>
      pair.map((identifier) => {
        const element = choices.get(identifier)?.element;
        const shape = element && drawn.get(element)?.shape;
        return shape === undefined ? undefined : centerOf(shape);
      }),
    );
    return html` ${this.promptTemplate()}
    ${this.stageTemplate(
      svg`${centers.map(([from, to]) =>
        from === undefined || to === undefined
          ? nothing
          : svg`<g class="association">${associationLine(from, to)}</g>`,
      )}${hotspots.map((hotspot) => {
        const outline = drawn.get(hotspot.element)?.outline;
        const isRefused = associations.refusalOf(hotspot) !== undefined;
        return outline === undefined
          ? nothing
          : svg`<g
                  class="hotspot"
                  data-choice-identifier=${hotspot.identifier}
                  role="button"
                  aria-label=${hotspot.name()}
                  aria-pressed=${String(this.#pairing.picked === hotspot)}
                  aria-disabled=${this.readOnly || isRefused ? "true" : nothing}
                  ?data-refused=${isRefused}
                  tabindex="0"
                  @click=${() => this.#pairing.press(hotspot)}
                  @keydown=${(event: KeyboardEvent) => {
                    if (activates(event)) {
                      this.#pairing.press(hotspot);
                    }
                  }}
                  ${onRender((shown) => {
                    exposeChoice(hotspot.element, shown, this);
                  })}
                >${outline}</g>`;
      })}`,
    )}
    ${this.#pairing.pairsTemplate(
      (identifier) => choices.get(identifier)?.name() ?? identifier,
    )}
    ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-graphic-associate-interaction",
  ProvatiaGraphicAssociateInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-graphic-associate-interaction": ProvatiaGraphicAssociateInteraction;
  }
}
