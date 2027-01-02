import {
  css,
  html,
  nothing,
  svg,
  type SVGTemplateResult,
  type TemplateResult,
} from "lit";

import { isShortcut } from "./activation.js";
import { type ImageSize, outline, type Point } from "./graphic.js";
import type { InteractionElement } from "./interaction-element.js";

/** The units of an image that an arrow key moves the cursor by. */
const STEP = 1;

/**
 * The units that an arrow key with Shift moves the cursor by, which is also
 * the radius of the circle that draws it.
 */
const LONG_STEP = 10;

/** The styles of a {@link KeyboardCursor} and of what its keys do. */
export const CURSOR_STYLES = css`
  .cursor {
    pointer-events: none;
  }
  .cursor .line {
    stroke: var(--provatia-semantic-color-selected-border);
  }
  #keys {
    max-inline-size: var(--provatia-semantic-size-column);
    margin-block: var(--provatia-semantic-space-gap-small) 0;
  }
`;

/**
 * The cursor of the keyboard over the image of an interaction, at its centre
 * until the arrow keys move it. It shows from a focus of the image that
 * matches `:focus-visible`, as one the keyboard moves, or from a key pressed
 * there, until a press of the pointer, which marks a point itself, or the loss
 * of the focus. The image gives it those four events. A screen reader hears
 * where the arrow keys move it, against the size of the image.
 */
export class KeyboardCursor {
  readonly #host: InteractionElement;
  /** Where the arrow keys moved it, since the image took the focus. */
  #moved: Point | undefined;
  #isShown = false;
  /**
   * Whether what the keys do is shown: from when the cursor shows first until
   * a press of the pointer. It stays as the focus leaves, since the control
   * pressed would otherwise move from under the pointer.
   */
  #showsKeys = false;

  constructor(host: InteractionElement) {
    this.#host = host;
  }

  readonly focus = (event: FocusEvent): void => {
    this.#show((event.target as Element).matches(":focus-visible"));
  };

  readonly blur = (): void => {
    this.#moved = undefined;
    this.#show(false);
  };

  readonly press = (): void => {
    this.#showsKeys = false;
    this.#show(false);
  };

  /** The point of an image of `size` that it is at. */
  at({ width, height }: ImageSize): Point {
    return (
      this.#moved ?? { x: Math.round(width / 2), y: Math.round(height / 2) }
    );
  }

  /**
   * Shows it for the key `event` of an image of `size`, and moves it where
   * that is an arrow key, on the whole units within the image, the type of a
   * QTI point's coordinates.
   */
  key(event: KeyboardEvent, size: ImageSize): void {
    this.#show(true);
    const step = event.shiftKey ? LONG_STEP : STEP;
    const move = {
      ArrowLeft: { x: -step, y: 0 },
      ArrowRight: { x: step, y: 0 },
      ArrowUp: { x: 0, y: -step },
      ArrowDown: { x: 0, y: step },
    }[event.key];
    if (move === undefined || isShortcut(event)) {
      return;
    }
    event.preventDefault();
    const { x, y } = this.at(size);
    this.#moved = {
      x: Math.min(Math.max(x + move.x, 0), Math.floor(size.width)),
      y: Math.min(Math.max(y + move.y, 0), Math.floor(size.height)),
    };
    const at = this.#moved;
    this.#host.tell(({ strings }) =>
      strings.point.at(
        at.x,
        Math.floor(size.width),
        at.y,
        Math.floor(size.height),
      ),
    );
  }

  /** Its circle over an image of `size`, while it shows. */
  template(size: ImageSize): SVGTemplateResult | typeof nothing {
    return this.#isShown
      ? svg`<g class="cursor">${outline({ kind: "circle", ...this.at(size), radius: LONG_STEP })}</g>`
      : nothing;
  }

  /** What the keys do, `words`, which describes the image, below it. */
  keysTemplate(words: string): TemplateResult {
    const { language } = this.#host.locale;
    const isHidden = !this.#showsKeys || this.#host.readOnly;
    return html`<p id="keys" lang=${language} ?hidden=${isHidden}>
      <bdi>${words}</bdi>
    </p>`;
  }

  #show(isShown: boolean): void {
    this.#isShown = isShown;
    this.#showsKeys ||= isShown;
    this.#host.requestUpdate();
  }
}
