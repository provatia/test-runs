/**
 * The control that turns a support on and off. It loads with the first
 * attempt whose candidate has one to turn, as
 * `@provatia/player-components/support-toggle`.
 */
import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, LitElement, nothing } from "lit";

import type { AppliedSupport } from "../accessibility/active-supports.js";
import { ToggleSupportEvent } from "../events.js";
import { LoadedWords } from "../locales/loaded-words.js";
import { SUPPORT_WORDS } from "../locales/supports-words.js";
import { LocalizedElement } from "../localized-element.js";

/**
 * A toggle button that turns a support on and off, named by the support as
 * the locale names it and pressed while the support is on. Pressing it
 * dispatches a `ToggleSupportEvent` asking for the other state; the host
 * turns the support on or off and gives the toggle `isOn` again. The
 * toggle delegates the focus to its button, so that it is one control of
 * a `<provatia-toolbar>`.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 * import "@provatia/player-components/support-toggle";
 *
 * const toggle = document.createElement("provatia-support-toggle");
 * toggle.locale = await loadLocale(["en"]);
 * toggle.support = "line-reader";
 * toggle.addEventListener("provatia-toggle-support", (event) => {
 *   toggle.isOn = event.isOn;
 * });
 * document.body.append(toggle);
 * ```
 */
export class ProvatiaSupportToggle extends LocalizedElement {
  static override shadowRootOptions: ShadowRootInit = {
    ...LitElement.shadowRootOptions,
    delegatesFocus: true,
  };

  static override properties = {
    support: { attribute: false },
    isOn: { attribute: false },
  };

  static override styles = [
    FOCUS,
    BUTTON,
    css`
      :host {
        display: inline-block;
        font-family: var(--provatia-semantic-font-family-body);
        font-size: var(--provatia-semantic-font-size-body);
        line-height: var(--provatia-semantic-font-line-height-body);
      }
    `,
  ];

  /** The support the toggle turns on and off; none shows nothing. */
  declare support: AppliedSupport | undefined;

  /** Whether the support is on. */
  declare isOn: boolean;

  readonly #words = new LoadedWords(this, "supports", SUPPORT_WORDS);

  constructor() {
    super();
    this.support = undefined;
    this.isOn = false;
  }

  /** Settles once the toggle shows its name, where that loads. */
  protected override async getUpdateComplete(): Promise<boolean> {
    await super.getUpdateComplete();
    await this.#words.loading;
    return super.getUpdateComplete();
  }

  protected override render() {
    const { support } = this;
    const locale = this.#words.locale();
    if (support === undefined || locale === undefined) {
      return nothing;
    }
    return html`<button
      part="toggle"
      class="provatia-button"
      lang=${locale.language}
      aria-pressed=${this.isOn ? "true" : "false"}
      @click=${() => {
        this.dispatchEvent(new ToggleSupportEvent(support, !this.isOn));
      }}
    >
      ${locale.strings.supports[support]}
    </button>`;
  }
}

customElements.define("provatia-support-toggle", ProvatiaSupportToggle);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-support-toggle": ProvatiaSupportToggle;
  }
}
