import { FRAME } from "@provatia/tokens/parts/frame";
import {
  css,
  html,
  nothing,
  svg,
  type SVGTemplateResult,
  type TemplateResult,
} from "lit";

import { responseOf, valuesOf } from "../content/response-values.js";
import { activates } from "./activation.js";
import { mostOf } from "./choice-selection.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import type { ImageSize, Point } from "./graphic.js";
import { CURSOR_STYLES, KeyboardCursor } from "./keyboard-cursor.js";
import { textNameOf } from "./text-alternative.js";

function isSame(one: Point, other: Point): boolean {
  return one.x === other.x && one.y === other.y;
}

/**
 * What the select point and the position object interaction share: the
 * candidate places points on the image, up to `max-choices`, or one that a
 * later one replaces where the interaction takes one, by a click or a tap, or
 * by the space bar or Enter at the {@link KeyboardCursor}, which remove a
 * point that is there. Each point placed is listed with a control that removes
 * it. The points are in the image's coordinate space (INT-061), rounded to
 * whole units.
 */
export abstract class PointInteraction extends GraphicInteraction {
  /**
   * The `max-choices` of an interaction that declares none, which the QTI
   * 3.0.1 XSD defaults to 0, no limit, for a select point interaction, and
   * to 1 for a position object interaction.
   */
  protected abstract readonly defaultMaxChoices: number;

  static override styles = [
    ...GraphicInteraction.styles,
    FRAME,
    CURSOR_STYLES,
    css`
      .surface {
        fill: transparent;
        cursor: crosshair;
      }
      .points {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
        margin: var(--provatia-semantic-space-gap-small) 0 0;
        padding: 0;
        list-style-type: none;
      }
      .points li {
        display: flex;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-small);
      }
    `,
  ];

  readonly #cursor: KeyboardCursor = new KeyboardCursor(this);

  /** The points placed, in the order they were placed. */
  protected get points(): Point[] {
    return valuesOf(this.response, "point").map((point) => {
      const [x, y] = point as [number, number];
      return { x, y };
    });
  }

  /**
   * Records `points`, unless the interaction is read-only, and has a screen
   * reader hear what was `done`.
   */
  #record(points: readonly Point[], done: "placed" | "removed"): void {
    if (this.readOnly) {
      return;
    }
    this.respond(
      responseOf(
        points.map((point) => [point.x, point.y]),
        "point",
        this.declaration?.cardinality ?? "single",
      ),
    );
    this.tell(({ strings }) => strings.point[done]);
  }

  /**
   * Places `point`: in place of the one placed where the interaction takes
   * one, and otherwise after the others, unless it is one of them, as at the
   * second click of a double click; once `max-choices` are placed, it is
   * refused with the message of the maximum.
   */
  protected place(point: Point): void {
    const most = mostOf(this, this.defaultMaxChoices);
    const { points } = this;
    if (most === 1) {
      this.#record([point], "placed");
    } else if (points.some((placed) => isSame(placed, point))) {
      return;
    } else if (most === 0 || points.length < most) {
      this.#record([...points, point], "placed");
    } else if (!this.readOnly) {
      this.refuse("max_choices");
    }
  }

  /**
   * Removes the point at `index`, unless the interaction is read-only, and
   * focuses the control that takes the place of its own: the next point's,
   * else the previous point's, else the image.
   */
  #remove(index: number): void {
    if (this.readOnly) {
      return;
    }
    this.#record(
      this.points.filter((_, other) => other !== index),
      "removed",
    );
    this.focusAfterUpdate(
      `#remove-${String(index)}`,
      `#remove-${String(index - 1)}`,
      "#surface",
    );
  }

  /** Answers a key of the image, of `size`. */
  #key(event: KeyboardEvent, size: ImageSize): void {
    this.#cursor.key(event, size);
    if (!activates(event)) {
      return;
    }
    const { points } = this;
    const cursor = this.#cursor.at(size);
    const others = points.filter((point) => !isSame(point, cursor));
    if (others.length < points.length) {
      this.#record(others, "removed");
    } else {
      this.place(cursor);
    }
  }

  /** What a component shows between the image and the points placed. */
  protected tray(): TemplateResult | typeof nothing {
    return nothing;
  }

  /** The marks of the points placed, drawn over the image. */
  protected abstract marks(points: readonly Point[]): SVGTemplateResult;

  protected override render() {
    const size = this.size;
    const strings = this.locale.strings.point;
    const points = this.points;
    return html` ${this.promptTemplate()}
    ${this.stageTemplate(
      size === undefined
        ? svg``
        : svg`${this.marks(points)}<rect
              id="surface"
              class="surface"
              x="0"
              y="0"
              width=${size.width}
              height=${size.height}
              tabindex="0"
              role="application"
              aria-label=${this.image === undefined ? "" : textNameOf(this.image, this)}
              aria-describedby=${this.hasPrompt ? "prompt keys" : "keys"}
              @pointerdown=${this.#cursor.press}
              @click=${(event: MouseEvent) => {
                const point = this.pointOf(event);
                if (point !== undefined) {
                  this.place(point);
                }
              }}
              @keydown=${(event: KeyboardEvent) => this.#key(event, size)}
              @focus=${this.#cursor.focus}
              @blur=${this.#cursor.blur}
            ></rect>${this.#cursor.template(size)}`,
      true,
    )}
    ${this.#cursor.keysTemplate(strings.keys)} ${this.tray()}
    ${
      points.length === 0
        ? nothing
        : html`<ul class="points" lang=${this.locale.language}>
            ${points.map(
              (point, index) =>
                html`<li>
                  <span id=${`point-${String(index)}`}>
                    ${
                      // One text: Chromium leaves a space that stands alone
                      // between two out of the name of the control below.
                      `${strings.label} ${String(point.x)}, ${String(point.y)}`
                    }
                  </span>
                  <button
                    class="provatia-button"
                    id=${`remove-${String(index)}`}
                    aria-labelledby=${`remove-${String(index)} point-${String(index)}`}
                    aria-disabled=${this.readOnly ? "true" : nothing}
                    @click=${() => this.#remove(index)}
                  >
                    ${strings.remove}
                  </button>
                </li>`,
            )}
          </ul>`
    }
    ${this.messagesTemplate()}`;
  }
}
