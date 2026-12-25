import { ICON } from "@provatia/tokens/parts/icon";
import { BUTTON } from "@provatia/tokens/parts/button";
import { css, html, nothing, type PropertyValues, svg } from "lit";
import { ref } from "lit/directives/ref.js";

import { activates } from "./activation.js";
import { exposeChoice } from "./aria.js";
import { associable, type Associable } from "./associations.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import { centerOf, drawnHotspots, type Point } from "./graphic.js";
import { Pairing, PAIRING_STYLES } from "./pairing.js";

/** A hotspot of the graphic associate interaction, as the component shows it. */
interface AssociableHotspot extends Associable {
  /** The hotspot's QTI element. */
  readonly element: Element;
  /** The label that names it. */
  readonly label: string;
}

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
    BUTTON,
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

  /** The hotspots, by identifier, in the order of the content. */
  #hotspots: ReadonlyMap<string, AssociableHotspot> = new Map();
  readonly #pairing: Pairing<AssociableHotspot> =
    new Pairing<AssociableHotspot>(this);

  protected override groupRole(): "group" {
    return "group";
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    if (changed.has("interaction")) {
      this.#hotspots = new Map(
        this.hotspotsOf("qti-associable-hotspot").map((element) => {
          const hotspot = {
            ...associable(element),
            element,
            label: this.hotspotName(element),
          };
          return [hotspot.identifier, hotspot];
        }),
      );
    }
  }

  /**
   * Undoes the pair at `index` and focuses the control that takes the
   * place of its own: the next pair's, else the previous pair's, else the
   * first hotspot.
   */
  #remove(index: number): void {
    if (this.#pairing.remove(index)) {
      this.focusAfterUpdate(
        `#remove-${String(index)}`,
        `#remove-${String(index - 1)}`,
        ".hotspot",
      );
    }
  }

  protected override render() {
    const associations = this.#pairing.associations;
    const { pairs } = associations;
    const hotspots = [...this.#hotspots.values()];
    const drawn = new Map(
      drawnHotspots(
        hotspots.map((hotspot) => hotspot.element),
        this.size,
      ).map((it) => [it.element, it]),
    );
    const centers = pairs.map((pair) =>
      pair.map((identifier) => {
        const element = this.#hotspots.get(identifier)?.element;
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
        return outline === undefined
          ? nothing
          : svg`<g
                  class="hotspot"
                  data-choice-identifier=${hotspot.identifier}
                  role="button"
                  aria-label=${hotspot.label}
                  aria-pressed=${String(this.#pairing.picked === hotspot)}
                  aria-disabled=${this.readOnly || !associations.mayTakePart(hotspot) ? "true" : nothing}
                  tabindex="0"
                  @click=${() => {
                    this.#pairing.press(hotspot);
                  }}
                  @keydown=${(event: KeyboardEvent) => {
                    if (activates(event)) {
                      this.#pairing.press(hotspot);
                    }
                  }}
                  ${ref((shown) => {
                    if (shown !== undefined) {
                      exposeChoice(hotspot.element, shown, this);
                    }
                  })}
                >${outline}</g>`;
      })}`,
    )}
    ${this.#pairing.pairsTemplate(
      (identifier) => this.#hotspots.get(identifier)?.label ?? identifier,
      (index) => {
        this.#remove(index);
      },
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
