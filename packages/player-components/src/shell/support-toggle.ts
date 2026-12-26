import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { ignoreSecondPress } from "@provatia/tokens/presses";
import { css, html, LitElement, nothing } from "lit";

import type { ToggledSupport } from "../accessibility/toggled-supports.js";
import { ToggleSupportEvent } from "../events.js";
import { LoadedWords } from "../locales/loaded-words.js";
import { SUPPORT_WORDS } from "../locales/supports-words.js";
import { WordedElement } from "./worded-element.js";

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
 * import "@provatia/player-components/supports";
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
export class ProvatiaSupportToggle extends WordedElement<"supports"> {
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
  declare support: ToggledSupport | undefined;

  /** Whether the support is on. */
  declare isOn: boolean;

  protected readonly words = new LoadedWords(this, "supports", SUPPORT_WORDS);

  constructor() {
    super();
    this.support = undefined;
    this.isOn = false;
  }

  protected override render() {
    const { support, localeShown: locale } = this;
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
        ignoreSecondPress();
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
