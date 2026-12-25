import { FRAME } from "@provatia/tokens/parts/frame";
import { css, html } from "lit";

import { LocalizedElement } from "../localized-element.js";

/** The keys that move the focus among the controls, to the next or back. */
const STEPS: Readonly<Record<string, number>> = {
  ArrowRight: 1,
  ArrowLeft: -1,
};

/**
 * The types of `input` whose control leaves the arrow keys, Home, and End
 * to the page: those of buttons and boxes, which no caret or value moves.
 */
const KEYLESS_INPUT_TYPES: ReadonlySet<string> = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "image",
  "radio",
  "reset",
  "submit",
]);

/**
 * Whether `target` takes the arrow keys, Home, and End itself, as a text
 * field moves its caret with them and a list or a range its value.
 */
function takesKeys(target: EventTarget | undefined): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  if (target instanceof HTMLInputElement) {
    return !KEYLESS_INPUT_TYPES.has(target.type);
  }
  return (
    target.isContentEditable ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement
  );
}

/**
 * A toolbar of the controls the host places in it, named by the locale's
 * `toolbar.label`, which the order of focus reaches once, at the control
 * last focused in it, as the WAI-ARIA Authoring Practices' toolbar pattern
 * describes: the arrow keys move the focus to the next or the previous
 * control in the direction of the text, and Home and End to the first and
 * the last, unless the focus is in a field that takes those keys itself,
 * such as a text field. Each element the host places in it is a control,
 * which takes the focus itself and shows the theme's focus indicator.
 * Without a control, the toolbar shows nothing.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const toolbar = document.createElement("provatia-toolbar");
 * toolbar.locale = await loadLocale(["en"]);
 * const calculator = document.createElement("button");
 * calculator.textContent = "Calculator";
 * toolbar.append(calculator);
 * document.body.append(toolbar);
 * ```
 */
export class ProvatiaToolbar extends LocalizedElement {
  static override properties = {};

  static override styles = [
    FRAME,
    css`
      :host {
        display: block;
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
      [part="toolbar"] {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
      }
      [part="toolbar"][hidden] {
        display: none;
      }
    `,
  ];

  /** The control the order of focus reaches the toolbar at. */
  #current: HTMLElement | undefined;
  /**
   * Whether the host placed no control in the toolbar, which then shows
   * nothing: false until the slot is read, so that a control placed before
   * the first update can take the focus once it completes.
   */
  #isEmpty = false;

  constructor() {
    super();
    this.addEventListener("focusin", (event) => {
      const control = this.#controls().find((candidate) =>
        candidate.contains(event.target as Node),
      );
      if (control !== undefined) {
        this.#arrange(control);
      }
    });
    this.addEventListener("keydown", (event) => {
      const controls = this.#controls();
      const current = this.#current;
      if (
        current === undefined ||
        controls.length === 0 ||
        takesKeys(event.composedPath()[0])
      ) {
        return;
      }
      const place = controls.indexOf(current);
      let next: HTMLElement | undefined;
      if (event.key === "Home") {
        next = controls[0];
      } else if (event.key === "End") {
        next = controls.at(-1);
      } else if (event.key in STEPS) {
        const direction = this.matches(":dir(rtl)") ? -1 : 1;
        const step = (STEPS[event.key] ?? 0) * direction;
        next = controls[(place + step + controls.length) % controls.length];
      }
      if (next !== undefined) {
        event.preventDefault();
        this.#arrange(next);
        next.focus();
      }
    });
  }

  /**
   * Leaves one control in the order of focus as soon as the slot exists,
   * before the slot's first `slotchange` event.
   */
  protected override firstUpdated(): void {
    this.#arrange();
  }

  /** The controls the host placed in the toolbar, in their order. */
  #controls(): HTMLElement[] {
    const slot = this.renderRoot.querySelector("slot");
    return (slot?.assignedElements({ flatten: true }) ?? []).filter(
      (element) => element instanceof HTMLElement,
    );
  }

  /**
   * Makes `current`, or else the control the order of focus reached the
   * toolbar at, or else the first, the one control in the order of focus.
   */
  #arrange(current?: HTMLElement): void {
    const controls = this.#controls();
    this.#current = [current, this.#current, controls[0]].find(
      (control) => control !== undefined && controls.includes(control),
    );
    for (const control of controls) {
      control.tabIndex = control === this.#current ? 0 : -1;
    }
    if (this.#isEmpty !== (controls.length === 0)) {
      this.#isEmpty = controls.length === 0;
      this.requestUpdate();
    }
  }

  protected override render() {
    return html`<div
      part="toolbar"
      role="toolbar"
      ?hidden=${this.#isEmpty}
      lang=${this.locale.language}
      aria-label=${this.locale.strings.toolbar.label}
    >
      <slot
        @slotchange=${() => {
          this.#arrange();
        }}
      ></slot>
    </div>`;
  }
}

customElements.define("provatia-toolbar", ProvatiaToolbar);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-toolbar": ProvatiaToolbar;
  }
}
