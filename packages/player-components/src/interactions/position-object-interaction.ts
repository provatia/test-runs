import { PICK } from "@provatia/tokens/parts/pick";
import {
  css,
  html,
  type PropertyValues,
  svg,
  type SVGTemplateResult,
} from "lit";

import { ResponseChangedEvent } from "../events.js";
import { followDrag, startsDrag } from "./dragging.js";
import {
  imageOf,
  imageSize,
  type ImageSize,
  type Point,
  pointAt,
} from "./graphic.js";
import { PointInteraction } from "./point-interaction.js";
import { slotted } from "./slotted.js";

/**
 * The position object interaction: the candidate places its object, an image,
 * on the image of its stage, once, or, bound to a response of multiple
 * cardinality, up to `max-choices` times. The object is dragged from beside the
 * stage onto it; without dragging, the candidate taps the stage where the
 * object goes, or moves the cursor with the arrow keys and presses Enter. The
 * point recorded is that of the stage's image under the object's
 * `center-point`, by default its centre, in the coordinates of the stage's
 * image (INT-061). Each interaction of a stage shows the stage's image with its
 * own object over it, and the objects the other interactions of the stage
 * placed beneath its own, which take no pointer.
 */
class ProvatiaPositionObjectInteraction extends PointInteraction {
  static override styles = [
    ...PointInteraction.styles,
    PICK,
    css`
      .tray {
        margin-block-start: var(--provatia-semantic-space-gap-small);
      }
      .object {
        display: inline-flex;
        /* The object takes a touch as a drag, not as a scroll of the page. */
        touch-action: none;
      }
      .placed {
        pointer-events: none;
      }
    `,
  ];

  protected readonly defaultMaxChoices = 1;

  /** The rendered image of the object, once rendered. */
  #object: HTMLImageElement | undefined;
  /** The size of the object's file, once loaded. */
  #naturalSize: ImageSize | undefined;
  /** The element of the stage, whose interactions' responses it shows. */
  #stage: Element | undefined;
  /**
   * The point of the stage under the anchor of the object being dragged,
   * where it is drawn until the drop, or `undefined` while no drag is on.
   */
  #dragged: Point | undefined;

