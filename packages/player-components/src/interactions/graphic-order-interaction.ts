import { css, html, nothing, svg } from "lit";
import { ref } from "lit/directives/ref.js";

import { activates } from "./activation.js";
import { CHOICE_STATES, exposeChoice } from "./aria.js";
import { isSelectionFull, selectionAfter } from "./choice-selection.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import { centerOf, drawnHotspots } from "./graphic.js";
import { responseOf, valuesOf } from "./values.js";

/**
 * The states the component sets on a hotspot, and its name, which begins
 * with the hotspot's place in the order.
 */
const ORDERED_STATES: ReadonlySet<string> = new Set([
  ...CHOICE_STATES,
  "aria-label",
]);

/**
 * The graphic order interaction: the candidate orders areas of an image,
 * each a hotspot, by pressing them in turn, all of them, or up to
 * `max-choices` where the interaction declares it. Each hotspot is a toggle
 * button named by its `hotspot-label`, pressed once ordered, and drawn with
 * its place in the order, which then begins its name, so that the name
 * holds the text drawn on it; pressing an ordered hotspot takes it out of
 * the order, and those after it move up a place. The order is listed beneath
 * the image.
 */
class ProvatiaGraphicOrderInteraction extends GraphicInteraction {
  static override styles = [
    ...GraphicInteraction.styles,
    css`
      .place circle {
        r: var(--provatia-semantic-size-badge);
        fill: var(--provatia-semantic-color-action-default);
        stroke: var(--provatia-semantic-color-surface-default);
        stroke-width: var(--provatia-semantic-size-border-selected);
      }
      .place text {
        fill: var(--provatia-semantic-color-text-on-action);
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-small);
        font-weight: var(--provatia-semantic-font-weight-strong);
        text-anchor: middle;
        dominant-baseline: central;
      }
      .place {
        pointer-events: none;
      }
      .order {
        margin-block: var(--provatia-semantic-space-gap-small) 0;
        margin-inline: 0;
        padding-inline-start: var(--provatia-semantic-space-gap-medium);
      }
      .label {
        margin-block-start: var(--provatia-semantic-space-gap-medium);
        font-weight: var(--provatia-semantic-font-weight-strong);
      }
    `,
  ];

  /** The hotspots, in the order of the content. */
  get #hotspots(): Element[] {
    return this.hotspotsOf("qti-hotspot-choice");
  }

  /**
   * How many hotspots the candidate orders at most: `max-choices`, or all
   * of them where the interaction does not declare it.
   */
  get #rules() {
    return {
      allowsMultiple: true,
      maxChoices: Number(this.interaction.getAttribute("max-choices") ?? "0"),
    };
  }

  /** The identifiers of the ordered hotspots, in order. */
  get #ordered(): readonly string[] {
    return valuesOf(this.response, "identifier").map(String);
  }

  /**
   * Orders `identifier` last, or takes it out of the order, unless the
   * interaction is read-only; one more than `max-choices` allows is
   * refused with the message of the maximum.
   */
  #press(identifier: string): void {
    if (this.readOnly) {
      return;
    }
    const ordered = selectionAfter(this.#ordered, identifier, this.#rules);
    if (ordered === undefined) {
      this.refuse("max_choices");
    } else {
      this.respond(responseOf(ordered, "identifier", "ordered"));
    }
  }

  /**
   * The label of each hotspot, by identifier: the `aria-label` content
   * gives it, which the component composes with its place, or its name.
   */
  get #labels(): ReadonlyMap<string, string> {
    return new Map(
      this.#hotspots.map((hotspot) => {
        const identifier = hotspot.getAttribute("identifier") ?? "";
        return [
          identifier,
          hotspot.getAttribute("aria-label") ?? this.hotspotName(hotspot),
        ];
      }),
    );
  }

  protected override groupRole(): "group" {
    return "group";
  }

  protected override render() {
    const ordered = this.#ordered;
    const places = new Map(
      ordered.map((identifier, place) => [identifier, place]),
    );
    const labels = this.#labels;
    const isFull = isSelectionFull(ordered, this.#rules);
    return html` ${this.promptTemplate()}
    ${this.stageTemplate(
      svg`${drawnHotspots(this.#hotspots, this.size).map(
        ({ element: hotspot, shape, outline }) => {
          const identifier = hotspot.getAttribute("identifier") ?? "";
          const place = places.get(identifier) ?? -1;
          const center = centerOf(shape);
          return svg`<g
                  class="hotspot"
                  data-choice-identifier=${identifier}
                  role="button"
                  aria-label=${`${place === -1 ? "" : `${String(place + 1)} `}${labels.get(identifier) ?? identifier}`}
                  aria-pressed=${String(place !== -1)}
                  aria-disabled=${this.readOnly || (isFull && place === -1) ? "true" : nothing}
                  tabindex="0"
                  @click=${() => {
                    this.#press(identifier);
                  }}
                  @keydown=${(event: KeyboardEvent) => {
                    if (activates(event)) {
                      this.#press(identifier);
                    }
                  }}
                  ${ref((shown) => {
                    if (shown !== undefined) {
                      exposeChoice(hotspot, shown, this, ORDERED_STATES);
                    }
                  })}
                >${outline}${
                  place === -1
                    ? nothing
                    : svg`<g class="place" aria-hidden="true">
                        <circle cx=${center.x} cy=${center.y}></circle>
                        <text x=${center.x} y=${center.y}>${place + 1}</text>
                      </g>`
                }</g>`;
        },
      )}`,
    )}
    ${
      ordered.length === 0
        ? nothing
        : html`<div id="order-label" class="label" lang=${this.locale.language}>
              ${this.locale.strings.order.answer}
            </div>
            <ol class="order" aria-labelledby="order-label">
              ${ordered.map(
                (identifier) =>
                  html`<li>${labels.get(identifier) ?? identifier}</li>`,
              )}
            </ol>`
    }
    ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-graphic-order-interaction",
  ProvatiaGraphicOrderInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-graphic-order-interaction": ProvatiaGraphicOrderInteraction;
  }
}
