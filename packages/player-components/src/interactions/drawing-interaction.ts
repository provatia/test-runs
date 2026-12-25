import type { QtiValue } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { css, html, nothing, type PropertyValues, svg } from "lit";

import { UnloadableImageError } from "../errors.js";
import { RenderingFailedEvent } from "../events.js";
import { loadedUrl } from "../item/html-subset.js";
import { DelayedReport } from "./delayed-report.js";
import { followDrag, startsDrag } from "./dragging.js";
import {
  CURSOR_LONG_STEP,
  GRAPHIC_STYLES,
  imageOf,
  type ImageSize,
  imageSize,
  keysTemplate,
  movedCursor,
  outline,
  type Point,
  pointAt,
} from "./graphic.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { textAlternativeOf } from "./text-alternative.js";
import { valuesOf } from "./values.js";

/**
 * The media types a canvas encodes, by the extension of an image's file,
 * each the type whose registration in the IANA media types registry lists
 * the extension (INT-035).
 */
const ENCODED_TYPES: Readonly<Record<string, string>> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
};

/**
 * The drawing interaction: the candidate draws lines on an image, its
 * canvas, and the response is the canvas with the lines, a file in the
 * format of the canvas's image, or in PNG where the browser does not write
 * that format (INT-035). A line is drawn by dragging with
 * a mouse, a pen, or a touch; without dragging, each tap, or each press of
 * the space bar at the pen the arrow keys move, by 10 with Shift, adds a
 * point to a line of straight segments, which the control that ends the
 * line, or Escape, ends. A control clears every line, and then brings them
 * back until the candidate draws anew. A drawing the
 * response recorded before, as when an attempt resumes, is shown on the
 * canvas, and further lines are drawn over it. The canvas is drawn from the
 * image's URL, an SVG `object` included, which a canvas draws without
 * running its scripts; an image that cannot be loaded, the canvas or a
 * recorded drawing, is reported with a `RenderingFailedEvent` carrying an
 * `UnloadableImageError`, and only the latest image asked for is drawn. The
 * canvas takes no line until its image and the recorded drawing show.
 */
class ProvatiaDrawingInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    BUTTON,
    GRAPHIC_STYLES,
    css`
      :host {
        display: block;
      }
      canvas {
        display: block;
        max-width: 100%;
        height: auto;
        zoom: var(--provatia-component-non-text-zoom);
        cursor: crosshair;
        /* The canvas takes a touch as a line, not as a scroll of the page. */
        touch-action: none;
      }
      .overlay {
        /* The pen is drawn above the canvas, which takes the pointer. */
        pointer-events: none;
      }
      .pen .line {
        stroke: var(--provatia-semantic-color-selected-border);
      }
      .controls {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
        margin-block-start: var(--provatia-semantic-space-gap-small);
      }
    `,
  ];

  /** The image of the canvas, loaded to be drawn on. */
  #image: HTMLImageElement | undefined;
  #naturalSize: ImageSize | undefined;
  /** The lines drawn, each its points in the canvas's coordinates. */
  #lines: Point[][] = [];
  /** The line of points added one at a time, while it is not ended. */
  #pointLine: Point[] | undefined;
  /** What the candidate cleared, until they draw anew. */
  #cleared:
    | {
        readonly lines: Point[][];
        readonly restored: HTMLImageElement | undefined;
      }
    | undefined;
  /** Where the pen of the keyboard is, once the candidate moves it. */
  #pen: Point | undefined;
  /**
   * Whether the pen shows: from a focus of the canvas that matches
   * `:focus-visible`, as one the keyboard moves, or from a key the canvas
   * answers, until a press of the pointer, which marks a point itself, or
   * the loss of the focus.
   */
  #showsPen = false;
  /**
   * Whether what the keys do is shown: from when the pen shows first until a press
   * of the pointer on it. It stays as the focus leaves, since the control
   * pressed would otherwise move from under the pointer.
   */
  #showsKeys = false;
  /**
   * The drawing a response recorded before the component showed it, as
   * when an attempt resumes, which the canvas shows in place of its image.
   */
  #restored: HTMLImageElement | undefined;
  /** The image of the canvas last asked for, while it loads. */
  #loadingImage: HTMLImageElement | undefined;
  /** The recorded drawing last asked for, while it loads. */
  #loadingRestored: HTMLImageElement | undefined;
  /** Whether the response holds a drawing that the canvas does not show yet. */
  #isRestoring = false;
  /** The response the component last recorded. */
  #recorded: QtiValue | undefined;
  /**
   * Whether the canvas lacks something drawn other than a line that goes
   * on, such as an image just loaded, so that the next update draws all.
   */
  #isStale = true;
  readonly #delayed = new DelayedReport(this, () => {
    this.#record();
  });

  /** Records the points added since the drawing was last recorded, if any. */
  readResponse(): Promise<void> {
    this.#delayed.flush();
    return Promise.resolve();
  }

  /** Asks again for the image of the canvas where it failed to load. */
  loadImageAgain(): void {
    const image = this.#loadingImage;
    if (image?.complete && image.naturalWidth === 0) {
      const { src } = image;
      image.src = src;
    }
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      const source = imageOf(this.interaction);
      const shown =
        source === undefined ? undefined : this.context.renderElement(source);
      const holder = document.createElement("div");
      if (shown !== undefined) {
        holder.append(shown);
      }
      const url = holder.querySelector("img")?.src ?? this.#objectUrl(source);
      this.#loadingImage =
        url === undefined
          ? undefined
          : this.#load(url, (image) => {
              if (this.#loadingImage === image) {
                this.#naturalSize = {
                  width: image.naturalWidth,
                  height: image.naturalHeight,
                };
                this.#image = image;
              }
            });
      this.replaceChildren(...this.promptContent());
    }
    if (
      changed.has("interaction") ||
      (changed.has("response") && !this.#isRecorded(this.response))
    ) {
      this.#restore();
    }
    // The supports choose the variant of the theme, which colours the lines.
    if (
      changed.has("interaction") ||
      changed.has("context") ||
      changed.has("supports")
    ) {
      this.#isStale = true;
    }
  }

  /**
   * Whether `response` is the one the component last recorded, or the file
   * of the same bytes that the kernel recorded for it, which the canvas
   * shows already.
   */
  #isRecorded(response: QtiValue | undefined): boolean {
    const [file] = valuesOf(response, "file") as { data?: unknown }[];
    const [recorded] = valuesOf(this.#recorded, "file") as {
      data?: unknown;
    }[];
    return (
      response === this.#recorded ||
      (file?.data !== undefined && file.data === recorded?.data)
    );
  }

  /**
   * The URL of the image of `source`, an `object` of an image type, SVG
   * included, which the item renderer shows by no `img`: a canvas draws an
   * SVG image without running its scripts.
   */
  #objectUrl(source: Element | undefined): string | undefined {
    const data = source?.getAttribute("data");
    return source?.localName === "object" &&
      (source.getAttribute("type") ?? "").trim().startsWith("image/") &&
      data !== null &&
      data !== undefined
      ? loadedUrl(data, this.context.base)
      : undefined;
  }

  /**
   * Loads the image at `url`, requested without credentials in CORS mode
   * so that the canvas stays readable, and gives it to `loaded` once
   * loaded, then updates; an image that cannot be loaded while it is the
   * latest asked for is reported with a `RenderingFailedEvent`. Returns the
   * image.
   */
  #load(
    url: string,
    loaded: (image: HTMLImageElement) => void,
  ): HTMLImageElement {
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.addEventListener("load", () => {
      loaded(image);
      this.#isStale = true;
      this.requestUpdate();
    });
    image.addEventListener("error", () => {
      if (image !== this.#loadingImage && image !== this.#loadingRestored) {
        // An image asked for before the latest is drawn by no one.
        return;
      }
      if (image === this.#loadingRestored) {
        // The candidate draws on the canvas in place of the drawing.
        this.#loadingRestored = undefined;
        this.#isRestoring = false;
        this.requestUpdate();
      }
      this.dispatchEvent(
        new RenderingFailedEvent(
          new UnloadableImageError(
            url.startsWith("data:")
              ? "the drawing the response holds cannot be shown"
              : `the canvas ${url} cannot be loaded`,
          ),
        ),
      );
    });
    image.src = url;
    return image;
  }

  /** Shows on the canvas the drawing the response holds, if any. */
  #restore(): void {
    this.#isStale = true;
    this.#cleared = undefined;
    const [file] = valuesOf(this.response, "file");
    const { mime, data } = (file ?? {}) as { mime?: unknown; data?: unknown };
    this.#restored = undefined;
    this.#isRestoring = file !== undefined;
    this.#loadingRestored =
      typeof mime === "string" && typeof data === "string"
        ? this.#load(`data:${mime};base64,${data}`, (image) => {
            if (this.#loadingRestored === image) {
              this.#restored = image;
              this.#loadingRestored = undefined;
              this.#isRestoring = false;
            }
          })
        : undefined;
  }

  /**
   * The size of the canvas: the size its image declares, with a length it
   * does not declare taken from its file, as for a graphic interaction.
   */
  get #size(): ImageSize | undefined {
    const source = imageOf(this.interaction);
    return source === undefined
      ? undefined
      : imageSize(source, this.#naturalSize);
  }

  /** The media type of the canvas's image, which the drawing is encoded in. */
  get #type(): string {
    const source = imageOf(this.interaction);
    const typed =
      source?.localName === "object"
        ? source.getAttribute("type")
        : source?.localName === "picture"
          ? source.querySelector("source[type]")?.getAttribute("type")
          : undefined;
    const image =
      source?.localName === "picture" ? source.querySelector("img") : source;
    const extension = (
      image?.getAttribute("src") ??
      image?.getAttribute("data") ??
      ""
    )
      .split(/[?#]/)[0]
      ?.split(".")
      .pop()
      ?.toLowerCase();
    return typed ?? ENCODED_TYPES[extension ?? ""] ?? "image/png";
  }

  get #canvas(): HTMLCanvasElement | null {
    return this.renderRoot.querySelector("canvas");
  }

  /**
   * The context of the canvas, with the stroke the theme gives a line, once
   * the canvas is shown.
   */
  #strokeContext(): CanvasRenderingContext2D | undefined {
    const context = this.#canvas?.getContext("2d");
    if (context === null || context === undefined) {
      return undefined;
    }
    const { width } = context.canvas.getBoundingClientRect();
    const style = getComputedStyle(this);
    context.strokeStyle = style
      .getPropertyValue("--provatia-semantic-color-action-default")
      .trim();
    context.fillStyle = context.strokeStyle;
    // As wide on the screen however large the canvas is.
    context.lineWidth =
      Number.parseFloat(
        style.getPropertyValue("--provatia-semantic-size-focus-width"),
      ) * (width === 0 ? 1 : context.canvas.width / width);
    context.lineCap = "round";
    context.lineJoin = "round";
    return context;
  }

  /** Draws the image and every line on the canvas. */
  #paint(): void {
    const context = this.#strokeContext();
    if (context === undefined) {
      return;
    }
    const { width, height } = context.canvas;
    this.#isStale = false;
    context.clearRect(0, 0, width, height);
    const background = this.#restored ?? this.#image;
    if (background !== undefined) {
      context.drawImage(background, 0, 0, width, height);
    }
    const lines = [
      ...this.#lines,
      ...(this.#pointLine === undefined ? [] : [this.#pointLine]),
    ];
    for (const line of lines) {
      this.#stroke(context, line);
    }
  }

  /** Draws `line` with `context`, a line of one point as a dot. */
  #stroke(context: CanvasRenderingContext2D, line: readonly Point[]): void {
    const [first, ...rest] = line;
    if (first === undefined) {
      return;
    }
    context.beginPath();
    if (rest.length === 0) {
      context.arc(first.x, first.y, context.lineWidth / 2, 0, 2 * Math.PI);
      context.fill();
      return;
    }
    context.moveTo(first.x, first.y);
    for (const point of rest) {
      context.lineTo(point.x, point.y);
    }
    context.stroke();
  }

  /** Draws the end of `line`, to which its last point was just added. */
  #strokeEnd(line: readonly Point[]): void {
    const context = this.#strokeContext();
    if (context !== undefined) {
      this.#stroke(context, line.slice(-2));
    }
  }

  /**
   * Records the canvas with its lines, or no file where none is drawn. The
   * canvas is encoded at once, so the response follows the line that
   * changes it before any other event; a browser that does not encode the
   * canvas's type encodes PNG, the type the file then states.
   */
  #record(): void {
    this.#delayed.cancel();
    this.#paint();
    const canvas = this.#canvas;
    if (canvas === null) {
      return;
    }
    if (!this.#isDrawn) {
      this.#recorded = { base: null };
      this.report(this.#recorded);
      return;
    }
    const [, mime = "", data = ""] =
      /^data:([^;,]*)(?:;[^,]*)?,(.*)$/.exec(canvas.toDataURL(this.#type)) ??
      [];
    this.#recorded = { base: { file: { mime, data } } };
    this.report(this.#recorded);
  }

  /** Whether anything is drawn on the canvas, now or before it was shown. */
  get #isDrawn(): boolean {
    return (
      this.#lines.length > 0 ||
      this.#pointLine !== undefined ||
      this.#restored !== undefined
    );
  }

  /** The point of the canvas under the pointer of `event`. */
  #pointOf(event: { clientX: number; clientY: number }): Point | undefined {
    const canvas = this.#canvas;
    const size = this.#size;
    return canvas === null || size === undefined
      ? undefined
      : pointAt(
          event.clientX,
          event.clientY,
          canvas.getBoundingClientRect(),
          size,
        );
  }

  /**
   * Adds `point` to the line of points, starting one where none is; the
   * drawing is recorded once no point follows for a while.
   */
  #addPoint(point: Point): void {
    this.#cleared = undefined;
    this.#pointLine = [...(this.#pointLine ?? []), point];
    this.#strokeEnd(this.#pointLine);
    this.noteChange();
    this.#delayed.delay();
  }

  /** Ends the line of points, which joins the lines drawn, and records it. */
  #endLine(): void {
    if (this.#pointLine !== undefined) {
      this.#lines = [...this.#lines, this.#pointLine];
      this.#pointLine = undefined;
      this.#delayed.flush();
      this.requestUpdate();
    }
  }

  /** Clears the canvas, or brings back what was cleared last. */
  #clear(): void {
    const cleared = this.#cleared;
    if (!this.#mayDraw || (cleared === undefined && !this.#isDrawn)) {
      return;
    }
    this.#cleared =
      cleared === undefined
        ? {
            lines:
              this.#pointLine === undefined
                ? this.#lines
                : [...this.#lines, this.#pointLine],
            restored: this.#restored,
          }
        : undefined;
    this.#lines = cleared?.lines ?? [];
    this.#pointLine = undefined;
    this.#restored = cleared?.restored;
    this.#record();
    this.requestUpdate();
  }

  /**
   * Follows a press of the pointer on the canvas: a drag ends the line of
   * points and draws a line through the points it passes, and a press that
   * does not move adds a point to the line of points; a read-only canvas
   * draws nothing.
   */
  #press(event: PointerEvent): void {
    this.#showsPen = false;
    this.#showsKeys = false;
    this.requestUpdate();
    const start = this.#pointOf(event);
    if (start === undefined || !this.#mayDraw || !startsDrag(event)) {
      return;
    }
    const line: Point[] = [start];
    // A line of one point is no line: a press that does not move adds the
    // point to the line of points, and a cancelled one draws nothing.
    const finish = (isDropped: boolean) => {
      if (line.length === 1) {
        if (isDropped) {
          this.#addPoint(start);
        }
        return;
      }
      this.#delayed.flush();
    };
    followDrag(event, this.renderRoot as ShadowRoot, {
      moved: (at) => {
        const point = this.#pointOf({ clientX: at.x, clientY: at.y });
        const last = line.at(-1);
        if (
          point !== undefined &&
          (point.x !== last?.x || point.y !== last.y)
        ) {
          if (line.length === 1) {
            this.#endLine();
            this.#cleared = undefined;
            this.#lines = [...this.#lines, line];
          }
          line.push(point);
          this.#strokeEnd(line);
          this.#delayed.delay();
        }
      },
      dropped: () => {
        finish(true);
      },
      canceled: () => {
        finish(false);
      },
    });
  }

  /**
   * Whether the candidate may draw: the interaction is not read-only, and the
   * canvas shows its image and the drawing the response holds, if any, which a
   * line drawn before would be recorded without.
   */
  get #mayDraw(): boolean {
    return !this.readOnly && this.#image !== undefined && !this.#isRestoring;
  }

  /** The pen's place: where the candidate moved it, else the centre. */
  get #penPoint(): Point | undefined {
    const size = this.#size;
    return (
      this.#pen ??
      (size === undefined
        ? undefined
        : { x: Math.round(size.width / 2), y: Math.round(size.height / 2) })
    );
  }

  /**
   * Answers the keys of the canvas: the pen's moves, a point, unless the
   * canvas is read-only, and an end.
   */
  #key(event: KeyboardEvent): void {
    const pen = this.#penPoint;
    const size = this.#size;
    if (pen === undefined || size === undefined) {
      return;
    }
    if (!this.#showsPen) {
      this.#showsPen = true;
      this.#showsKeys = true;
      this.requestUpdate();
    }
    if (event.key === " ") {
      event.preventDefault();
      if (this.#mayDraw) {
        this.#addPoint(pen);
      }
      return;
    }
    if (event.key === "Escape") {
      this.#endLine();
      return;
    }
    const moved = movedCursor(pen, event, size);
    if (moved !== undefined) {
      event.preventDefault();
      this.#pen = moved;
      this.requestUpdate();
    }
  }

  protected override updated(): void {
    if (this.#isStale) {
      this.#paint();
    }
  }

  protected override render() {
    const strings = this.locale.strings.drawing;
    const size = this.#size;
    const pen = this.#penPoint;
    const source = imageOf(this.interaction);
    return html` ${this.promptTemplate()}
      ${
        size === undefined
          ? nothing
          : html`<div class="stage" part="stage">
              <canvas
                id="canvas"
                data-drag-equivalent="canvas"
                width=${size.width}
                height=${size.height}
                tabindex="0"
                role="application"
                aria-label=${source === undefined ? "" : textAlternativeOf(source)}
                aria-describedby=${this.hasPrompt ? "prompt keys" : "keys"}
                aria-disabled=${this.#mayDraw ? nothing : "true"}
                @pointerdown=${(event: PointerEvent) => {
                  this.#press(event);
                }}
                @keydown=${(event: KeyboardEvent) => {
                  this.#key(event);
                }}
                @focus=${(event: FocusEvent) => {
                  this.#showsPen = (event.target as Element).matches(
                    ":focus-visible",
                  );
                  this.#showsKeys ||= this.#showsPen;
                  this.requestUpdate();
                }}
                @blur=${() => {
                  this.#showsPen = false;
                  this.#pen = undefined;
                  this.requestUpdate();
                }}
              ></canvas>
              <svg
                class="overlay"
                viewBox=${`0 0 ${String(size.width)} ${String(size.height)}`}
                preserveAspectRatio="none"
              >
                ${
                  this.#showsPen && pen !== undefined
                    ? svg`<g class="pen">${outline({
                        kind: "circle",
                        x: pen.x,
                        y: pen.y,
                        radius: CURSOR_LONG_STEP,
                      })}</g>`
                    : nothing
                }
              </svg>
            </div>`
      }
      ${keysTemplate(strings.keys, this.locale.language, this.#showsKeys && !this.readOnly)}
      <div class="controls" lang=${this.locale.language}>
        <button
          class="provatia-button"
          aria-disabled=${
            this.readOnly || this.#pointLine === undefined ? "true" : nothing
          }
          @click=${() => {
            this.#endLine();
          }}
        >
          ${strings.endLine}
        </button>
        <button
          class="provatia-button"
          aria-disabled=${
            this.#mayDraw && (this.#isDrawn || this.#cleared !== undefined)
              ? nothing
              : "true"
          }
          @click=${() => {
            this.#clear();
          }}
        >
          ${this.#cleared === undefined ? strings.clear : strings.restore}
        </button>
      </div>
      ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-drawing-interaction",
  ProvatiaDrawingInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-drawing-interaction": ProvatiaDrawingInteraction;
  }
}
