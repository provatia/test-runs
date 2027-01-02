import { FRAME } from "@provatia/tokens/parts/frame";
import { css, html } from "lit";

import { LocalizedElement } from "../localized-element.js";

/**
 * The controls that the host places in it side by side, named together by the
 * locale's `toolbar.label`. Each is a stop of its own in the order of focus:
 * a candidate who uses the keyboard alone finds the size of the text or a
 * break where Tab leads, and nothing says that other keys would. Without a
 * control, it shows nothing.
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

  /** Whether the host placed no control in the toolbar, once its slot is read. */
  #isEmpty = false;

  /** Reads the slot before its first `slotchange` event. */
  protected override firstUpdated(): void {
    this.#readSlot();
  }

  #readSlot(): void {
    const slot = this.renderRoot.querySelector("slot");
    const isEmpty = slot?.assignedElements({ flatten: true }).length === 0;
    if (this.#isEmpty !== isEmpty) {
      this.#isEmpty = isEmpty;
      this.requestUpdate();
    }
  }

  protected override render() {
    return html`<div
      part="toolbar"
      role="group"
      ?hidden=${this.#isEmpty}
      lang=${this.locale.language}
      aria-label=${this.locale.strings.toolbar.label}
    >
      <slot @slotchange=${() => this.#readSlot()}></slot>
    </div>`;
  }
}

customElements.define("provatia-toolbar", ProvatiaToolbar);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-toolbar": ProvatiaToolbar;
  }
}
