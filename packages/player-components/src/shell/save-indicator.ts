import { css, html, nothing } from "lit";

import { isSounding } from "./sounding.js";
import { TEXT_STYLES } from "./text-styles.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * Where the candidate's answers stand: `saving` while one is on its way to
 * the kernel; `kept` while one is held on the device and there is no
 * connection; `saved` once the kernel has every one; and `unsaved` when the
 * kernel refused the latest, or when nothing but the page holds it.
 */
export type SaveIndicatorState = "saving" | "kept" | "saved" | "unsaved";

/**
 * Tells the candidate in a word or two where their answers stand. It is a
 * status, which assistive technology announces as it changes (WAI-ARIA 1.2),
 * but for `saving`, which each pause in typing would repeat, and for what comes
 * while a recording plays or is made. It shows nothing until it has a state.
 * What a candidate has to know besides, and do, is told by
 * `<provatia-notices>`.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const indicator = document.createElement("provatia-save-indicator");
 * indicator.locale = await loadLocale(["en"]);
 * indicator.state = "saving";
 * document.body.append(indicator);
 * ```
 */
export class ProvatiaSaveIndicator extends LocalizedElement {
  static override properties = {
    state: { reflect: true },
  };

  static override styles = [
    TEXT_STYLES,
    css`
      :host {
        color: var(--provatia-semantic-color-text-muted);
        font-size: var(--provatia-semantic-font-size-small);
        /* Beside the time, whose names go on in the next line, its words stay
           whole. */
        overflow-wrap: normal;
      }
      :host([state="unsaved"]) {
        color: var(--provatia-semantic-color-status-error);
        font-weight: var(--provatia-semantic-font-weight-strong);
      }
    `,
  ];

  /** Where the answers stand, if any has been given. */
  declare state: SaveIndicatorState | undefined;

  constructor() {
    super();
    this.state = undefined;
  }

  protected override render() {
    const { state } = this;
    const { language, strings } = this.locale;
    return html`<p
      part="status"
      role="status"
      aria-live=${
        state === "saving" || isSounding(this.getRootNode() as ShadowRoot)
          ? "off"
          : nothing
      }
      lang=${language}
      .textContent=${state === undefined ? "" : strings.save[state]}
    ></p>`;
  }
}

customElements.define("provatia-save-indicator", ProvatiaSaveIndicator);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-save-indicator": ProvatiaSaveIndicator;
  }
}
