/**
 * Where a drag's pointer is: the point, and what lies under it, topmost
 * first.
 */
export interface DragPoint {
  readonly x: number;
  readonly y: number;
  readonly stack: readonly Element[];
}

/** What a drag reports to the component that follows it. */
interface DragHandlers {
  /** The pointer moved to `point`. */
  readonly moved: (point: DragPoint) => void;
  /** The pointer was released at `point`. */
  readonly dropped: (point: DragPoint) => void;
  /** The browser cancelled the drag, as when a touch turns into a scroll. */
  readonly canceled: () => void;
}

/** The namespace of SVG, whose `foreignObject` holds a drag's preview. */
const SVG_NAMESPACE = "http://www.w3.org/2000/svg";

/**
 * The copy of a dragged element that follows the pointer, held where the
 * pointer grabbed it: a layer of the element's root, of the class
 * `drag-preview` that `DRAG_STYLES` lays over the viewport, hidden from
 * assistive technologies, whose `foreignObject` holds the copy, with the
 * content of its slots and without its `id`s. The layer's attributes
 * place the copy, so that its position takes no style. The copy keeps
 * the styles of the root that select it by itself, and loses those that
 * select it by an ancestor, which the layer replaces: a dragged element's
 * layout is styled by selectors of its own.
 */
class DragPreview {
  readonly #layer = document.createElementNS(SVG_NAMESPACE, "svg");
  readonly #object = document.createElementNS(SVG_NAMESPACE, "foreignObject");
  /** From the pointer to the copy's corner, in the viewport. */
  readonly #offset: { readonly x: number; readonly y: number };
  /** The pixels of the viewport to a unit of the layer, which is magnified. */
  readonly #scale: number;

  constructor(dragged: HTMLElement, at: PointerEvent) {
    const box = dragged.getBoundingClientRect();
    this.#offset = { x: box.left - at.clientX, y: box.top - at.clientY };
    const copy = dragged.cloneNode(true) as HTMLElement;
    const copies = copy.querySelectorAll("slot");
    for (const [index, slot] of [
      ...dragged.querySelectorAll("slot"),
    ].entries()) {
      copies[index]?.replaceWith(
        ...slot
          .assignedNodes({ flatten: true })
          .map((node) => node.cloneNode(true)),
      );
    }
    for (const element of [copy, ...copy.querySelectorAll("[id], [slot]")]) {
      element.removeAttribute("id");
      element.removeAttribute("slot");
    }
    copy.inert = true;
    this.#layer.classList.add("drag-preview");
    this.#layer.setAttribute("aria-hidden", "true");
    this.#object.setAttribute("width", String(box.width));
    this.#object.append(copy);
    this.#layer.append(this.#object);
    (dragged.getRootNode() as ParentNode).append(this.#layer);
    // Of the copy, since Firefox gives an object without a height no width.
    this.#scale = copy.getBoundingClientRect().width / box.width;
    this.#object.setAttribute("width", String(box.width / this.#scale));
    this.#object.setAttribute("height", String(box.height / this.#scale));
    this.follow(at);
  }

  /** Moves the copy to the pointer at `at`. */
  follow(at: PointerEvent): void {
    // The layer's corner, which an ancestor that contains fixed boxes may
    // move from the viewport's.
    const origin = this.#layer.getBoundingClientRect();
    this.#object.setAttribute(
      "x",
      String((at.clientX + this.#offset.x - origin.left) / this.#scale),
    );
    this.#object.setAttribute(
      "y",
      String((at.clientY + this.#offset.y - origin.top) / this.#scale),
    );
  }

  /** Removes the copy, as the drag ends. */
  remove(): void {
    this.#layer.remove();
  }
}

/**
 * Whether `event`, a pointer pressed, may start a drag: the first finger or the
 * pen, or the main button of a mouse.
 */
export function startsDrag(event: PointerEvent): boolean {
  return event.isPrimary && event.button === 0;
}

/**
 * Follows the drag `event` starts, a pointer pressed on an element of
 * `root`: the element captures the pointer, so that its moves and its
 * release reach it wherever the pointer goes, and each is reported to
 * `handlers` with the point, in the viewport, and the elements of `root`
 * under it; what another pointer does is left out. A mouse, a pen, and a touch
 * drag alike, as Pointer Events report them. A drag whose element leaves the
 * page, as at a break, is cancelled. A copy of `dragged`, where given, follows
 * the pointer until the drag ends, as a {@link DragPreview} shows it.
 */
export function followDrag(
  event: PointerEvent,
  root: DocumentOrShadowRoot,
  handlers: DragHandlers,
  dragged?: HTMLElement,
): void {
  const handle = event.currentTarget as HTMLElement;
  handle.setPointerCapture(event.pointerId);
  const preview =
    dragged === undefined ? undefined : new DragPreview(dragged, event);
  const ended = new AbortController();
  const on = (
    target: EventTarget,
    type: string,
    follow: (at: PointerEvent) => void,
  ) => {
    target.addEventListener(
      type,
      (at) => {
        if ((at as PointerEvent).pointerId === event.pointerId) {
          follow(at as PointerEvent);
        }
      },
      { signal: ended.signal },
    );
  };
  const pointOf = (at: PointerEvent): DragPoint => ({
    x: at.clientX,
    y: at.clientY,
    stack: root.elementsFromPoint(at.clientX, at.clientY),
  });
  const end = () => {
    ended.abort();
    preview?.remove();
  };
  const cancel = () => {
    end();
    handlers.canceled();
  };
  on(handle, "pointermove", (at) => {
    preview?.follow(at);
    handlers.moved(pointOf(at));
  });
  on(handle, "pointerup", (at) => {
    end();
    handlers.dropped(pointOf(at));
  });
  on(handle, "pointercancel", cancel);
  // Told to the document once the element has left the page.
  on(document, "lostpointercapture", cancel);
}
