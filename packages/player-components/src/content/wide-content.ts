import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, nothing } from "lit";

import { LocalizedElement } from "../localized-element.js";
import { onPictureLoaded, pictureRooms } from "./picture-widths.js";

/**
 * How much wider than its room content is that is taken to be cut off, in CSS
 * pixels: a browser rounds the two widths, and may round them apart.
 */
const MIN_LACK_PIXELS = 1;

/** How far an arrow key scrolls the region, in CSS pixels. */
const STEP_PIXELS = 40;

/** The width that `block` has for its content. */
function roomIn(block: Element): number {
  const { paddingLeft, paddingRight } = getComputedStyle(block);
  return (
    block.clientWidth -
    Number.parseFloat(paddingLeft) -
    Number.parseFloat(paddingRight)
  );
}

/** The block that `element` is shown in, or is itself. */
function blockAround(element: Element): Element | null {
  let block: Element | null = element;
  while (
    block !== null &&
    ["inline", "contents"].includes(getComputedStyle(block).display)
  ) {
    block = block.assignedSlot ?? block.parentElement;
  }
  const root = element.getRootNode();
  return block ?? (root instanceof ShadowRoot ? root.host : null);
}

/** The width of `content` in `block`, in the units of the latter's own. */
function widthIn(block: Element, content: Element): number {
  // `zoom` magnifies what is drawn, and not the lengths of the layout. Chromium
  // may give a formula the box of its room, which it then overflows.
  return Math.max(
    content.scrollWidth,
    (content.getBoundingClientRect().width * block.clientWidth) /
      block.getBoundingClientRect().width,
  );
}

/**
 * Makes each cell of `table` as wide as the pictures in it need, or as its
 * styles make it at least, where that is more.
 */
function leaveRoom(table: Element): void {
  const rooms = pictureRooms(table, (picture) => picture.closest("td, th"));
  for (const { style } of rooms.keys()) {
    style.minWidth = "";
  }
  const widths = [...rooms].map(([cell, room]) => {
    const { minWidth } = getComputedStyle(cell);
    // It may be `auto` or a percentage, which a cell does not heed.
    return [
      cell,
      minWidth.endsWith("px") ? `max(${minWidth}, ${room})` : room,
    ] as const;
  });
  for (const [{ style }, width] of widths) {
    style.minWidth = width;
  }
}

/**
 * A table, a `pre`, or a formula of the content, which has no line to break
 * where it is wider than its column. It then stands in a region of its own that
 * scrolls sideways, by the keyboard too, and says so, since neither a phone nor
 * a Mac shows a scrollbar before it is used; the page around it stays as wide
 * as the screen, and nothing lies over it (`specs/player/rendering` "Content
 * wider than its column"). Content that has room is shown as it is without the
 * component. A formula in running text, which `isInline` tells, stands on a
 * line of its own while it is too wide. The cells of a table leave their
 * pictures the width to be read ("Least width of a picture beside words").
 */
class ProvatiaWideContent extends LocalizedElement {
  static override properties = {
    isInline: { attribute: "inline", type: Boolean },
    isWide: { state: true },
  };

  static override styles = [
    FOCUS,
    css`
      :host,
      #region {
        display: block;
      }
      :host([inline]),
      :host([inline]) #region:not([role]) {
        display: inline;
      }
      #region[role] {
        overflow-x: auto;
        /* A swipe past its end would leave the page. */
        overscroll-behavior-x: contain;
      }
      /* Within, with its band, where the region cuts neither off. */
      #region:focus-visible {
        outline-offset: calc(-1 * var(--provatia-semantic-size-focus-width));
        box-shadow: inset 0 0 0 var(--provatia-semantic-size-halo-default)
          var(--provatia-semantic-color-surface-default);
      }
      #more {
        display: block;
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-text-muted);
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-small);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
    `,
  ];

  declare isInline: boolean;

  declare isWide: boolean;

  // A frame later, since a look changes the size of what is observed.
  readonly #resizes = new ResizeObserver(() =>
    requestAnimationFrame(() => this.#look()),
  );

  constructor() {
    super();
    this.isInline = false;
    this.isWide = false;
    onPictureLoaded(this, () => this.#look());
  }

  override connectedCallback(): void {
    super.connectedCallback();
    for (const observed of [blockAround(this), this.firstElementChild]) {
      if (observed !== null) {
        this.#resizes.observe(observed);
      }
    }
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#resizes.disconnect();
  }

  protected override firstUpdated(): void {
    this.#look();
  }

  /** Sees whether the content has room. */
  #look(): void {
    const region = this.renderRoot.querySelector("#region");
    const [content] = this.children;
    const block = blockAround(this);
    if (region === null || content === undefined || block === null) {
      return;
    }
    if (content.localName === "table") {
      leaveRoom(content);
    }
    const width =
      this.isInline && !this.isWide
        ? widthIn(block, content)
        : region.scrollWidth;
    this.isWide = width - roomIn(block) >= MIN_LACK_PIXELS;
  }

  /**
   * Scrolls by the arrow keys, which not every browser does by itself. No
   * arrow key reaches the choice that the content may stand in, which would
   * take it for the next answer.
   */
  #scroll(event: KeyboardEvent): void {
    const { key, target, currentTarget } = event;
    if (target !== currentTarget || !key.startsWith("Arrow")) {
      return;
    }
    event.stopPropagation();
    if (key === "ArrowLeft" || key === "ArrowRight") {
      event.preventDefault();
      (currentTarget as HTMLElement).scrollBy({
        left: key === "ArrowLeft" ? -STEP_PIXELS : STEP_PIXELS,
      });
    }
  }

  protected override render() {
    const { language, strings } = this.locale;
    // On one line, since white space around it would stand in the text.
    return html`<span
        id="region"
        role=${this.isWide ? "region" : nothing}
        tabindex=${this.isWide ? "0" : nothing}
        aria-labelledby=${this.isWide ? "more" : nothing}
        @keydown=${(event: KeyboardEvent) => {
          this.#scroll(event);
        }}
        ><slot></slot></span
      >${
        this.isWide
          ? html`<span id="more" lang=${language}
              ><bdi>${strings.item.wide}</bdi></span
            >`
          : nothing
      }`;
  }
}

customElements.define("provatia-wide-content", ProvatiaWideContent);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-wide-content": ProvatiaWideContent;
  }
}
