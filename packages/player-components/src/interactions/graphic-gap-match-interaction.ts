import { PICK } from "@provatia/tokens/parts/pick";
import { css, html, nothing, type PropertyValues, svg } from "lit";
import { ref } from "lit/directives/ref.js";

import { activates } from "./activation.js";
import { CHOICE_STATES, exposeChoice, referencedElements } from "./aria.js";
import { associable, type Associable } from "./associations.js";
import { CHOICES_POSITION_STYLES } from "./choices-position-styles.js";
import {
  GAP_FILLING_STYLES,
  type GapChoice,
  GapFilling,
} from "./gap-filling.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import { boxOf, drawnHotspots, type Shape } from "./graphic.js";
import { slottedContent } from "./slotted.js";
import { textAlternativeOf } from "./text-alternative.js";

/**
 * The attributes the component sets on a hotspot from what the candidate
 * does: the states of a choice, and the name and the description, which
 * tell the choices it holds.
 */
const HELD_STATES: ReadonlySet<string> = new Set([
  ...CHOICE_STATES,
  "aria-label",
  "aria-describedby",
]);

/** A choice, with what shows it once placed on a hotspot. */
interface GraphicGapChoice extends GapChoice {
  /**
   * The text that names it: its `object-label`, its image's alternative
   * text, or its text.
   */
  readonly name: string;
  /** The URL of its image, as rendered, if it is an image. */
  readonly source: string | undefined;
}

/** A hotspot of the graphic gap match interaction. */
interface GapHotspot extends Associable {
  /** The hotspot's QTI element. */
  readonly element: Element;
}

/**
 * The graphic gap match interaction: the candidate places its choices,
 * images or texts, on areas of an image, each a hotspot, up to
 * `max-associations`, each choice on as many hotspots as its `match-max`,
 * each hotspot holding as many as its own, and only those the match groups
 * allow (INT-030), as {@link GapFilling} places them. A hotspot shows the
 * choices it holds: the texts, which a person sees on it, are part of its
 * name, and the images describe it. The choices stand above the
 * image, or where a class `qti-choices-<side>` of the QTI 3 shared
 * vocabulary places them, as wide as its `data-choices-container-width`;
 * in an interaction of its class `qti-unselected-hidden`, a hotspot is
 * drawn only while a choice is picked or dragged, or while it has the
 * focus.
 */
class ProvatiaGraphicGapMatchInteraction extends GraphicInteraction {
  static override styles = [
    ...GraphicInteraction.styles,
    PICK,
    CHOICES_POSITION_STYLES,
    ...GAP_FILLING_STYLES,
    css`
      :host(.qti-unselected-hidden)
        .hotspots:not([data-matching])
        .hotspot:not(:focus-visible)
        :is(.halo, .line) {
        stroke: transparent;
      }
      .held {
        pointer-events: none;
      }
      .hotspot[data-drop-target] .halo {
        stroke-width: var(--provatia-semantic-size-halo-selected);
      }
      .hotspot[data-drop-target] .line {
        stroke: var(--provatia-semantic-color-selected-border);
        stroke-width: calc(2 * var(--provatia-semantic-size-border-selected));
      }
      .held text {
        fill: var(--provatia-semantic-color-text-on-action);
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-small);
        font-weight: var(--provatia-semantic-font-weight-strong);
        text-anchor: middle;
        dominant-baseline: central;
        paint-order: stroke;
        stroke: var(--provatia-semantic-color-action-default);
        stroke-width: var(--provatia-semantic-size-halo-default);
      }
    `,
  ];

  /** The choices, by identifier, in the order of the content. */
  #choices: ReadonlyMap<string, GraphicGapChoice> = new Map();
  /** The hotspots, by identifier, in the order of the content. */
  #hotspots: ReadonlyMap<string, GapHotspot> = new Map();
  readonly #filling: GapFilling<GraphicGapChoice> =
    new GapFilling<GraphicGapChoice>(this);

