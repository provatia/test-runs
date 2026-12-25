import type { LitElement, ReactiveController } from "lit";

/**
 * The room of a focus ring, in pixels: more than the tokens of its width and
 * its offset take together.
 */
const FOCUS_ROOM = 8;

/** What scrolls `element`: the nearest around it that does, or the page. */
function scrollerOf(element: Element): Element {
  let around: Element | null = element;
  while (around !== null) {
    if (/auto|scroll/.test(getComputedStyle(around).overflowY)) {
      return around;
    }
    const root = around.getRootNode();
    around =
      around.assignedSlot ??
      around.parentElement ??
      (root instanceof ShadowRoot ? root.host : null);
  }
  return document.scrollingElement ?? document.documentElement;
}

/** A control that has the focus. */
interface Focused {
  readonly control: Element;
  /** How far it is below the start of what scrolls it, in pixels. */
  readonly place: number;
}

/** The lower edge of what `scroller` shows, on the screen. */
function lowerEdgeOf(scroller: Element): number {
  const top =
    scroller === document.scrollingElement
      ? 0
      : scroller.getBoundingClientRect().top + scroller.clientTop;
  return top + scroller.clientHeight;
}

/**
 * Keeps the bars above and below the question of `player` from hiding it: a
 * bar stays in its place as the question scrolls only while it leaves the
 * question its room, and the control that has the focus by the keyboard is
 * kept out from under both, as the focus moves and as the lower bar, which
 * holds the notices, changes its height.
 */
export class Bars implements ReactiveController {
  readonly #player: LitElement;
  /** Told of each change of the lower bar's height. */
  readonly #onBar: (bar: Element) => void;
  readonly #resizes = new ResizeObserver((entries) => {
    this.#leaveRoom();
    const lower = entries.find(({ target }) => target.matches(".bottom"));
    if (lower !== undefined) {
      this.#uncover("bar");
      this.#onBar(lower.target);
    }
  });
  /** What had the focus as the last key was pressed, until it is settled. */
  #before: Focused | undefined;
  /** Hears of each change of the window's size. */
  readonly #onResize: () => void;

  constructor(player: LitElement, onBar: (bar: Element) => void) {
    this.#player = player;
    this.#onBar = onBar;
    this.#onResize = () => this.#leaveRoom();
    player.addController(this);
    // Once the focus has moved and the browser has scrolled to it.
    player.addEventListener("focusin", () => {
      requestAnimationFrame(() => this.#uncover("focus"));
    });
    // A shadow root keeps to itself that the focus moves within it, as an
    // arrow key moves it among choices, but not the key, which is heard here
    // before a component moves the focus by it.
    player.addEventListener(
      "keydown",
      () => {
        // A key before it, of which no frame has come since, would end the
        // scroll that this one may begin.
        this.#settleKey();
        this.#before = this.#focused();
        requestAnimationFrame(() => this.#settleKey());
      },
      { capture: true },
    );
  }

  hostConnected(): void {
    window.addEventListener("resize", this.#onResize);
  }

  hostUpdated(): void {
    for (const bar of this.#player.renderRoot.querySelectorAll(
      ".top, .bottom",
    )) {
      // Observing what is observed already does nothing.
      this.#resizes.observe(bar);
    }
  }

  hostDisconnected(): void {
    this.#resizes.disconnect();
    window.removeEventListener("resize", this.#onResize);
  }

  /**
   * Has a bar scroll with the question where it, and the one above, would
   * leave the question less than half of the height of what scrolls it, as
   * they do on a phone with large text. How high a bar is does not depend on
   * it, so that this never undoes itself.
   */
  #leaveRoom(): void {
    const half = scrollerOf(this.#player).clientHeight / 2;
    let taken = 0;
    for (const place of [".top", ".bottom"]) {
      const bar = this.#player.renderRoot.querySelector<HTMLElement>(place);
      taken += bar?.offsetHeight ?? 0;
      bar?.toggleAttribute("data-scrolls", taken > half);
    }
  }

  /** Uncovers what the last key pressed has moved the focus to. */
  #settleKey(): void {
    const before = this.#before;
    if (before !== undefined) {
      this.#before = undefined;
      this.#uncover("key", before);
    }
  }

  /** The control that has the focus, and how far down the question it is. */
  #focused(): Focused | undefined {
    let control = document.activeElement;
    while (control?.shadowRoot?.activeElement) {
      control = control.shadowRoot.activeElement;
    }
    return control === null
      ? undefined
      : {
          control,
          place:
            control.getBoundingClientRect().top +
            scrollerOf(this.#player).scrollTop,
        };
  }

  /**
   * Scrolls the control that has the focus by the keyboard out from under
   * the bars above and below the question (WCAG 2.2, success criterion
   * 2.4.11): a browser takes what a bar covers for seen. One higher than the
   * room between them is shown from its start when the focus comes from
   * above it, and is left where typing has scrolled it. One that the
   * candidate has scrolled away from is left where it is, by the next key
   * that scrolls and by a notice that comes. `before` is what had the focus
   * as a key was pressed.
   */
  #uncover(cause: "focus" | "key" | "bar", before?: Focused): void {
    const root = this.#player.renderRoot;
    const area = root.querySelector(
      '[part="item"]:focus-within, [part="check"]:focus-within',
    );
    const top = root.querySelector(".top")?.getBoundingClientRect();
    const bottom = root.querySelector(".bottom")?.getBoundingClientRect();
    const now = this.#focused();
    if (area === null || area === now?.control || !top || !bottom || !now) {
      return;
    }
    const isWhereItWas =
      before?.control === now.control && Math.abs(before.place - now.place) < 1;
    // A key that neither types nor moves the focus scrolls the question. One
    // that moves the focus makes it the keyboard's also where the browser
    // does not say so, as WebKit does not of a radio button.
    const isToBeSeen =
      cause === "key"
        ? !isWhereItWas || now.control.matches(":read-write")
        : now.control.matches(":focus-visible");
    const control = now.control.getBoundingClientRect();
    if (!isToBeSeen || (cause === "bar" && control.top >= bottom.bottom)) {
      return;
    }
    const scroller = scrollerOf(this.#player);
    const above = control.top - top.bottom - FOCUS_ROOM;
    const below = control.bottom - bottom.top + FOCUS_ROOM;
    const room = Math.min(bottom.top, lowerEdgeOf(scroller)) - top.bottom;
    const isWhole = control.height + 2 * FOCUS_ROOM <= room;
    let by = 0;
    if (above > 0 && below > 0) {
      by = Math.min(above, below);
    } else if (above < 0 && isWhole && cause !== "bar") {
      by = above;
    }
    if (by !== 0) {
      // In WebKit a scroll by nothing too ends the one that a key began.
      scroller.scrollBy({ top: by, behavior: "instant" });
    }
  }
}
