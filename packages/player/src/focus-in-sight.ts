import type { LitElement, ReactiveController } from "lit";

/** The room of a focus ring, in pixels. */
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

/**
 * Keeps the control of `player` that has the focus by the keyboard out from
 * under the bars above and below the question, as the focus moves and as the
 * lower bar, which holds the notices, changes its height.
 */
export class FocusInSight implements ReactiveController {
  readonly #player: LitElement;
  /** Told of each change of the lower bar's height. */
  readonly #onBar: (bar: Element) => void;
  readonly #resizes = new ResizeObserver(([entry]) => {
    this.#uncover(false);
    if (entry !== undefined) {
      this.#onBar(entry.target);
    }
  });

  constructor(player: LitElement, onBar: (bar: Element) => void) {
    this.#player = player;
    this.#onBar = onBar;
    player.addController(this);
    // A shadow root keeps to itself that the focus moves within it, as an
    // arrow key moves it among choices, but not the key.
    for (const type of ["focusin", "keydown"]) {
      player.addEventListener(type, () => {
        // Once the focus has moved and the browser has scrolled to it.
        requestAnimationFrame(() => {
          this.#uncover(type === "keydown");
        });
      });
    }
  }

  hostUpdated(): void {
    const bar = this.#player.renderRoot.querySelector(".bottom");
    if (bar !== null) {
      // Observing what is observed already does nothing.
      this.#resizes.observe(bar);
    }
  }

  hostDisconnected(): void {
    this.#resizes.disconnect();
  }

  /**
   * Scrolls the control that has the focus by the keyboard out from under
   * the bars above and below the question (WCAG 2.2, success criterion
   * 2.4.11): a browser takes what a bar covers for seen. One higher than the
   * room between them is shown from its start when the focus comes from
   * above it, and is left where typing has scrolled it. After a key, `isKeyed`,
   * the focus is the keyboard's also where the browser does not say so, as
   * WebKit does not of a radio button an arrow key moved it to.
   */
  #uncover(isKeyed: boolean): void {
    const root = this.#player.renderRoot;
    const area = root.querySelector(
      '[part="item"]:focus-within, [part="check"]:focus-within',
    );
    const top = root.querySelector(".top")?.getBoundingClientRect();
    const bottom = root.querySelector(".bottom")?.getBoundingClientRect();
    let focused = document.activeElement;
    while (focused?.shadowRoot?.activeElement) {
      focused = focused.shadowRoot.activeElement;
    }
    if (
      area === null ||
      area === focused ||
      !top ||
      !bottom ||
      !focused ||
      !(isKeyed || focused.matches(":focus-visible"))
    ) {
      return;
    }
    const control = focused.getBoundingClientRect();
    const above = control.top - top.bottom - FOCUS_ROOM;
    const below = control.bottom - bottom.top + FOCUS_ROOM;
    const isWhole = control.height + 2 * FOCUS_ROOM <= bottom.top - top.bottom;
    let by = 0;
    if (above > 0 && below > 0) {
      by = Math.min(above, below);
    } else if (above < 0 && isWhole) {
      by = above;
    }
    scrollerOf(this.#player).scrollBy({ top: by, behavior: "instant" });
  }
}
