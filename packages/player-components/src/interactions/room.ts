import type { LitElement, ReactiveController } from "lit";

/**
 * How much wider than its room, in CSS pixels, what is laid out side by side
 * may be and still have room: a browser rounds the two widths, and may round
 * them apart.
 */
const MIN_LACK_PIXELS = 1;

/**
 * Whether a component has room to show side by side what it shows one under
 * another, or leaves out, elsewhere. It is taken to have it until one of the
 * elements that `parts` selects holds more than its width, or reaches out of
 * the body in a box that grows with it, as a cell of an HTML table does, or
 * until `parts`, where it is a function, finds that they lack it: what the
 * content needs, such as the longest word of a heading, or a picture, is known
 * once it is laid out. The component then renders again, and tries side by side
 * anew once its width or the size of its text is another. It tries once at
 * each: a scrollbar that comes with the higher of the two forms, and goes with
 * it, would else give and take the room for ever. `onLook` is told of each
 * look, for what else the component takes from its layout.
 */
export class Room implements ReactiveController {
  isEnough = true;
  readonly #host: LitElement;
  readonly #parts: string | (() => boolean);
  readonly #onLook: () => void;
  /** The size it has without room, from the first look at it on. */
  #tried: string | undefined;
  // A frame later, since a look changes the size of what is observed.
  readonly #resizes = new ResizeObserver(() =>
    requestAnimationFrame(() => this.#look()),
  );

  constructor(
    host: LitElement,
    parts: string | (() => boolean),
    onLook: () => void = () => undefined,
  ) {
    this.#host = host;
    this.#parts = parts;
    this.#onLook = onLook;
    host.addController(this);
  }

  hostConnected(): void {
    this.#resizes.observe(this.#host);
    this.#resizes.observe(this.#body);
  }

  hostDisconnected(): void {
    this.#resizes.disconnect();
  }

  hostUpdated(): void {
    // Before the browser paints. An update rejects only where rendering throws,
    // which the browser then reports.
    void this.#host.updateComplete.then(() => this.#look());
  }

  /** What shows the content, whose width the content leaves as it is. */
  get #body(): Element {
    return (this.#host.getRootNode() as ShadowRoot).host;
  }

  /** Whether the parts have room as they are laid out, in the body's `room`. */
  #holds(room: DOMRect): boolean {
    if (typeof this.#parts === "function") {
      return this.#parts();
    }
    return [...this.#host.renderRoot.querySelectorAll(this.#parts)].every(
      (part) => {
        const { left, right } = part.getBoundingClientRect();
        return (
          Math.max(
            part.scrollWidth - part.clientWidth,
            right - room.right,
            room.left - left,
          ) <= MIN_LACK_PIXELS
        );
      },
    );
  }

  #look(): void {
    const { clientWidth } = this.#host;
    const room = this.#body.getBoundingClientRect();
    const { fontSize } = getComputedStyle(this.#host);
    const size = [clientWidth, room.width, fontSize].join(" ");
    const isEnough = this.isEnough
      ? this.#holds(room)
      : (this.#tried ??= size) !== size;
    if (isEnough !== this.isEnough) {
      this.isEnough = isEnough;
      this.#tried = undefined;
      this.#host.requestUpdate();
    }
    this.#onLook();
  }
}
