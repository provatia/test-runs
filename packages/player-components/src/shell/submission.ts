import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { ignoreSecondPress } from "@provatia/tokens/presses";
import { css, html, nothing, type PropertyValues } from "lit";

import { declaredLanguage } from "../accessibility/languages.js";
import { withoutGrants } from "../content/content-changes.js";
import { qtiElement } from "../content/content-document.js";
import { SubmitItemEvent } from "../events.js";
import { textAlternativeOf } from "../interactions/text-alternative.js";
import { LaterElement } from "./later-element.js";
import { TEXT_STYLES } from "./text-styles.js";

/** The feedback that stands in the question, where its author placed it. */
const FEEDBACK = "qti-feedback-block, qti-feedback-inline";

/**
 * The control by which a candidate has their answer to the question on screen
 * checked, in a test part that submits each item, while a check can show them
 * something: it dispatches a `SubmitItemEvent`, and says how many checks are
 * left, and once there is none that the answer is final. The control then
 * stays, so that it keeps the focus.
 *
 * A status says that the answer was checked, until it changes, or that the one
 * before it was, where the candidate changed it meanwhile, and has a
 * screen reader hear the feedback that each submission the host counts brought
 * into the question, as after a hint. Modal feedback is told by its dialog.
 * An item without a question to check has the status alone.
 *
 * @example
 * ```ts
 * import type { ItemView } from "@provatia/kernel-client";
 * import { loadLocale } from "@provatia/player-components";
 *
 * declare const view: ItemView;
 *
 * const submission = document.createElement("provatia-submission");
 * submission.locale = await loadLocale(["en"]);
 * submission.markup = view.markup;
 * submission.shows = view.submission_shows;
 * submission.left = view.submissions_left;
 * submission.isClosed = view.item_state === "closed";
 * document.querySelector("provatia-item")?.append(submission);
 * ```
 */
export class ProvatiaSubmission extends LaterElement {
  static override properties = {
    markup: { attribute: false },
    submissions: { attribute: false },
    asks: { attribute: false },
    shows: { attribute: false },
    left: { attribute: false },
    isClosed: { attribute: false },
    isChecked: { attribute: false },
    isCheckedBefore: { attribute: false },
    busy: { attribute: false },
  };

  static override styles = [
    TEXT_STYLES,
    FOCUS,
    BUTTON,
    css`
      :host {
        position: relative;
        color: var(--provatia-semantic-color-text-default);
        font-size: var(--provatia-semantic-font-size-body);
      }
      [part="submission"] {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-small)
          var(--provatia-semantic-space-gap-medium);
        margin-block-start: var(--provatia-semantic-space-gap-large);
      }
      #left {
        color: var(--provatia-semantic-color-text-muted);
      }
      .told {
        position: absolute;
        width: var(--provatia-semantic-size-border-default);
        height: var(--provatia-semantic-size-border-default);
        overflow: hidden;
        clip-path: inset(50%);
      }
    `,
  ];

  /** The markup of the item as presented, a `qti-assessment-item` document. */
  declare markup: string | undefined;

  /** How often the candidate has submitted an item, as the host counts it. */
  declare submissions: number;

  /** Whether the item holds a question to check. */
  declare asks: boolean;

  /** Whether a check can show the candidate something. */
  declare shows: boolean;

  /** How many more submissions count, where the item view limits them. */
  declare left: number | undefined;

  /** Whether the item takes no more answers. */
  declare isClosed: boolean;

  /** Whether the answer that stands is the one last checked. */
  declare isChecked: boolean;

  /** Whether the last check was of the answer before the one that stands. */
  declare isCheckedBefore: boolean;

  /** Whether no check can be asked for now, as while one is under way. */
  declare busy: boolean;

  /** The feedback of the item as of the last submission told of. */
  #known: ReadonlySet<string> = new Set();
  /** The feedback that the last submission brought, in words. */
  #told = "";
  /** The language that the item states, if any. */
  #language: string | undefined;

  constructor() {
    super();
    this.markup = undefined;
    this.submissions = 0;
    this.asks = false;
    this.shows = false;
    this.left = undefined;
    this.isClosed = false;
    this.isChecked = false;
    this.isCheckedBefore = false;
    this.busy = false;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("isChecked") && !this.isChecked) {
      // Left in place, it would be heard once more.
      this.#told = "";
    }
    if (!changed.has("submissions") || this.markup === undefined) {
      return;
    }
    const item = qtiElement(this.markup, "qti-assessment-item", "the markup");
    const shown = new Map(
      Array.from(item.querySelectorAll(FEEDBACK), (feedback) => [
        withoutGrants(feedback.outerHTML),
        feedback,
      ]),
    );
    const known = this.#known;
    this.#known = new Set(shown.keys());
    this.#language = declaredLanguage(item);
    this.#told = "";
    if (this.hasUpdated) {
      // It never rejects.
      void this.#tell(
        [...shown]
          .filter(([markup]) => !known.has(markup))
          .map(([, feedback]) => feedback),
      );
    }
  }

  /** Has a screen reader hear `feedback`. */
  async #tell(feedback: readonly Element[]): Promise<void> {
    const outermost = feedback.filter(
      (one) => !feedback.some((other) => other !== one && other.contains(one)),
    );
    if (outermost.length > 0) {
      const wordsOf = await import("../interactions/formula-names.js").then(
        ({ saidOf }) => saidOf,
        () => (one: Element) => textAlternativeOf(one),
      );
      this.#told = outermost.map((one) => wordsOf(one, this)).join(" ");
      this.requestUpdate();
    }
  }

  #check(button: HTMLElement): void {
    // Safari gives the focus to no button that is clicked.
    button.focus();
    if (!this.busy && !this.isClosed) {
      this.dispatchEvent(new SubmitItemEvent());
      ignoreSecondPress();
    }
  }

  protected override render() {
    const locale = this.localeShown;
    if (locale === undefined) {
      return nothing;
    }
    const { language } = locale;
    const strings = locale.strings.later.submission;
    const { left } = this;
    const says = !this.asks
      ? undefined
      : this.isClosed
        ? strings.final
        : left === undefined || !this.shows
          ? undefined
          : left === 1
            ? strings.last
            : strings.left(left);
    return html`<div part="submission" lang=${language}>
      ${
        this.asks && this.shows
          ? html`<button
              part="check-answer"
              class="provatia-button"
              aria-describedby=${says === undefined ? nothing : "left"}
              aria-disabled=${this.busy || this.isClosed ? "true" : nothing}
              @click=${({ currentTarget }: Event) =>
                this.#check(currentTarget as HTMLElement)}
            >
              ${strings.check}
            </button>`
          : nothing
      }
      ${says === undefined ? nothing : html`<p id="left">${says}</p>`}
      <p role="status">
        ${
          this.isChecked
            ? strings.checked
            : this.isCheckedBefore
              ? strings.checkedBefore
              : nothing
        }
        <span class="told">
          <span lang=${this.#language ?? nothing}>${this.#told}</span>
          ${this.isChecked || this.isCheckedBefore ? says : nothing}
        </span>
      </p>
    </div>`;
  }
}

customElements.define("provatia-submission", ProvatiaSubmission);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-submission": ProvatiaSubmission;
  }
}
