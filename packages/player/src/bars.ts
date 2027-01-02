import type { LitElement, ReactiveController } from "lit";

/**
 * The room of a focus ring, in pixels: more than the tokens of its width and
 * its offset take together.
 */
const FOCUS_ROOM = 8;

/** Where the styles of the player have both bars scroll. */
const IS_LOW = "(height < 30rem)";

/** What scrolls `element`: the nearest around it that does, or the page. */
function scrollerOf(element: Element): HTMLElement {
  const page = document.documentElement;
  let around: Element | null = element;
  while (around !== null && around !== page) {
    // The body's overflow is the page's, unless the page states its own.
    const isOwn =
      around !== document.body ||
      getComputedStyle(page).overflowY !== "visible";
    if (
      isOwn &&
      around instanceof HTMLElement &&
      /auto|scroll/.test(getComputedStyle(around).overflowY)
    ) {
      return around;
    }
    const root = around.getRootNode();
    around =
      around.assignedSlot ??
      around.parentElement ??
      (root instanceof ShadowRoot ? root.host : null);
  }
  return page;
}

/** The control that has the focus, in whichever shadow root. */
function focused(): Element | null {
  let control = document.activeElement;
  while (control?.shadowRoot?.activeElement) {
    control = control.shadowRoot.activeElement;
  }
  return control;
}

/** Scrolls `control` out from under the bars, and no further. */
function bringInSight(control: Element): void {
  control.scrollIntoView({ block: "nearest", behavior: "instant" });
}

/**
 * Scrolls to where `control`, a move of `bar`, stands once the question ends.
 * The bar keeps its place past the edge until then, so that the browser scrolls
 * by as much as the control is out of sight, and it still is.
 */
function bringEndInSight(bar: HTMLElement, control: Element): void {
  bar.toggleAttribute("data-at-end", true);
  bringInSight(control);
  bar.toggleAttribute("data-at-end", false);
}

/**
 * Keeps the bars above and below the question of `player` from hiding it. A
 * bar stays in its place as the question scrolls only while it leaves the
 * question its room; of the lower one, whose moves then stand after the
 * question, the notices stay in sight all the same. What is covered is stated
 * as `scroll-padding` of what scrolls the question, beside the host page's
 * own, so that the browser takes it for out of sight: it brings a control that
 * takes the focus out from under the bar (WCAG 2.2, success criterion 2.4.11),
 * and goes on by Page Down no further than the candidate has read. What stays
 * in sight at the top of the question itself, as the headings of a table do,
 * is told the same by a design token.
 */
