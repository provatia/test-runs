import { BUTTON } from "@provatia/tokens/parts/button";
import { FIELD } from "@provatia/tokens/parts/field";
import { css, html, nothing, type PropertyValues } from "lit";
import { ref } from "lit/directives/ref.js";

import { exposeAria, FIELD_STATES } from "./aria.js";
import { INTERACTION_STYLES } from "./interaction-element.js";
import { charactersIn, TextInteraction } from "./text-interaction.js";
import { textOfXhtml, xhtmlOf } from "./text-response.js";
import { VERTICAL_WRITING_STYLES } from "./vertical-writing-styles.js";
import { numberedClass } from "./vocabulary.js";
import type { WrittenAnswerEditing } from "./written-answer-editing.js";

/**
 * The lines of a field whose content gives none: room for a paragraph where
 * there is one field, and for a sentence or two in each of several.
 */
const LINES = 8;
const LINES_OF_SEVERAL = 3;

/** How long typing pauses before the count is announced. */
const ANNOUNCEMENT_PAUSE_MILLISECONDS = 1000;

/** The words of `text`: what stands between spaces and line breaks. */
function wordsIn(text: string): number {
  return text.split(/\s+/u).filter((word) => word !== "").length;
}

/**
 * `text`, a count, with its first `count` in an element of its own, which
 * shows its figures in one width.
 */
function withFigure(text: string, count: number) {
  const figure = String(count);
  const at = text.indexOf(figure);
  return at === -1
    ? text
    : html`${text.slice(0, at)}<span class="figure">${figure}</span
        >${text.slice(at + figure.length)}`;
}

/**
 * The extended text interaction: a field of several lines, as many as the
 * interaction's class `qti-height-lines-<n>` of the QTI 3 shared
 * vocabulary names, or else `expected-lines`, into which the candidate
 * types the response, line breaks included. Bound to a container, it
 * offers a field for each string `max-strings` allows, or `min-strings`
 * asks for; without `max-strings`, which sets no limit, it offers one
 * field more than the strings typed. A field of the format `preformatted`
 * shows its text in a font whose characters keep their widths. Text of
 * white space alone is no response in any format, as the QTI 3.0.1
 * information model, section 8.42, asks of plain and preformatted text,
 * and text of the format `xhtml` is recorded as the XHTML its paragraphs
 * and line breaks mark up. A response that is only read, as in a review or by
 * a marker, is shown as text of the page, or as the locale's `answer.none`
 * where there is none; a field closed while the attempt is suspended stays a
 * field, so that the page stands still.
 * The fields of a container form a group, named by the prompt, and each is named by
 * the locale's `answer.label` and its number; a single field is named by
 * the prompt, or else by `answer.label`, and carries the ARIA attributes
 * the interaction declares, but its role, each ID reference as the element
 * it names.
 *
 * An interaction of the class `qti-counter-down` shows beneath each field how
 * many characters of its `expected-length` remain, and past it how many it
 * is over; one of the class `qti-counter-up`, or of `qti-counter-down`
 * without an `expected-length`, how many are typed, or how many words where
 * its `data-counter-unit` is `words`. A character is one the candidate sees,
 * as the shared vocabulary, section 1.2.3.2, counts the text of the markup
 * alone; a line break is none. The count describes its field, is announced
 * once the typing has paused for a second, and is hidden and shown again by a
 * press on it.
 *
 * An interaction whose `data-clipboard` is `interaction` keeps its written
 * answer in its box, with the controls and keys of
 * {@link WrittenAnswerEditing} above its fields, which load with it; its
 * fields take no typing until they have.
 */
class ProvatiaExtendedTextInteraction extends TextInteraction {
  static override styles = [
    INTERACTION_STYLES,
    BUTTON,
    FIELD,
    VERTICAL_WRITING_STYLES,
    css`
      :host {
        display: block;
      }
      .fields {
        display: grid;
        gap: var(--provatia-semantic-space-gap-small);
      }
      [part="field"] {
        inline-size: 100%;
      }
      .given {
        overflow-wrap: anywhere;
        white-space: pre-wrap;
      }
      .none {
        color: var(--provatia-semantic-color-text-muted);
      }
      .preformatted {
        font-family: var(--provatia-semantic-font-family-code);
      }
      .counter {
        display: flex;
        justify-content: flex-end;
      }
      [part="counter"] {
        font-weight: var(--provatia-semantic-font-weight-body);
        font-size: var(--provatia-semantic-font-size-small);
      }
      .figure {
        font-variant-numeric: tabular-nums;
      }
      .editing {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
        margin-block-end: var(--provatia-semantic-space-gap-small);
      }
      .announcement {
        position: absolute;
        width: var(--provatia-semantic-size-border-default);
        height: var(--provatia-semantic-size-border-default);
        overflow: hidden;
        clip-path: inset(50%);
        white-space: nowrap;
      }
    `,
  ];

