import { MAX_COMMENT_BYTES } from "@provatia/kernel-client";
import { BUTTON } from "@provatia/tokens/parts/button";
import { FIELD } from "@provatia/tokens/parts/field";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { css, html, noChange, nothing, type PropertyValues } from "lit";

import { typedDirection } from "../content/typed-direction.js";
import { SaveCommentEvent } from "../events.js";
import type { LaterStrings } from "../locales/locale.js";
import { TEXT_STYLES } from "./text-styles.js";
import { LaterElement } from "./later-element.js";

/**
 * The candidate's comment on the item on screen: a field showing the
 * comment saved, if any. It asks to save what the field holds, with a
 * `SaveCommentEvent`, as the candidate leaves the field, so that a comment
 * is not lost by going on, and by its control. What the candidate types on
 * while a comment is being saved stays in the field, and is saved in turn. A
 * text longer than the kernel saves, `MAX_COMMENT_BYTES` of
 * `@provatia/kernel-client`, is not sent. A status tells so, or that the
 * comment the field holds is saved or was refused.
 *
 * As the item leaves the screen under the candidate, the host takes what it
 * was not asked to save, by `take`, and before the time ends it has it asked
 * for, by `save`.
 *
 * While `readOnly` is true, as while the attempt is suspended, nothing is
 * changed, and what was typed before is asked for all the same.
 *
 * @example
 * ```ts
 * import { loadLocale } from "@provatia/player-components";
 *
 * const comment = document.createElement("provatia-comment");
 * comment.locale = await loadLocale(["en"]);
 * comment.addEventListener("provatia-save-comment", (event) => {
 *   comment.comment = event.comment;
 * });
 * document.body.append(comment);
 * ```
 */
export class ProvatiaComment extends LaterElement {
  static override properties = {
    comment: { attribute: false },
    refused: { attribute: false },
    readOnly: { attribute: false },
  };

  static override styles = [
    TEXT_STYLES,
    FOCUS,
    BUTTON,
    FIELD,
    css`
      :host {
        color: var(--provatia-semantic-color-text-default);
        font-size: var(--provatia-semantic-font-size-body);
      }
      [part="comment"] {
        display: flex;
        flex-direction: column;
        align-items: start;
        gap: var(--provatia-semantic-space-gap-small);
      }
      textarea {
        inline-size: 100%;
      }
    `,
  ];

  /** The comment the kernel saved on the item, if any. */
  declare comment: string | undefined;

  /**
   * Whether the kernel refused the comment the candidate last asked to
   * save, which the host tells.
   */
  declare refused: boolean;

  /** Whether the comment takes no change. */
  declare readOnly: boolean;

  /**
   * Whether the candidate last asked to save a text longer than the kernel
   * saves, until the field changes.
   */
  #isTooLong = false;
  /** Whether the field holds a text other than the comment saved. */
  #isEdited = false;
  /** The text last asked to save, until the comment saved is another. */
  #asked: string | undefined;

  constructor() {
    super();
    this.comment = undefined;
    this.refused = false;
    this.readOnly = false;
  }

  /**
   * Gives the host what the field holds that it was not asked to save, if
   * anything.
   */
  take(): string | undefined {
    const text = this.#text;
    if (text === (this.#asked ?? this.comment ?? "")) {
      return undefined;
    }
    this.#asked = text;
    return text;
  }

  /**
   * Asks the host to save what the field holds, unless that was asked and
   * not refused, as when the control takes the focus from the field.
   */
  save(): void {
    const text = this.#text;
    if (
      text === undefined ||
      (!this.refused && text === (this.#asked ?? this.comment ?? ""))
    ) {
      return;
    }
    this.#isTooLong = new TextEncoder().encode(text).length > MAX_COMMENT_BYTES;
    this.requestUpdate();
    if (!this.#isTooLong) {
      this.#asked = text;
      this.dispatchEvent(new SaveCommentEvent(text));
    }
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("comment")) {
      this.#asked = undefined;
      this.#isEdited &&= this.#text !== this.comment;
    }
  }

  /** The text in the field, or `undefined` until the field is shown. */
  get #text(): string | undefined {
    return this.renderRoot.querySelector("textarea")?.value;
  }

  /** The status of the comment the candidate last asked to save. */
  #status(strings: LaterStrings["comment"]): string | typeof nothing {
    if (this.#isTooLong) {
      return strings.tooLong;
    }
    if (this.refused) {
      return strings.refused;
    }
    return this.comment === undefined || this.#isEdited
      ? nothing
      : strings.saved;
  }

  protected override render() {
    const locale = this.localeShown;
    if (locale === undefined) {
      return nothing;
    }
    const { language } = locale;
    const strings = locale.strings.later.comment;
    return html`<div part="comment" lang=${language}>
      <label for="comment" class="provatia-field-label">${strings.label}</label>
      <textarea
        id="comment"
        part="field"
        class="provatia-field-control"
        rows="3"
        dir=${typedDirection((this.#isEdited ? this.#text : this.comment) ?? "")}
        ?readonly=${this.readOnly}
        aria-invalid=${this.#isTooLong ? "true" : nothing}
        .value=${this.#isEdited ? noChange : (this.comment ?? "")}
        @input=${(event: InputEvent) => {
          const field = event.currentTarget as HTMLTextAreaElement;
          this.#isTooLong = false;
          this.#isEdited = field.value !== (this.comment ?? "");
          this.requestUpdate();
        }}
        @change=${() => this.save()}
      ></textarea>
      <button
        class="provatia-button"
        part="save"
        aria-disabled=${this.readOnly ? "true" : "false"}
        @click=${() => this.save()}
      >
        ${strings.save}
      </button>
      <p
        role="status"
        class=${this.#isTooLong || this.refused ? "provatia-field-error" : nothing}
      >
        <bdi>${this.#status(strings)}</bdi>
      </p>
    </div>`;
  }
}

customElements.define("provatia-comment", ProvatiaComment);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-comment": ProvatiaComment;
  }
}