export class Bars implements ReactiveController {
  readonly #player: LitElement;
  /** Told of each change of the lower bar's height. */
  readonly #onBar: (bar: Element) => void;
  readonly #resizes = new ResizeObserver((entries) => {
    this.#leaveRoom();
    const lower = entries.find(({ target }) => target.matches(".bottom"));
    if (lower !== undefined) {
      const { height } = lower.target.getBoundingClientRect();
      if (height > this.#height) {
        this.#uncover(lower.target);
      }
      this.#height = height;
      this.#onBar(lower.target);
    }
  });
  /**
   * The height of the lower bar as last seen. The first look finds no growth:
   * it may come while a key scrolls the page, which WebKit then breaks off.
   */
  #height = Infinity;
  /** Hears of each change of the window's size. */
  readonly #onResize: () => void;
  /** Gives what scrolls the question the host page's own values back. */
  #giveBack: (() => void) | undefined;

  constructor(player: LitElement, onBar: (bar: Element) => void) {
    this.#player = player;
    this.#onBar = onBar;
    this.#onResize = () => this.#leaveRoom();
    player.addController(this);
    // WebKit alone moves the focus among radio buttons by an arrow key without
    // scrolling to the one that takes it.
    player.addEventListener("input", (event) => {
      const [control] = event.composedPath();
      if (
        control instanceof HTMLInputElement &&
        control.type === "radio" &&
        control === focused()
      ) {
        bringInSight(control);
      }
    });
    player.addEventListener("keyup", (event) => {
      if (event.key !== "Tab") {
        return;
      }
      const around = event.composedPath();
      const [control] = around;
      const bar = player.renderRoot.querySelector<HTMLElement>(
        ".bottom[data-scrolls]",
      );
      const isMove = around.some(
        (part) =>
          part instanceof Element && part.getAttribute("part") === "navigation",
      );
      if (control instanceof HTMLTextAreaElement) {
        // Chromium and WebKit scroll no more than the caret's line of a text
        // box into sight as the focus comes to it. The page stays still under
        // a click.
        bringInSight(control);
      } else if (bar !== null && isMove && control instanceof Element) {
        bringEndInSight(bar, control);
      }
    });
  }

  hostConnected(): void {
    window.addEventListener("resize", this.#onResize);
    // This code loads once the player has shown them.
    this.hostUpdated();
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
    this.#giveBack?.();
    this.#giveBack = undefined;
  }

  /**
   * Has a bar scroll with the question where it, and the one above, would
   * leave the question less than half of the height of what scrolls it, or a
   * third during a pause, as they do on a phone with large text, and in a low
   * window; and states what stays in sight. How high a bar is does not depend
   * on it, so that this never undoes itself.
   */
  #leaveRoom(): void {
    this.#giveBack?.();
    const scroller = scrollerOf(this.#player);
    const { style } = scroller;
    const { scrollPaddingTop, scrollPaddingBottom } = style;
    this.#giveBack = () => {
      Object.assign(style, { scrollPaddingTop, scrollPaddingBottom });
    };
    const told = this.#player.renderRoot.querySelector("provatia-notices");
    const isPaused = told?.snapshot?.state === "suspended";
    const most = scroller.clientHeight * (isPaused ? 2 / 3 : 1 / 2);
    const isLow = matchMedia(IS_LOW).matches;
    let taken = 0;
    let inSight = 0;
    for (const [place, side] of [
      [".top", "scrollPaddingTop"],
      [".bottom", "scrollPaddingBottom"],
    ] as const) {
      const bar = this.#player.renderRoot.querySelector<HTMLElement>(place);
      if (bar === null) {
        continue;
      }
      const { offsetHeight } = bar;
      taken += offsetHeight;
      const scrolls = isLow || taken > most;
      bar.toggleAttribute("data-scrolls", scrolls);
      told?.toggleAttribute("data-scrolls", scrolls);
      const notices = bar.querySelector<HTMLElement>('[part="notices"]');
      const height = scrolls
        ? Math.min(notices?.offsetHeight ?? 0, most - inSight)
        : offsetHeight;
      if (notices !== null) {
        const pastEdge = scrolls ? offsetHeight - height : 0;
        const { style } = bar;
        style.setProperty(
          "--provatia-component-bar-past-edge",
          `${pastEdge}px`,
        );
      }
      const stated = getComputedStyle(scroller)[side];
      let covered = stated === "auto" ? "0px" : stated;
      if (getComputedStyle(bar).position === "sticky" && height > 0) {
        inSight += height;
        covered = `calc(${covered} + ${height}px)`;
        style[side] = `calc(${covered} + ${FOCUS_ROOM}px)`;
      }
      if (side === "scrollPaddingTop") {
        this.#tellQuestion(covered);
      }
    }
  }

  /** Tells the question the height `covered` of what is above it in sight. */
  #tellQuestion(covered: string): void {
    const question =
      this.#player.renderRoot.querySelector<HTMLElement>('[part="item"]');
    if (question !== null) {
      const { style } = question;
      style.setProperty("--provatia-component-item-covered-top", covered);
    }
  }

  /**
   * Brings the control of the question that has the focus out from under `bar`
   * as that grows by a notice. One that the candidate has scrolled away from
   * is left where it is.
   */
  #uncover(bar: Element): void {
    const area = this.#player.renderRoot.querySelector(
      ':is([part="item"], [part="check"]):focus-within',
    );
    const control = focused();
    if (area === null || control === null || control === area) {
      return;
    }
    const covered = bar.getBoundingClientRect();
    const { top, bottom } = control.getBoundingClientRect();
    if (top < covered.bottom && bottom > covered.top) {
      bringInSight(control);
    }
  }
}
