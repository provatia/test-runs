import { FIELD } from "@provatia/tokens/parts/field";
import { css, html, nothing, type PropertyValues } from "lit";

import { INPUT_WIDTH_CHARACTERS } from "../content/shared-css.js";
import { typedDirection } from "../content/typed-direction.js";
import { exposeAria } from "./aria.js";
import { FIELD_STATES } from "./field-interaction.js";
import {
  INLINE_INTERACTION_STYLES,
  placeMessages,
} from "./inline-interaction.js";
import { INTERACTION_STYLES, type Words } from "./interaction-element.js";
import { isNumberField, refusalOfNumber } from "./number-field.js";
import { onRender } from "./on-render.js";
import { charactersIn, TextInteraction } from "./text-interaction.js";
import { VERTICAL_WRITING_STYLES } from "./vertical-writing-styles.js";
import { numberedClass } from "./vocabulary.js";

/** The characters for which a field shows dashes, at most. */
const MAX_DASHES = 20;

/**
 * The field, the dashes, and the room for the characters lie over one
 * another. The dashes follow the text typed, which stands before them unseen,
 * so that they are where it ends in any font and direction. The room is that
 * of as many of the widest letter, up to the width of the page. Dashes that a
 * narrow page or a large text leaves no room for are `cramped`: hidden, with
 * their number in words after the field.
 */
const DASH_STYLES = css`
  .dashed {
    display: grid;
    grid-template-columns: minmax(0, auto);
    max-inline-size: 100%;
  }
  .dashed > * {
    grid-area: 1 / 1;
  }
  /* The words around the field stand on the line of its text. */
  .dashed > .provatia-field-control {
    align-self: baseline;
  }
  .room,
  .dashes {
    /* The border of the field too, which forced colours would show here. */
    padding-inline: calc(
      var(--provatia-semantic-space-inset-control-wide) +
        var(--provatia-semantic-size-border-default)
    );
    overflow: hidden;
    white-space: pre;
  }
  .room,
  .typed,
  .cramped {
    visibility: hidden;
  }
  .dashes {
    display: flex;
    align-items: center;
    inline-size: 0;
    min-inline-size: 100%;
    box-sizing: border-box;
    color: var(--provatia-semantic-color-text-muted);
    pointer-events: none;
    user-select: none;
  }
  .dashes > * {
    flex: none;
  }
`;

/**
 * The text entry interaction: a field in the running text, sized for the
 * characters of the interaction's class `qti-input-width-<n>` of the QTI 3
 * shared vocabulary, or else for its `expected-length`, into which the
 * candidate types the response, as they type it: the keyboard of a phone, which
 * starts a field with a capital, does not here. A number typed for a numeric
 * response is read in the number base `base` declares; the text typed is also
 * reported for the response `string-identifier` names. The field carries the
 * ARIA attributes the interaction declares, each ID reference as the element it
 * names, but its role, and the locale's `answer.label` as its name when they
 * give none. With the `data-length-hint` `dashes`
 * (`conformance/interpretations.md` INT-123), the field shows a dash for each
 * character of an `expected-length` of 1 to 20 that is not typed yet, in the
 * place of its `placeholder-text`, or that length in words where the dashes
 * have no room, and is described by it.
 */
class ProvatiaTextEntryInteraction extends TextInteraction {
  static override styles = [
    INTERACTION_STYLES,
    INLINE_INTERACTION_STYLES,
    FIELD,
    DASH_STYLES,
    VERTICAL_WRITING_STYLES,
  ];

