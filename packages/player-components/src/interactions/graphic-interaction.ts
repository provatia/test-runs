import { css, html, nothing, type SVGTemplateResult } from "lit";

import { UnloadableImageError } from "../errors.js";
import { RenderingFailedEvent } from "../events.js";
import { slottedCards } from "./exposed-choice.js";
import { renderedImage } from "./declared-shape.js";
import {
  GRAPHIC_STYLES,
  imageOf,
  imageSize,
  type ImageSize,
  pictureBox,
  type Point,
  pointAt,
} from "./graphic.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { slotted } from "./slotted.js";

/**
 * What the components of the graphic interactions share: the prompt and
 * the image, rendered as children of the component that its slots show,
 * the image's coordinate space, from the size it declares and the size of
 * its file once loaded (INT-061), and the stage that draws an overlay in
 * that space above the image.
 */
export abstract class GraphicInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    GRAPHIC_STYLES,
    css`
      :host {
        display: block;
      }
      .hotspot {
        cursor: pointer;
      }
      .hotspot[aria-checked="true"] .halo,
      .hotspot[aria-pressed="true"] .halo {
        stroke-width: var(--provatia-semantic-size-halo-selected);
      }
      .hotspot:is([aria-checked="true"], [aria-pressed="true"]) .focus-halo {
        stroke-width: calc(
          var(--provatia-semantic-size-halo-selected) + 4 *
            var(--provatia-semantic-size-focus-width)
        );
      }
      .hotspot:is([aria-checked="true"], [aria-pressed="true"]) .focus-line {
        stroke-width: calc(
          var(--provatia-semantic-size-halo-selected) + 2 *
            var(--provatia-semantic-size-focus-width)
        );
      }
      .hotspot[aria-checked="true"] .line,
      .hotspot[aria-pressed="true"] .line {
        stroke: var(--provatia-semantic-color-selected-border);
        stroke-width: calc(2 * var(--provatia-semantic-size-border-selected));
      }
      .hotspot:is([data-refused], [role="button"][aria-disabled="true"]) {
        cursor: not-allowed;
      }
      /* An unavailable hotspot is drawn with a dashed line, which tells it
         apart where no cursor shows, as on a touch screen. */
      .hotspot:is([data-refused], [role="button"][aria-disabled="true"]) .line {
        stroke-dasharray: var(--provatia-semantic-size-border-selected)
          var(--provatia-semantic-size-halo-default);
      }
    `,
  ];

  /** The image's QTI element. */
  protected image: Element | undefined;
  /** The size of the image's file, once loaded. */
  #naturalSize: ImageSize | undefined;
  /** Whether the item renderer shows the image by an `img` that can load. */
  #isShown = false;
  /** Draws the overlay anew as the image or the stage changes its size. */
  readonly #resizes = new ResizeObserver(() => this.requestUpdate());
  /** Ends what the component hears of the page around it. */
  #presence = new AbortController();

  override connectedCallback(): void {
    super.connectedCallback();
    this.#presence = new AbortController();
    // A stylesheet that loads after the image may draw it elsewhere in its box,
    // whose size stays.
    this.getRootNode().addEventListener("load", () => this.requestUpdate(), {
      capture: true,
      signal: this.#presence.signal,
    });
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#presence.abort();
  }

  /**
   * The coordinate space of the image, once known, and only while an `img`
   * shows it, since an overlay drawn over anything else, as the alternative
   * text of one that did not load, marks nothing.
   */
  protected get size(): ImageSize | undefined {
    return this.image === undefined || !this.#isShown
      ? undefined
      : imageSize(this.image, this.#naturalSize);
  }

  /** Renders the prompt, the image, and what `content` adds. */
  protected override renderContent(): void {
    this.image = this.stageImage();
    const image =
      this.image === undefined
        ? undefined
        : renderedImage(this.image, this.context);
    const slot = slotted(
      "div",
      "image",
      image ?? document.createDocumentFragment(),
    );
    const shown = slot.querySelector("img");
    this.#isShown = shown !== null;
    if (shown !== null) {
      this.#resizes.observe(shown);
      this.measure(shown, (size) => {
        this.#naturalSize = size;
        this.#isShown = true;
      });
      shown.addEventListener("error", () => {
        this.#isShown = false;
        this.requestUpdate();
      });
    } else if (this.image !== undefined) {
      // An object the item renderer shows by its fallback content, as an
      // SVG image is, leaves no image to answer on.
      this.dispatchEvent(
        new RenderingFailedEvent(
          new UnloadableImageError(
            `the image of the ${this.interaction.localName} is shown by its fallback content`,
          ),
        ),
      );
    }
    this.replaceChildren(
      ...this.promptContent(),
      slot,
      ...this.content(),
      ...this.#hotspotCards(),
    );
    const role = this.groupRole();
    if (role !== undefined) {
      this.groupHost(role);
    }
  }

  /**
   * Gives `measured` the size of the file `image` shows each time one loads,
   * and updates the component. An image that fails to load, or whose load is
   * aborted, is reported with a `RenderingFailedEvent` of an
   * `UnloadableImageError`, since the component cannot draw the overlay of an
   * image whose size it does not know.
   */
  protected measure(
    image: HTMLImageElement,
    measured: (size: ImageSize) => void,
  ): void {
    image.addEventListener("load", () => {
      measured({ width: image.naturalWidth, height: image.naturalHeight });
      this.requestUpdate();
    });
    const failed = () => {
      this.dispatchEvent(
        new RenderingFailedEvent(
          new UnloadableImageError(`the image ${image.src} cannot be loaded`),
        ),
      );
    };
    image.addEventListener("error", failed);
    image.addEventListener("abort", failed);
  }

  /**
   * The role of a group the component gives its host, for an interaction
   * whose hotspots are controls of their own; none by default.
   */
  protected groupRole(): "group" | "radiogroup" | undefined {
    return undefined;
  }

  /**
   * The QTI element of the image the interaction is drawn over: the image
   * child of the interaction.
   */
  protected stageImage(): Element | undefined {
    return imageOf(this.interaction);
  }

  /** The children of the interaction named `name`, its hotspots, in order. */
  protected hotspotsOf(name: string): Element[] {
    return [...this.interaction.children].filter(
      (child) => child.localName === name,
    );
  }

  /** The name of `hotspot`: its `hotspot-label`, or else its identifier. */
  protected hotspotName(hotspot: Element): string {
    return (
      hotspot.getAttribute("hotspot-label") ??
      hotspot.getAttribute("identifier") ??
      ""
    );
  }

  /** The further children a component renders, which its slots show. */
  protected content(): Node[] {
    return [];
  }

  /**
   * The element of each hotspot that refers to a catalog, in which the item
   * renderer presents its cards, named as the hotspot is.
   */
  #hotspotCards(): HTMLElement[] {
    // An interaction holds hotspots of one of the two kinds.
    return [
      ...this.hotspotsOf("qti-hotspot-choice"),
      ...this.hotspotsOf("qti-associable-hotspot"),
    ].flatMap((hotspot) =>
      slottedCards("div", hotspot, this.hotspotName(hotspot)),
    );
  }

  protected override firstUpdated(): void {
    const stage = this.renderRoot.querySelector(".stage");
    if (stage !== null) {
      this.#resizes.observe(stage);
    }
  }

  /** The `img` that shows the image, if one does. */
  get #shown(): HTMLImageElement | null {
    return this.querySelector('[slot="image"] img');
  }

  /** The box in the viewport that the image is drawn in, once it is shown. */
  protected imageBox(): DOMRect | undefined {
    const box = this.#shown === null ? undefined : pictureBox(this.#shown);
    return box?.width ? box : undefined;
  }

  /** Whether a stylesheet has the image go past its box, which cuts it off. */
  get #isCut(): boolean {
    return (
      this.#shown !== null &&
      ["cover", "none"].includes(getComputedStyle(this.#shown).objectFit)
    );
  }

  /**
   * The point of the image the pointer at `event` marks on the overlay, in
   * the image's coordinate space.
   */
  protected pointOf(event: {
    clientX: number;
    clientY: number;
  }): Point | undefined {
    const box = this.imageBox();
    const size = this.size;
    return box === undefined || size === undefined
      ? undefined
      : pointAt(event.clientX, event.clientY, box, size);
  }

  /**
   * The `viewBox` of the overlay, which covers the stage, for an image of
   * `size`: it lays the image's coordinates over the image, which a margin or
   * a width of the content's stylesheet may set apart from the stage.
   */
  #viewOf({ width, height }: ImageSize): string {
    const box = this.imageBox();
    const stage = this.renderRoot
      .querySelector(".stage")
      ?.getBoundingClientRect();
    return (
      box === undefined || stage === undefined
        ? [0, 0, width, height]
        : [
            ((stage.left - box.left) / box.width) * width,
            ((stage.top - box.top) / box.height) * height,
            (stage.width / box.width) * width,
            (stage.height / box.height) * height,
          ]
    ).join(" ");
  }

  /**
   * The stage: the image, and above it `overlay`, drawn in the image's
   * coordinate space once that space is known; and after it the catalog
   * cards of the hotspots. Where the whole image is one control, as `isControl`
   * says, the stage wears the ring of its focus, since no element of SVG shows
   * the band beneath that ring.
   */
  protected stageTemplate(overlay: SVGTemplateResult, isControl = false) {
    const size = this.size;
    return html`<div
        class=${isControl ? "stage provatia-frame" : "stage"}
        part="stage"
      >
        <slot name="image"></slot>
        ${
          size === undefined
            ? nothing
            : html`<svg
                class="overlay"
                viewBox=${this.#viewOf(size)}
                ?data-cut=${this.#isCut}
                preserveAspectRatio="none"
              >
                ${overlay}
              </svg>`
        }
      </div>
      <slot name="cards"></slot>`;
  }
}