  protected override groupRole(): "group" {
    return "group";
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    if (changed.has("interaction") || changed.has("context")) {
      this.#hotspots = new Map(
        this.hotspotsOf("qti-associable-hotspot").map((element) => {
          const hotspot = { ...associable(element), element };
          return [hotspot.identifier, hotspot];
        }),
      );
    }
  }

  /** Renders the content of each choice, which the choice's slot shows. */
  protected override content(): Node[] {
    const elements = [...this.interaction.children].filter(
      (child) =>
        child.localName === "qti-gap-img" || child.localName === "qti-gap-text",
    );
    const contents = elements.map((element, index) =>
      slottedContent(
        "span",
        `choice-${String(index)}`,
        this.context.renderChildren(element),
        element,
      ),
    );
    this.#choices = new Map(
      elements.map((element, index) => {
        const image = contents[index]?.querySelector("img");
        const associated = associable(element);
        const alternative = textAlternativeOf(element);
        const choice = {
          ...associated,
          element,
          name:
            element.getAttribute("object-label") ??
            (alternative === "" ? associated.identifier : alternative),
          source: image?.src,
        };
        return [choice.identifier, choice];
      }),
    );
    return contents;
  }

  /**
   * The choices `held` that a hotspot of the shape `shape` holds, drawn side
   * by side in its box: an image fitted to its share of the box, or a text
   * at its centre.
   */
  #held(held: readonly GraphicGapChoice[], shape: Shape) {
    const box = boxOf(shape);
    const width = box.width / Math.max(held.length, 1);
    return held.map((choice, index) => {
      const x = box.x + width * index;
      return choice.source === undefined
        ? svg`<text x=${x + width / 2} y=${box.y + box.height / 2}>${choice.name}</text>`
        : svg`<image
            href=${choice.source}
            x=${x}
            y=${box.y}
            width=${width}
            height=${box.height}
            preserveAspectRatio="xMidYMid meet"
          ></image>`;
    });
  }

  /** The name of `hotspot` without the choices it holds. */
  #ownName({ element }: GapHotspot): string {
    return element.getAttribute("aria-label") ?? this.hotspotName(element);
  }

  /**
   * The choices of `held` that describe `hotspot`: the images, and the texts
   * too where the content names it by another element.
   */
  #describing(
    { element }: GapHotspot,
    held: readonly GraphicGapChoice[],
  ): readonly GraphicGapChoice[] {
    return element.hasAttribute("aria-labelledby")
      ? held
      : held.filter((choice) => choice.source !== undefined);
  }

  protected override render() {
    const filling = this.#filling.filling;
    const held = new Map<string, GraphicGapChoice[]>();
    for (const [source, target] of filling.pairs) {
      const choice = this.#choices.get(source);
      if (choice !== undefined) {
        held.set(target, [...(held.get(target) ?? []), choice]);
      }
    }
    const hotspots = [...this.#hotspots.values()];
    return html` ${this.promptTemplate()}
      ${hotspots.map((hotspot) => {
        const names = this.#describing(
          hotspot,
          held.get(hotspot.identifier) ?? [],
        ).map((choice) => choice.name);
        return names.length === 0
          ? nothing
          : html`<span id=${`held-${hotspot.identifier}`} hidden>
              ${names.join(", ")}
            </span>`;
      })}
      <div class="layout">
        ${this.#filling.choicesTemplate(
          [...this.#choices.values()],
          this.renderRoot as ShadowRoot,
          (stack) => {
            const identifier = stack
              .map((element) => element.closest<SVGElement>(".hotspot"))
              .find((found) => found !== null)?.dataset["choiceIdentifier"];
            return identifier === undefined
              ? undefined
              : this.#hotspots.get(identifier);
          },
        )}
        <div
          class="hotspots target"
          ?data-matching=${
            this.#filling.picked !== undefined || this.#filling.isDragging
          }
        >
          ${this.stageTemplate(
            svg`${drawnHotspots(
              hotspots.map((hotspot) => hotspot.element),
              this.size,
            ).map(({ shape, outline }, index) => {
              const hotspot = hotspots[index];
              if (hotspot === undefined) {
                return nothing;
              }
              const holding = held.get(hotspot.identifier) ?? [];
              return svg`<g
                    class="hotspot"
                    data-choice-identifier=${hotspot.identifier}
                    role="button"
                    aria-label=${[
                      this.#ownName(hotspot),
                      ...holding
                        .filter((choice) => choice.source === undefined)
                        .map((choice) => choice.name),
                    ].join(", ")}
                    aria-disabled=${this.readOnly ? "true" : nothing}
                    ?data-drop-target=${this.#filling.dropTarget === hotspot}
                    tabindex="0"
                    @click=${() => {
                      this.#filling.pressGap(hotspot);
                    }}
                    @keydown=${(event: KeyboardEvent) => {
                      if (activates(event)) {
                        this.#filling.pressGap(hotspot);
                      }
                    }}
                    ${ref((shown) => {
                      if (shown instanceof Element) {
                        exposeChoice(hotspot.element, shown, this, HELD_STATES);
                        // The content's descriptions, then the choices that
                        // describe the hotspot.
                        const heldBy = (
                          this.renderRoot as ShadowRoot
                        ).getElementById(`held-${hotspot.identifier}`);
                        shown.ariaDescribedByElements = [
                          ...referencedElements(
                            hotspot.element,
                            "aria-describedby",
                            this,
                          ),
                          ...(heldBy === null ? [] : [heldBy]),
                        ];
                      }
                    })}
                  >${outline}<g class="held">${this.#held(holding, shape)}</g></g>`;
            })}`,
          )}
        </div>
      </div>
      ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-graphic-gap-match-interaction",
  ProvatiaGraphicGapMatchInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-graphic-gap-match-interaction": ProvatiaGraphicGapMatchInteraction;
  }
}