  /** Looks again when the page or its text changes in size. */
  readonly #resizes = new ResizeObserver(() => {
    this.#lookForRoom();
    placeMessages(this);
  });

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#resizes.disconnect();
  }

  /**
   * The text without the white space around it, and with one space for the
   * spaces, tabs, and no-break spaces between two words (INT-121).
   */
  protected override recordedText(typed: string): string {
    return typed.trim().replaceAll(/[ \t\u00A0\u202F]+/g, " ");
  }

  protected override takesDecimal(text: Element, baseType?: string): boolean {
    return super.takesDecimal(text, baseType) || isNumberField(text, baseType);
  }

  protected override refusalOf(typed: readonly string[]): Words | undefined {
    return isNumberField(this.interaction, this.declaration?.baseType)
      ? typed.map(refusalOfNumber).find(Boolean)
      : super.refusalOf(typed);
  }

  protected override describedField(): HTMLElement | null {
    return this.renderRoot.querySelector("input");
  }

  protected override fieldDescriptions(): readonly Element[] {
    return [...this.renderRoot.querySelectorAll("#expected-length")];
  }

  /**
   * The characters for which the field shows dashes, the `expected-length`;
   * `undefined` where it shows none.
   */
  get #dashes(): number | undefined {
    const expected = Number(this.interaction.getAttribute("expected-length"));
    return this.interaction.getAttribute("data-length-hint") === "dashes" &&
      Number.isInteger(expected) &&
      expected >= 1 &&
      expected <= MAX_DASHES
      ? expected
      : undefined;
  }

  /** The `field` with a dash for each of `expected` characters not typed. */
  #dashed(field: unknown, expected: number) {
    const { language, strings } = this.locale;
    const typed = this.texts[0] ?? "";
    const left = Math.max(expected - charactersIn(this.recordedText(typed)), 0);
    return html`<span class="dashed"
        ><span class="room" aria-hidden="true">${"m".repeat(expected)}</span
        >${field}<span part="dashes" class="dashes" aria-hidden="true"
          ><span class="typed">${typed}</span
          ><span class="left">${Array(left).fill("_").join(" ")}</span></span
        ></span
      ><bdi id="expected-length" lang=${language} hidden
        >${strings.counter.characters(expected)}</bdi
      >`;
  }

  /** Says the number of characters where its dashes are cut off. */
  #lookForRoom(): void {
    const dashes = this.renderRoot.querySelector(".dashes");
    const left = this.renderRoot.querySelector(".left");
    const number = this.renderRoot.querySelector("#expected-length");
    if (dashes === null || number === null) {
      return;
    }
    const isCramped =
      left?.textContent !== "" &&
      (dashes.scrollWidth > dashes.clientWidth ||
        dashes.scrollHeight > dashes.clientHeight);
    dashes.classList.toggle("cramped", isCramped);
    number.toggleAttribute("hidden", !isCramped);
  }

  protected override updated(changed: PropertyValues<this>): void {
    super.updated(changed);
    const root = this.getRootNode();
    for (const part of [
      ...(root instanceof ShadowRoot ? [root.host] : []),
      ...this.renderRoot.querySelectorAll(".dashed, .left"),
    ]) {
      this.#resizes.observe(part);
    }
    this.#lookForRoom();
    placeMessages(this);
  }

  protected override render() {
    const length =
      numberedClass(
        this.interaction,
        "qti-input-width-",
        INPUT_WIDTH_CHARACTERS,
      ) ?? this.interaction.getAttribute("expected-length");
    const dashes = this.#dashes;
    const placeholder =
      dashes === undefined
        ? this.interaction.getAttribute("placeholder-text")
        : null;
    const field = html`<input
      part="field"
      class="provatia-field-control"
      type="text"
      dir=${typedDirection(this.texts[0] ?? "")}
      size=${length ?? nothing}
      placeholder=${placeholder ?? nothing}
      aria-labelledby=${this.isNamed ? nothing : "answer-label"}
      spellcheck=${this.checksSpelling() ? "true" : "false"}
      autocorrect=${this.checksSpelling() ? "on" : "off"}
      writingsuggestions="false"
      autocapitalize="off"
      ?readonly=${this.readOnly}
      ${onRender((field) => {
        exposeAria(this.interaction, field, this, FIELD_STATES);
      })}
      .value=${this.texts[0] ?? ""}
      @input=${(event: Event) => {
        const field = event.target as HTMLInputElement;
        this.type(0, field.value);
        this.echo(event, field);
      }}
    />`;
    return html`${this.answerLabelTemplate()}${
      dashes === undefined ? field : this.#dashed(field, dashes)
    }${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-text-entry-interaction",
  ProvatiaTextEntryInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-text-entry-interaction": ProvatiaTextEntryInteraction;
  }
}
