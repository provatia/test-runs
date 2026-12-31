import { asError } from "@provatia/attempt-controller";
import type { QtiValue } from "@provatia/kernel-client";
import { NOTICE } from "@provatia/tokens/parts/notice";
import { css, html, nothing, type PropertyValues } from "lit";

import { loadedUrl } from "../content/html-subset.js";
import { PICTURE } from "../content/picture-styles.js";
import { responseOf, valuesOf } from "../content/response-values.js";
import { UnloadableImageError } from "../errors.js";
import { RenderingFailedEvent } from "../events.js";
import { activates } from "./activation.js";
import { DelayedReport } from "./delayed-report.js";
import { followDrag, startsDrag } from "./dragging.js";
import {
  GRAPHIC_STYLES,
  imageOf,
  type ImageSize,
  imageSize,
  type Point,
  pointAt,
} from "./graphic.js";
import { heldBytes, type HeldFile } from "./held-file.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { CURSOR_STYLES, KeyboardCursor } from "./keyboard-cursor.js";
import { textNameOf } from "./text-alternative.js";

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
 * The drawing interaction: the candidate draws lines on an image, its canvas,
 * and the response is the canvas with the lines, a file in the format of the
 * canvas's image, or in PNG where the browser does not write that format
 * (INT-035). A line is drawn by dragging with a mouse, a pen, or a touch;
 * without dragging, each tap, or each press of the space bar or Enter at the
 * {@link KeyboardCursor}, adds a point to a line of straight segments, which
 * the control that ends the line, or Escape, ends. Another control takes back
 * the last line, as one drawn by a finger that meant to scroll. A drawing the
 * response recorded before, as when an attempt resumes, is shown on the canvas,
 * and further lines are drawn over it; a `RetrieveFileEvent` asks the host for
 * its bytes, and the interaction says meanwhile that the drawing is loading, or
 * that it could not be loaded. The canvas is drawn from the
 * image's URL, an SVG `object` included, which a canvas draws without running
 * its scripts; an image that cannot be loaded, the canvas or a recorded
 * drawing, is reported with a `RenderingFailedEvent` carrying an
 * `UnloadableImageError`, and only the latest image asked for is drawn. The
 * canvas takes no line until its image and the recorded drawing show.
 */
class ProvatiaDrawingInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    NOTICE,
    GRAPHIC_STYLES,
    CURSOR_STYLES,
    PICTURE,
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
        /* The cursor is drawn above the canvas, which takes the pointer. */
        pointer-events: none;
      }
      .controls {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-small);
        margin-block-start: var(--provatia-semantic-space-gap-small);
      }
      .provatia-notice {
        margin-block-end: var(--provatia-semantic-space-gap-small);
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
  readonly #cursor: KeyboardCursor = new KeyboardCursor(this);
  /**
   * The drawing a response recorded before the component showed it, as
   * when an attempt resumes, which the canvas shows in place of its image.
   */
  #restored: ImageBitmap | undefined;
  /** The image of the canvas last asked for, while it loads. */
  #loadingImage: HTMLImageElement | undefined;
  /** Why the canvas does not show the drawing the response holds, if so. */
  #missing: "loading" | "unloaded" | undefined;
  /** The response whose drawing the canvas shows, or is to show. */
  #shown: QtiValue | undefined;
  /** Counts the drawings asked for, of which the latest alone is shown. */
  #restorations = 0;
  /**
   * Whether the canvas lacks something drawn other than a line that goes
   * on, such as an image just loaded, so that the next update draws all.
   */
  #isStale = true;
  readonly #delayed = new DelayedReport(this, () => this.#record());

  /** Records the points added since the drawing was last recorded, if any. */
  readResponse(): Promise<void> {
    this.#delayed.flush();
    return Promise.resolve();
  }

  /** Asks again for the image and the drawing that failed to load. */
  loadImageAgain(): void {
    const image = this.#loadingImage;
    if (image?.complete && image.naturalWidth === 0) {
      const { src } = image;
      image.src = src;
    }
    if (this.#missing === "unloaded") {
      void this.#restore();
    }
  }

  /**
   * Records `value`, no drawing or the one that the control beneath brings
   * back, in the place of a line that waits for its report.
   */
  override respond(value: QtiValue): void {
    this.#delayed.cancel();
    if (this.#missing === "unloaded") {
      // The way to ask for the drawing again goes with it.
      this.focusAfterUpdate("canvas");
    }
    super.respond(value);
  }

  protected override renderContent(): void {
    const source = imageOf(this.interaction);
    const shown =
      source === undefined ? undefined : this.context.renderElement(source);
    const holder = document.createElement("div");
    if (shown !== undefined) {
      holder.append(shown);
    }
    const url = holder.querySelector("img")?.src ?? this.#objectUrl(source);
    this.#loadingImage = url === undefined ? undefined : this.#load(url);
    this.replaceChildren(...this.promptContent());
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    // A line that waits for its report is newer than the response given.
    if (
      changed.has("interaction") ||
      (changed.has("response") && !this.#delayed.isPending)
    ) {
      const isShown = !changed.has("interaction") && this.#isShown();
      this.#shown = this.response;
      if (!isShown) {
        void this.#restore();
      }
    }
    // The supports give the canvas its zoom, by which the lines are measured.
    this.#isStale ||= changed.has("supports");
  }

  /**
   * Whether the canvas shows the response already, or is to show it: the one
   * the component last recorded, or one of the same file, by its bytes or by
   * its identifier.
   */
  #isShown(): boolean {
    const [file] = valuesOf(this.response, "file") as HeldFile[];
    const [shown] = valuesOf(this.#shown, "file") as HeldFile[];
    return (
      this.response === this.#shown ||
      (file?.data !== undefined && file.data === shown?.data) ||
      (file?.id !== undefined && file.id === shown?.id)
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
   * Loads the image of the canvas at `url`, requested without credentials in
   * CORS mode so that the canvas stays readable, and draws it once loaded; one
   * that cannot be loaded is reported with a `RenderingFailedEvent`. An image
   * asked for before the latest is drawn by no one. Returns the image.
   */
  #load(url: string): HTMLImageElement {
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.addEventListener("load", () => {
      if (image === this.#loadingImage) {
        this.#naturalSize = {
          width: image.naturalWidth,
          height: image.naturalHeight,
        };
        this.#image = image;
        this.#isStale = true;
        this.requestUpdate();
      }
    });
    image.addEventListener("error", () => {
      if (image === this.#loadingImage) {
        this.#reportUnloadable(`the canvas ${url} cannot be loaded`);
      }
    });
    image.src = url;
    return image;
  }

  #reportUnloadable(message: string, options?: ErrorOptions): void {
    this.dispatchEvent(
      new RenderingFailedEvent(new UnloadableImageError(message, options)),
    );
  }

  /**
   * Shows on the canvas the drawing the response holds, if any, in the place of
   * what was drawn there, once its bytes are there; a drawing asked for before
   * the latest is drawn by no one. The bytes are decoded without a URL of their
   * own, which the content security policy of the page might refuse.
   */
  async #restore(): Promise<void> {
    this.#restorations += 1;
    const restoration = this.#restorations;
    const isDrawn = valuesOf(this.#shown, "file").length > 0;
    this.#isStale = true;
    this.#lines = [];
    this.#pointLine = undefined;
    this.#restored = undefined;
    this.#missing = isDrawn ? "loading" : undefined;
    this.requestUpdate();
    if (!isDrawn) {
      return;
    }
    const drawing = await heldBytes(this, this.#shown)
      .then((bytes) => createImageBitmap(bytes))
      .catch(asError);
    if (restoration !== this.#restorations) {
      return;
    }
    if (drawing instanceof Error) {
      this.#missing = "unloaded";
      this.#reportUnloadable("the drawing the response holds cannot be shown", {
        cause: drawing,
      });
    } else {
      this.#missing = undefined;
      this.#restored = drawing;
      this.#isStale = true;
    }
    this.requestUpdate();
  }

  /** Asks again for the drawing, as the candidate asks for it. */
  #tryAgain(): void {
    void this.#restore();
    this.focusAfterUpdate("canvas");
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
   * The context of the canvas, with the stroke of a line, dark in every
   * variant as the picture under it is light, once the canvas is shown.
   */
  #strokeContext(): CanvasRenderingContext2D | undefined {
    const context = this.#canvas?.getContext("2d");
    if (context === null || context === undefined) {
      return undefined;
    }
    const { width } = context.canvas.getBoundingClientRect();
    const style = getComputedStyle(this);
    context.strokeStyle = style
      .getPropertyValue("--provatia-semantic-color-text-on-picture")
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
   * Records the canvas with its lines. It is encoded at once, so the response
   * follows the line that changes it before any other event.
   */
  #record(): void {
    this.#shown = this.#encoded();
    this.report(this.#shown);
  }

  /**
   * The canvas with its lines, as a file in its image's type, or in PNG where
   * the browser does not encode that.
   */
  #encoded(): QtiValue {
    this.#paint();
    const url = this.#canvas?.toDataURL(this.#type) ?? "";
    const [, mime = "", data = ""] =
      /^data:([^;,]*)(?:;[^,]*)?,(.*)$/.exec(url) ?? [];
    return { base: { file: { mime, data } } };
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

  /** Whether a line was drawn since the canvas showed the drawing held. */
  get #hasLine(): boolean {
    return this.#pointLine !== undefined || this.#lines.length > 0;
  }

  /**
   * Takes back the line drawn last, and records the canvas without it, or no
   * drawing where nothing is left of one.
   */
  #takeBackLine(): void {
    if (!this.#mayDraw || !this.#hasLine) {
      return;
    }
    if (this.#pointLine === undefined) {
      this.#lines = this.#lines.slice(0, -1);
    } else {
      this.#pointLine = undefined;
    }
    if (this.#lines.length > 0 || this.#restored !== undefined) {
      this.#delayed.cancel();
      this.#record();
    } else {
      this.respond(responseOf([], "file", "single"));
    }
    this.tell(({ strings }) => strings.drawing.takenBack);
  }

  /**
   * Follows a press of the pointer on the canvas: a drag ends the line of
   * points and draws a line through the points it passes, and a press that
   * does not move adds a point to the line of points; a read-only canvas
   * draws nothing, nor the rest of a line begun before.
   */
  #press(event: PointerEvent): void {
    this.#cursor.press();
    const start = this.#pointOf(event);
    if (start === undefined || !this.#mayDraw || !startsDrag(event)) {
      return;
    }
    const line: Point[] = [start];
    // A line of one point is no line: a press that does not move adds the
    // point to the line of points, and a cancelled one draws nothing.
    const finish = (isDropped: boolean) => {
      if (line.length === 1) {
        if (isDropped && this.#mayDraw) {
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
          this.#mayDraw &&
          point !== undefined &&
          (point.x !== last?.x || point.y !== last.y)
        ) {
          // The first point, or the first after another drawing was given.
          if (!this.#lines.includes(line)) {
            this.#endLine();
            this.noteChange();
            this.#lines = [...this.#lines, line];
          }
          line.push(point);
          this.#strokeEnd(line);
          this.#delayed.delay();
        }
      },
      dropped: () => finish(true),
      canceled: () => finish(false),
    });
  }

  /**
   * Whether the candidate may draw: the interaction is not read-only, and the
   * canvas shows its image and the drawing the response holds, if any, which a
   * line drawn before would be recorded without.
   */
  get #mayDraw(): boolean {
    return (
      !this.readOnly && this.#image !== undefined && this.#missing === undefined
    );
  }

  /** Whether the host was asked for the drawing, which is still to come. */
  get #isAwaited(): boolean {
    const [file] = valuesOf(this.#shown, "file") as HeldFile[];
    return this.#missing === "loading" && file?.data === undefined;
  }

  /** Answers a key of the canvas, of `size`: a point of a line, and its end. */
  #key(event: KeyboardEvent, size: ImageSize): void {
    this.#cursor.key(event, size);
    if (event.key === "Escape") {
      this.#endLine();
    } else if (activates(event) && this.#mayDraw) {
      this.#addPoint(this.#cursor.at(size));
    }
  }

  protected override updated(): void {
    if (this.#isStale) {
      this.#paint();
    }
  }

  protected override render() {
    const { drawing: strings, item } = this.locale.strings;
    const size = this.#size;
    const source = imageOf(this.interaction);
    return html` ${this.promptTemplate()}
      ${
        this.#missing === "unloaded"
          ? html`<div
              class="provatia-notice"
              data-tone="error"
              role="alert"
              lang=${this.locale.language}
            >
              <bdi>${item.unloaded}</bdi>
              <button class="provatia-button" @click=${() => this.#tryAgain()}>
                ${item.retry}
              </button>
            </div>`
          : nothing
      }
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
                aria-label=${source === undefined ? "" : textNameOf(source, this)}
                aria-describedby=${this.hasPrompt ? "prompt keys" : "keys"}
                aria-disabled=${this.#mayDraw ? nothing : "true"}
                @pointerdown=${(event: PointerEvent) => this.#press(event)}
                @keydown=${(event: KeyboardEvent) => this.#key(event, size)}
                @focus=${this.#cursor.focus}
                @blur=${this.#cursor.blur}
              ></canvas>
              <svg
                class="overlay"
                viewBox=${`0 0 ${String(size.width)} ${String(size.height)}`}
                preserveAspectRatio="none"
              >
                ${this.#cursor.template(size)}
              </svg>
            </div>`
      }
      ${this.#cursor.keysTemplate(strings.keys)}
      <div class="controls" lang=${this.locale.language}>
        <button
          class="provatia-button"
          aria-disabled=${
            this.readOnly || this.#pointLine === undefined ? "true" : nothing
          }
          @click=${() => this.#endLine()}
        >
          ${strings.endLine}
        </button>
        <button
          class="provatia-button take-back"
          aria-disabled=${this.#mayDraw && this.#hasLine ? nothing : "true"}
          @click=${() => this.#takeBackLine()}
        >
          ${strings.takeBack}
        </button>
        <bdi role="status">
          ${this.#isAwaited ? strings.loading : nothing}
        </bdi>
      </div>
      ${
        // One still to come could not be brought back.
        this.#isAwaited
          ? nothing
          : this.clearTemplate(() =>
              this.#missing === undefined ? this.#encoded() : undefined,
            )
      }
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
