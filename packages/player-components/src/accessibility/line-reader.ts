/** The namespace of SVG, of the overlays that draw the band. */
const SVG_NAMESPACE = "http://www.w3.org/2000/svg";

/**
 * The parts of each overlay and of the band it draws: one multiplies the
 * colours beneath it, which marks a line of dark text on a light
 * background, and the other screens them, which marks a line of light text
 * on a dark one. The theme gives the band of each that its variant does
 * not use the colour that changes nothing, white or black.
 */
const BANDS = [
  { overlay: "line-reader-overlay", band: "line-reader" },
  { overlay: "line-reader-screen-overlay", band: "line-reader-screen" },
] as const;

/** A box of the page, in CSS pixels of the viewport. */
interface Box {
  readonly top: number;
  readonly height: number;
}

/**
 * The boxes of the lines of the text that `node` shows, with the text in its
 * shadow root and in what its slots hold.
 */
function* linesIn(node: Node): Generator<DOMRect> {
  if (node instanceof Text) {
    const range = document.createRange();
    range.selectNodeContents(node);
    yield* range.getClientRects();
    return;
  }
  const shown =
    node instanceof HTMLSlotElement
      ? node.assignedNodes({ flatten: true })
      : ((node instanceof Element ? node.shadowRoot : null) ?? node).childNodes;
  for (const child of shown) {
    yield* linesIn(child);
  }
}

/**
 * The box that the band marks at the vertical position `y` over `target`: the
 * line of its text nearest to `y`, as a line's box is lower than the line, or
 * the whole of an element that shows no text of its content, as an image or a
 * list of options. None where the text is further away than the line is high,
 * as between two paragraphs far apart.
 */
function lineAt(target: Element, y: number): Box | undefined {
  let nearest: Box | undefined;
  let least = Infinity;
  let showsText = false;
  for (const line of linesIn(target)) {
    showsText = true;
    const distance = Math.max(line.top - y, y - line.bottom, 0);
    if (distance < least && distance <= line.height) {
      nearest = line;
      least = distance;
    }
  }
  return showsText ? nearest : target.getBoundingClientRect();
}

/**
 * The line reader of an item renderer: a band across the item renderer,
 * of the semantic colours `line-reader` and `line-reader-screen`, over the
 * line under the candidate's pointer or focus, which follows them as they
 * move. Each band is an SVG rectangle of the part `line-reader` or
 * `line-reader-screen`, in an overlay of the part `line-reader-overlay` or
 * `line-reader-screen-overlay` that takes no pointer events and is hidden
 * from assistive technology.
 */
export class LineReader {
  readonly #host: HTMLElement;
  readonly #overlays: readonly SVGSVGElement[];
  readonly #bands: readonly SVGRectElement[];
  /** Aborted by {@link LineReader.stop}, which removes the listeners. */
  readonly #stopping = new AbortController();

  /**
   * A line reader over `host`, whose bands `root`, the host's shadow root,
   * holds, following the pointer and the focus within the host.
   */
  constructor(host: HTMLElement, root: ShadowRoot) {
    this.#host = host;
    const drawn = BANDS.map((parts) => {
      const overlay = document.createElementNS(SVG_NAMESPACE, "svg");
      overlay.setAttribute("part", parts.overlay);
      overlay.setAttribute("aria-hidden", "true");
      overlay.setAttribute("preserveAspectRatio", "none");
      const band = document.createElementNS(SVG_NAMESPACE, "rect");
      band.setAttribute("part", parts.band);
      band.setAttribute("x", "0");
      band.setAttribute("width", "100%");
      band.setAttribute("height", "0");
      overlay.append(band);
      return { overlay, band };
    });
    this.#overlays = drawn.map(({ overlay }) => overlay);
    this.#bands = drawn.map(({ band }) => band);
    root.append(...this.#overlays);
    const { signal } = this.#stopping;
    for (const type of ["pointermove", "pointerdown"] as const) {
      host.addEventListener(
        type,
        (event) => {
          const [target] = event.composedPath();
          // A browser moves the pointer by nothing as the page changes
          // under it, which leaves the line the candidate reads.
          const isMoved =
            event.type === "pointerdown" ||
            event.movementX !== 0 ||
            event.movementY !== 0;
          if (isMoved && target instanceof Element) {
            this.#follow(target, event.clientY);
          }
        },
        { signal },
      );
    }
    // A move of the focus within a component's shadow root reaches the
    // host as no focus event, so the focus is looked for after each key too.
    for (const type of ["focusin", "keyup"] as const) {
      host.addEventListener(
        type,
        () => {
          let focused = root.activeElement;
          while (focused?.shadowRoot?.activeElement != null) {
            focused = focused.shadowRoot.activeElement;
          }
          if (focused !== null) {
            this.#follow(focused);
          }
        },
        { signal },
      );
    }
  }

  /** Removes the bands and stops following the pointer and the focus. */
  stop(): void {
    this.#stopping.abort();
    for (const overlay of this.#overlays) {
      overlay.remove();
    }
  }

  /**
   * Moves the bands over the line of `target` at the pointer's vertical
   * position `y`, or, without one, as for the focus, over `target`'s box. They
   * stay where the pointer is over no line.
   */
  #follow(target: Element, y?: number): void {
    const line =
      y === undefined ? target.getBoundingClientRect() : lineAt(target, y);
    if (line === undefined) {
      return;
    }
    const host = this.#host.getBoundingClientRect();
    for (const overlay of this.#overlays) {
      overlay.setAttribute(
        "viewBox",
        `0 0 ${String(host.width)} ${String(host.height)}`,
      );
    }
    for (const band of this.#bands) {
      band.setAttribute("y", String(line.top - host.top));
      band.setAttribute("height", String(line.height));
    }
  }
}
