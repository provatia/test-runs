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
 * screen reader hear the feedback in the question after each submission the
 * host counts: all of it after a check, and what a hint brought after a hint,
 * and, once the item takes no more answers, that the answer is final. Where a
 * pause of the test came before a submission, it says that nothing came of it.
 * Modal feedback is told by its dialog. An item without a question to check has
 * the status alone. An answer that was checked is not checked again before it
 * changes, which would use up a try for the same feedback, but in an adaptive
 * item, whose next step may need it.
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
    checked: { attribute: false },
    isOvertaken: { attribute: false },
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

  /**
   * Which answer was checked last, where the candidate has not changed it since
   * the check was told: the one that stands, or the one they had before they
   * changed it while it was checked.
   */
  declare checked: "standing" | "former" | undefined;

  /** Whether a pause of the test came before the submission asked for last. */
  declare isOvertaken: boolean;

  /** Whether no check can be asked for now, as while one is under way. */
  declare busy: boolean;

  /** The feedback of the item as of the last submission told of. */
  #known: ReadonlySet<string> = new Set();
  /** The feedback that the last submission brought, in words. */
  #told = "";
  /** Whether those words are on their way. */
  #isTelling = false;
  /** Whether the item is adaptive, as of the last submission told of. */
  #isAdaptive = false;
  /** The language that the item states, if any. */
  #language: string | undefined;
  /** Whether the control asked for the submission under way. */
  #isChecking = false;
  /** What is told of the submission that a pause came before. */
  #overtaken: "notChecked" | "notDone" = "notDone";
  /** Whether the item was closed while it was shown. */
  #isClosedHere = false;

  constructor() {
    super();
    this.markup = undefined;
    this.submissions = 0;
    this.asks = false;
    this.shows = false;
    this.left = undefined;
    this.isClosed = false;
    this.checked = undefined;
    this.isOvertaken = false;
    this.busy = false;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    const isOfCheck = this.checked !== undefined;
    const isNews = changed.has("checked");
    if (changed.has("isClosed")) {
      this.#isClosedHere = this.hasUpdated && this.isClosed;
    }
    if (changed.has("isOvertaken") && this.isOvertaken) {
      this.#overtaken = this.#isChecking ? "notChecked" : "notDone";
    }
    if (!this.busy) {
      this.#isChecking = false;
    }
    if ((isNews && !isOfCheck) || this.isOvertaken) {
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
    const brought = [...shown.keys()].filter((key) => !this.#known.has(key));
    // A hint may bring what stands there already, as one asked for again.
    const isAllTold = (isNews && isOfCheck) || brought.length === 0;
    this.#known = new Set(shown.keys());
    this.#isAdaptive = item.getAttribute("adaptive") === "true";
    this.#language = declaredLanguage(item);
    this.#told = "";
    if (this.hasUpdated) {
      // It never rejects.
      void this.#tell(
        [...shown]
          .filter(([key]) => isAllTold || brought.includes(key))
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
      this.#isTelling = true;
      const wordsOf = await import("../interactions/formula-names.js").then(
        ({ saidOf }) => saidOf,
        () => (one: Element) => textAlternativeOf(one),
      );
      this.#told = outermost.map((one) => wordsOf(one, this)).join(" ");
      this.#isTelling = false;
      this.requestUpdate();
    }
  }

  /** Whether a press of the control has the answer checked. */
  get #isOffered(): boolean {
    return (
      !this.busy &&
      !this.isClosed &&
      (this.checked !== "standing" || this.#isAdaptive)
    );
  }

  #check(button: HTMLElement): void {
    // Safari gives the focus to no button that is clicked.
    button.focus();
    if (this.#isOffered) {
      this.#isChecking = true;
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
        : !this.shows
          ? undefined
          : this.checked === "standing" && !this.#isAdaptive
            ? left === 1
              ? strings.lastAgain
              : strings.again(left)
            : left === undefined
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
              aria-disabled=${this.#isOffered ? nothing : "true"}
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
          this.isOvertaken
            ? strings[this.#overtaken]
            : this.checked === "standing"
              ? strings.checked
              : this.checked === "former"
                ? strings.checkedBefore
                : nothing
        }
        <span class="told">
          <span lang=${this.#language ?? nothing}>${this.#told}</span>
          ${
            // With the feedback, as the status is read whole at each change.
            !this.#isTelling &&
            !this.isOvertaken &&
            (this.checked !== undefined || this.#isClosedHere)
              ? says
              : nothing
          }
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
