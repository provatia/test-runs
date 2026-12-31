import {
  LitElement,
  type PropertyDeclarations,
  type PropertyValues,
} from "lit";

import type { Locale } from "./locales/locale.js";

/**
 * A component whose words come from the locale its host gives it, so that
 * the code a page loads first holds no locale it does not show: it renders
 * nothing until it has one, and marks its text with the locale's language.
 *
 * A text that changes while the candidate reads it, such as a time, is bound
 * to the `textContent` of its element: the translation of a browser puts
 * elements in the place of text nodes, and what is written to those is lost.
 */
export abstract class LocalizedElement extends LitElement {
  static override properties: PropertyDeclarations = {
    locale: { attribute: false },
  };

  /** The locale of the component's words, which its host gives it. */
  declare locale: Locale;

  /** Whether the element stood in the page before its code had loaded. */
  readonly #isLate = this.isConnected;

  override connectedCallback(): void {
    super.connectedCallback();
    if (this.#isLate && !this.hasUpdated) {
      // Lit gives back what the element was given before its code had loaded at
      // the first update, over anything given in between.
      this.performUpdate();
    }
  }

  /** Renders once the host has given the component a locale. */
  protected override shouldUpdate(changed: PropertyValues<this>): boolean {
    // Undefined until the host gives one, which the type leaves out so that
    // what renders reads it as given.
    return (
      (this.locale as Locale | undefined) !== undefined &&
      super.shouldUpdate(changed)
    );
  }
}