  /**
   * Whether the response has been open to change since the component was
   * created: it is only read until then.
   */
  #wasOpen = false;
  /** Whether the candidate has hidden the count. */
  #isCountHidden = false;
  /** The count the live region announces last. */
  #announcement = "";
  /** The timer of the announcement that waits for the typing to pause. */
  #announcing: ReturnType<typeof setTimeout> | undefined;
  /** The editing of an answer kept in its box, once it has loaded. */
  #editing: WrittenAnswerEditing | undefined;
  #editingLoad: Promise<void> | undefined;

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    clearTimeout(this.#announcing);
  }
  /**
   * Completes once the editing of an answer kept in its box has loaded and
   * the controls are shown, so that the item is complete with them.
   */
  protected override async getUpdateComplete(): Promise<boolean> {
    const isComplete = await super.getUpdateComplete();
    if (this.#editingLoad === undefined || this.#editing !== undefined) {
      return isComplete;
    }
    await this.#editingLoad;
    return super.getUpdateComplete();
  }

  /** Renders the prompt as a child of the component, which a slot shows. */
  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    this.#wasOpen ||= !this.readOnly;
    if (this.#keepsText && this.#wasOpen) {
      this.#editingLoad ??= import("./written-answer-editing.js")
        .then(({ WrittenAnswerEditing }) => WrittenAnswerEditing.of(this))
        .then(
          (editing) => {
            this.#editing = editing;
            this.requestUpdate();
          },
          // A box whose editing does not load takes no typing, so that no
          // text enters it from outside; the next update asks again.
          () => {
            this.#editingLoad = undefined;
          },
        );
    }
    if (changed.has("interaction") || changed.has("context")) {
      this.replaceChildren(...this.promptContent());
      if (this.#isGroup) {
        this.groupHost("group");
      }
    }
  }

  /** Whether the interaction keeps its written answer in its box. */
  get #keepsText(): boolean {
    return this.interaction.getAttribute("data-clipboard") === "interaction";
  }

  /** Whether the interaction marks its text up in XHTML. */
  get #isXhtml(): boolean {
    return this.interaction.getAttribute("format") === "xhtml";
  }

  /**
   * Text of white space alone recorded as no text, and the text of the
   * format `xhtml` as the XHTML it marks up.
   */
  protected override recordedText(typed: string): string {
    if (typed.trim() === "") {
      return "";
    }
    return this.#isXhtml ? xhtmlOf(typed) : typed;
  }

  /** The text of a string of XHTML for the format `xhtml`. */
  protected override shownText(recorded: string): string {
    return this.#isXhtml ? textOfXhtml(recorded) : recorded;
  }

  /** The `max-strings` of an interaction bound to a container, if declared. */
  get #maxStrings(): number | undefined {
    const declared = this.interaction.getAttribute("max-strings");
    return declared === null ? undefined : Number(declared);
  }

  /** Whether the interaction is bound to a container of strings. */
  get #isContainer(): boolean {
    const cardinality = this.declaration?.cardinality;
    return cardinality === "multiple" || cardinality === "ordered";
  }

  /**
   * Whether the fields form a group: those of a container, which may
   * number more than one.
   */
  get #isGroup(): boolean {
    return (
      this.#isContainer &&
      (this.#maxStrings === undefined || this.#fieldCount > 1)
    );
  }

  /**
   * How many strings the candidate is offered fields for: one for a single
   * string; for a container, those `max-strings` allows, or else one more
   * than the fields up to the last one typed in, and at least `min-strings`;
   * and for one that is only read, those that hold a string.
   */
  get #fieldCount(): number {
    if (!this.#isContainer) {
      return 1;
    }
    const typed = this.texts.findLastIndex((text) => text !== "") + 1;
    if (!this.#wasOpen) {
      return Math.max(1, typed);
    }
    return Math.max(
      1,
      this.#maxStrings ?? typed + 1,
      Number(this.interaction.getAttribute("min-strings") ?? 0),
    );
  }

  /** The single field, which carries the interaction's ARIA attributes. */
  protected override describedField(): Element | null {
    return this.#isGroup ? null : this.renderRoot.querySelector("textarea");
  }

  /** The count beneath the single field, while it shows. */
  protected override fieldDescriptions(): readonly Element[] {
    const counter = this.#isCountHidden
      ? null
      : this.renderRoot.querySelector("#counter-0");
    return counter === null ? [] : [counter];
  }

  /**
   * The characters the interaction counts down from, its `expected-length`,
   * where it counts down; `undefined` where it counts up, and `null` where
   * it counts nothing.
   */
  get #countdown(): number | null | undefined {
    const classes = this.interaction.classList;
    const expected = Number(this.interaction.getAttribute("expected-length"));
    if (classes.contains("qti-counter-down")) {
      return Number.isInteger(expected) && expected > 0 ? expected : undefined;
    }
    return classes.contains("qti-counter-up") ? undefined : null;
  }

  /** The count of `text`, as the counter shows it, and its number. */
  #countOf(text: string): readonly [string, number] {
    const strings = this.locale.strings.counter;
    const countdown = this.#countdown;
    if (typeof countdown === "number") {
      const left = countdown - charactersIn(text);
      return left < 0
        ? [strings.over(-left), -left]
        : [strings.left(left), left];
    }
    if (this.interaction.getAttribute("data-counter-unit") === "words") {
      const words = wordsIn(text);
      return [strings.words(words), words];
    }
    const characters = charactersIn(text);
    return [strings.characters(characters), characters];
  }

  /**
   * Has the live region announce the count of the field at `index` once the
   * typing has paused, while the count shows.
   */
  #announceLater(index: number): void {
    clearTimeout(this.#announcing);
    if (this.#countdown === null || this.#isCountHidden) {
      return;
    }
    this.#announcing = setTimeout(() => {
      [this.#announcement] = this.#countOf(this.texts[index] ?? "");
      this.requestUpdate();
    }, ANNOUNCEMENT_PAUSE_MILLISECONDS);
  }

  /** The count beneath the field at `index`, or the control that shows it. */
  #counter(index: number) {
    const { language, strings } = this.locale;
    const isHidden = this.#isCountHidden;
    const action = isHidden ? strings.counter.show : strings.counter.hide;
    return html`<div class="counter">
      <button
        id=${`counter-${String(index)}`}
        part="counter"
        class="provatia-button"
        data-variant="text"
        lang=${language}
        title=${action}
        @click=${() => {
          this.#isCountHidden = !isHidden;
          clearTimeout(this.#announcing);
          this.#announcement = "";
          this.requestUpdate();
        }}
      >
        <span
          >${
            isHidden
              ? action
              : withFigure(...this.#countOf(this.texts[index] ?? ""))
          }</span
        >
      </button>
    </div>`;
  }

  /**
   * The string `text` of a response that is only read, named by the element
   * `labeledBy` and in the typeface of the class `typeface`.
   */
  #answer(text: string, labeledBy: unknown, typeface: string) {
    const { language, strings } = this.locale;
    const isGiven = text !== "";
    return html`<div part="answer" role="group" aria-labelledby=${labeledBy}>
      <span
        class=${isGiven ? `given ${typeface}` : "none"}
        lang=${isGiven ? nothing : language}
        >${isGiven ? text : strings.answer.none}</span
      >
    </div>`;
  }

  protected override render() {
    const count = this.#fieldCount;
    const isGroup = this.#isGroup;
    const lines =
      numberedClass(this.interaction, "qti-height-lines-", [3, 6, 15]) ??
      this.interaction.getAttribute("expected-lines");
    const typeface =
      this.interaction.getAttribute("format") === "preformatted"
        ? "preformatted"
        : "";
    const { language, strings } = this.locale;
    const counts = this.#countdown !== null;
    const labels = isGroup
      ? Array.from(
          { length: count },
          (_, index) => `${strings.answer.label} ${String(index + 1)}`,
        )
      : [strings.answer.label];
    return html` ${this.promptTemplate()}
      ${labels.map(
        (label, index) =>
          html`<span
            id=${`answer-label-${String(index)}`}
            lang=${language}
            hidden
            >${label}</span
          >`,
      )}
      ${this.#wasOpen ? (this.#editing?.controls() ?? nothing) : nothing}
      <div class="fields">
        ${Array.from({ length: count }, (_, index) => {
          const labeledBy = isGroup
            ? `answer-label-${String(index)}`
            : this.isNamed
              ? nothing
              : this.hasPrompt
                ? "prompt"
                : "answer-label-0";
          if (!this.#wasOpen) {
            return this.#answer(this.texts[index] ?? "", labeledBy, typeface);
          }
          return html`<textarea
              part="field"
              class="provatia-field-control ${typeface}"
              rows=${lines ?? (isGroup ? LINES_OF_SEVERAL : LINES)}
              placeholder=${
                this.interaction.getAttribute("placeholder-text") ?? nothing
              }
              aria-labelledby=${labeledBy}
              aria-describedby=${
                isGroup && counts && !this.#isCountHidden
                  ? `counter-${String(index)}`
                  : nothing
              }
              spellcheck=${this.checksSpelling() ? "true" : "false"}
              autocorrect=${this.checksSpelling() ? "on" : "off"}
              ?readonly=${
                this.readOnly ||
                (this.#keepsText && this.#editing === undefined)
              }
              ${ref((field) => {
                if (field !== undefined && !isGroup) {
                  exposeAria(this.interaction, field, this, FIELD_STATES);
                }
              })}
              .value=${this.texts[index] ?? ""}
              @input=${(event: Event) => {
                const field = event.target as HTMLTextAreaElement;
                this.type(index, field.value);
                this.echo(event, field);
                this.#announceLater(index);
              }}
            ></textarea>
            ${counts ? this.#counter(index) : nothing}`;
        })}
      </div>
      ${
        counts && this.#wasOpen
          ? html`<span class="announcement" role="status" lang=${language}
              >${this.#announcement}</span
            >`
          : nothing
      }
      ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-extended-text-interaction",
  ProvatiaExtendedTextInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-extended-text-interaction": ProvatiaExtendedTextInteraction;
  }
}
