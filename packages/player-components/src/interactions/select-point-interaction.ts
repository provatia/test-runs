import { css, svg, type SVGTemplateResult } from "lit";

import type { Point } from "./graphic.js";
import { PointInteraction } from "./point-interaction.js";

/**
 * The select point interaction: the candidate marks points of an image,
 * one, or, bound to a response of multiple cardinality, up to
 * `max-choices`, each shown by a mark; no area of the image is shown, as
 * the QTI 3.0.1 information model, section 2.4.3.5, requires.
 */
class ProvatiaSelectPointInteraction extends PointInteraction {
  static override styles = [
    ...PointInteraction.styles,
    css`
      .mark {
        r: var(--provatia-semantic-size-marker);
        fill: var(--provatia-semantic-color-action-default);
        stroke: var(--provatia-semantic-color-surface-default);
        stroke-width: var(--provatia-semantic-size-border-selected);
        pointer-events: none;
      }
    `,
  ];

  protected readonly defaultMaxChoices = 0;

  protected override marks(points: readonly Point[]): SVGTemplateResult {
    return svg`${points.map(
      (point) =>
        svg`<circle class="mark" cx=${point.x} cy=${point.y}></circle>`,
    )}`;
  }
}

customElements.define(
  "provatia-select-point-interaction",
  ProvatiaSelectPointInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-select-point-interaction": ProvatiaSelectPointInteraction;
  }
}
