import { BUTTON } from "@provatia/tokens/parts/button";
import {
  css,
  html,
  nothing,
  svg,
  type SVGTemplateResult,
  type TemplateResult,
} from "lit";

import { activates } from "./activation.js";
import { GraphicInteraction } from "./graphic-interaction.js";
import {
  CURSOR_LONG_STEP,
  keysTemplate,
  movedCursor,
  outline,
  type Point,
} from "./graphic.js";
import { textAlternativeOf } from "./text-alternative.js";
import { responseOf, valuesOf } from "./values.js";

/**
 * What the select point and the position object interaction share: the
 * candidate places points on the image, up to `max-choices`, or one that a
 * later one replaces when the response holds a single point, by clicking
 * or tapping the image; with the keyboard, the image takes the focus,
 * shows a cursor at its centre that the arrow keys move, by 10 with Shift,
 * and the space bar or Enter places a point at the cursor, or removes the
 * point there. Each point placed is listed with a control that removes it.
 * The points are in the image's coordinate space (INT-061), rounded to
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
    BUTTON,
    css`
      .surface {
        fill: transparent;
        cursor: crosshair;
      }
      .cursor {
        pointer-events: none;
      }
      .cursor .line {
        stroke: var(--provatia-semantic-color-selected-border);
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

  /** Where the keyboard's cursor is, once the candidate moves it. */
  #cursor: Point | undefined;
  /**
   * Whether the cursor shows: from a focus of the image that matches
   * `:focus-visible`, as one the keyboard moves, or from a key the image
   * answers, until a press of the pointer, which marks a point itself, or
   * the loss of the focus.
   */
  #showsCursor = false;
  /**
   * Whether what the keys do is shown: from when the cursor shows first until a press
   * of the pointer on it. It stays as the focus leaves, since the control
   * pressed would otherwise move from under the pointer.
   */
  #showsKeys = false;

  /** The points placed, in the order they were placed. */
  protected get points(): Point[] {
    return valuesOf(this.response, "point").map((point) => {
      const [x, y] = point as [number, number];
      return { x, y };
    });
  }

  /** The cursor's place: where the candidate moved it, else the centre. */
  get #cursorPoint(): Point | undefined {
    const size = this.size;
    return (
      this.#cursor ??
      (size === undefined
        ? undefined
        : { x: Math.round(size.width / 2), y: Math.round(size.height / 2) })
    );
  }

  /**
   * Records `points` as the candidate's and reports them, unless the
   * interaction is read-only.
   */
  #record(points: readonly Point[]): void {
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
  }

  /**
   * Places `point`: in place of the one placed when the response holds a
   * single point, and otherwise after the others; once `max-choices` are
   * placed, it is refused with the message of the maximum.
   */
  protected place(point: Point): void {
    if (this.declaration?.cardinality !== "multiple") {
      this.#record([point]);
      return;
    }
    const most = Number(
      this.interaction.getAttribute("max-choices") ?? this.defaultMaxChoices,
    );
    if (most === 0 || this.points.length < most) {
      this.#record([...this.points, point]);
    } else if (!this.readOnly) {
      this.refuse("max_choices");
    }
  }

  /** Answers the keys of the image: the cursor's moves and a placement. */
  #key(event: KeyboardEvent): void {
    const cursor = this.#cursorPoint;
    const size = this.size;
    if (cursor === undefined || size === undefined) {
      return;
    }
    if (!this.#showsCursor) {
      this.#showsCursor = true;
      this.#showsKeys = true;
      this.requestUpdate();
    }
    if (activates(event)) {
      const at = this.points.findIndex(
        (point) => point.x === cursor.x && point.y === cursor.y,
      );
      if (at === -1) {
        this.place(cursor);
      } else {
        this.#record(this.points.filter((_, index) => index !== at));
      }
      return;
    }
    const moved = movedCursor(cursor, event, size);
    if (moved !== undefined) {
      event.preventDefault();
      this.#cursor = moved;
      this.requestUpdate();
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
    const cursor = this.#cursorPoint;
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
              aria-label=${this.image === undefined ? "" : textAlternativeOf(this.image)}
              aria-describedby=${this.hasPrompt ? "prompt keys" : "keys"}
              @pointerdown=${() => {
                this.#showsCursor = false;
                this.#showsKeys = false;
                this.requestUpdate();
              }}
              @click=${(event: MouseEvent) => {
                const point = this.pointOf(event);
                if (point !== undefined) {
                  this.place(point);
                }
              }}
              @keydown=${(event: KeyboardEvent) => {
                this.#key(event);
              }}
              @focus=${(event: FocusEvent) => {
                this.#showsCursor = (event.target as Element).matches(
                  ":focus-visible",
                );
                this.#showsKeys ||= this.#showsCursor;
                this.requestUpdate();
              }}
              @blur=${() => {
                this.#showsCursor = false;
                this.#cursor = undefined;
                this.requestUpdate();
              }}
            ></rect>${
              this.#showsCursor && cursor !== undefined
                ? svg`<g class="cursor">${outline({
                    kind: "circle",
                    x: cursor.x,
                    y: cursor.y,
                    radius: CURSOR_LONG_STEP,
                  })}</g>`
                : nothing
            }`,
    )}
    ${keysTemplate(strings.keys, this.locale.language, this.#showsKeys && !this.readOnly)}
    ${this.tray()}
    ${
      points.length === 0
        ? nothing
        : html`<ul class="points" lang=${this.locale.language}>
            ${points.map(
              (point, index) =>
                html`<li>
                  <span id=${`point-${String(index)}`}>
                    ${strings.label} ${point.x}, ${point.y}
                  </span>
                  <button
                    class="provatia-button"
                    id=${`remove-${String(index)}`}
                    aria-labelledby=${`remove-${String(index)} point-${String(index)}`}
                    aria-disabled=${this.readOnly ? "true" : nothing}
                    @click=${() => {
                      this.#record(
                        points.filter((_, other) => other !== index),
                      );
                      this.focusAfterUpdate(
                        `#remove-${String(index)}`,
                        `#remove-${String(index - 1)}`,
                        "#surface",
                      );
                    }}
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
