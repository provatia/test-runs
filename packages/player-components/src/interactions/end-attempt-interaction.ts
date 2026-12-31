import { ignoreSecondPress } from "@provatia/tokens/presses";
import { css, html, nothing } from "lit";

import { SubmitItemEvent } from "../events.js";
import {
  INLINE_INTERACTION_STYLES,
  placeMessages,
} from "./inline-interaction.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";

/**
 * The end-attempt interaction: a button, named by the interaction's
 * `title`, that ends the attempt at the item. Activating it asks the host
 * to submit the item through the interaction, by a `SubmitItemEvent` that
 * names its response, which the submission sets to `true` for response
 * processing to see; the interaction reports no response of its own.
 */
class ProvatiaEndAttemptInteraction extends InteractionElement {
  static override shadowRootOptions: ShadowRootInit = {
    ...InteractionElement.shadowRootOptions,
    delegatesFocus: true,
  };

  static override styles = [
    INTERACTION_STYLES,
    INLINE_INTERACTION_STYLES,
    css`
      /* The words are the author's, and may be wider than the screen. */
      button {
        overflow-wrap: anywhere;
      }
    `,
  ];

  /**
   * Asks the host to submit the item through the interaction, unless the
   * interaction is read-only.
   */
  #end(): void {
    if (this.readOnly) {
      return;
    }
    this.dispatchEvent(new SubmitItemEvent(this.responseIdentifier));
    // It would submit the item once more.
    ignoreSecondPress();
  }

  protected override updated(): void {
    placeMessages(this);
  }

  protected override render() {
    const title = this.interaction.getAttribute("title");
    return html`<button
        class="provatia-button"
        lang=${title === null ? this.locale.language : nothing}
        aria-disabled=${this.readOnly ? "true" : nothing}
        @click=${() => this.#end()}
      >
        ${title ?? this.locale.strings.endAttempt.label}</button
      >${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-end-attempt-interaction",
  ProvatiaEndAttemptInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-end-attempt-interaction": ProvatiaEndAttemptInteraction;
  }
}