  override connectedCallback(): void {
    super.connectedCallback();
    this.#stage = this.parentElement ?? undefined;
    this.#stage?.addEventListener(
      ResponseChangedEvent.type,
      this.#placedElsewhere,
    );
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#stage?.removeEventListener(
      ResponseChangedEvent.type,
      this.#placedElsewhere,
    );
    this.#stage = undefined;
  }

  /** Shows again the objects another interaction of the stage placed. */
  readonly #placedElsewhere = (event: Event) => {
    if (event.target !== this) {
      this.requestUpdate();
    }
  };

  /** The image of the stage the interaction belongs to. */
  protected override stageImage(): Element | undefined {
    const stage = this.interaction.parentElement;
    return stage?.localName === "qti-position-object-stage"
      ? imageOf(stage)
      : undefined;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      this.#naturalSize = undefined;
    }
    super.willUpdate(changed);
  }

  /** Renders the object's image, which the slot of the object shows. */
  protected override content(): Node[] {
    const image = imageOf(this.interaction);
    const object = slotted(
      "span",
      "object",
      (image === undefined ? undefined : this.context.renderElement(image)) ??
        document.createDocumentFragment(),
    );
    this.#object = object.querySelector("img") ?? undefined;
    if (this.#object !== undefined) {
      this.measure(this.#object, (size) => {
        this.#naturalSize = size;
      });
    }
    return [object];
  }

  /** The size of the object in the stage's coordinates, once known. */
  get #objectSize(): ImageSize | undefined {
    const image = imageOf(this.interaction);
    return image === undefined
      ? undefined
      : imageSize(image, this.#naturalSize);
  }

  /**
   * The point of the object that lies on the point recorded: its
   * `center-point`, or its centre.
   */
  #anchorOf(size: ImageSize): Point {
    const [x, y] = (this.interaction.getAttribute("center-point") ?? "")
      .trim()
      .split(/\s+/)
      .map(Number);
    return x !== undefined && y !== undefined && !Number.isNaN(x + y)
      ? { x, y }
      : { x: size.width / 2, y: size.height / 2 };
  }

  /**
   * The object drawn at each of `points`, or nothing before it is known;
   * `dragged` adds it at the point of a drag under way.
   */
  #objects(points: readonly Point[], dragged?: Point): SVGTemplateResult {
    const size = this.#objectSize;
    const object = this.#object;
    if (size === undefined || object === undefined) {
      return svg``;
    }
    const anchor = this.#anchorOf(size);
    return svg`${[...points, ...(dragged === undefined ? [] : [dragged])].map(
      (point) => svg`<image
        class="placed"
        role="img"
        aria-label=${object.alt}
        href=${object.src}
        x=${point.x - anchor.x}
        y=${point.y - anchor.y}
        width=${size.width}
        height=${size.height}
      ></image>`,
    )}`;
  }

  /**
   * The objects of the other interactions of the stage, at the points they
   * placed them, beneath the objects of this one.
   */
  protected override marks(points: readonly Point[]): SVGTemplateResult {
    const others = [...(this.#stage?.children ?? [])].filter(
      (sibling): sibling is ProvatiaPositionObjectInteraction =>
        sibling instanceof ProvatiaPositionObjectInteraction &&
        sibling !== this,
    );
    return svg`${others.map((other) => other.#objects(other.points))}${this.#objects(points, this.#dragged)}`;
  }

  /**
   * Starts dragging the object, to be dropped on the stage, unless the
   * interaction is read-only. The object follows the pointer over the
   * stage, held where it was grabbed, and the point recorded at the drop
   * is that of the stage under its anchor.
   */
  #drag(event: PointerEvent): void {
    const object = this.#object;
    const size = this.#objectSize;
    if (
      this.readOnly ||
      object === undefined ||
      size === undefined ||
      !startsDrag(event)
    ) {
      return;
    }
    const box = object.getBoundingClientRect();
    const anchor = this.#anchorOf(size);
    // From the point of the object grabbed to its anchor, in the units of
    // the object, which the stage draws it in.
    const offset = {
      x: anchor.x - ((event.clientX - box.left) * size.width) / box.width,
      y: anchor.y - ((event.clientY - box.top) * size.height) / box.height,
    };
    const anchorAt = (at: { x: number; y: number }) => {
      const overlay = this.renderRoot.querySelector(".overlay");
      const stage = this.size;
      if (overlay === null || stage === undefined) {
        return undefined;
      }
      const shown = overlay.getBoundingClientRect();
      const point = pointAt(
        at.x + (offset.x * shown.width) / stage.width,
        at.y + (offset.y * shown.height) / stage.height,
        shown,
        stage,
      );
      return point.x >= 0 &&
        point.y >= 0 &&
        point.x <= stage.width &&
        point.y <= stage.height
        ? point
        : undefined;
    };
    followDrag(event, this.renderRoot as ShadowRoot, {
      moved: (at) => {
        this.#dragged = anchorAt(at);
        this.requestUpdate();
      },
      dropped: (at) => {
        const point = anchorAt(at);
        this.#dragged = undefined;
        this.requestUpdate();
        if (point !== undefined) {
          this.place(point);
        }
      },
      canceled: () => {
        this.#dragged = undefined;
        this.requestUpdate();
      },
    });
  }

  /**
   * The object beside the stage, which the pointer drags onto it; the
   * keyboard places it with the stage's cursor, so it takes no focus.
   */
  protected override tray() {
    return html`<div class="tray">
      <div
        class="provatia-pick object"
        data-drag-equivalent="surface"
        @pointerdown=${(event: PointerEvent) => {
          this.#drag(event);
        }}
        @dragstart=${(event: DragEvent) => {
          // The object is dragged by the pointer, not by the browser.
          event.preventDefault();
        }}
      >
        <slot name="object"></slot>
      </div>
    </div>`;
  }
}

customElements.define(
  "provatia-position-object-interaction",
  ProvatiaPositionObjectInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-position-object-interaction": ProvatiaPositionObjectInteraction;
  }
}
