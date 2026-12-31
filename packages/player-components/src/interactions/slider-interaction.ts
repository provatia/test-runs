import { FRAME } from "@provatia/tokens/parts/frame";
import { css, html, nothing } from "lit";

import { responseOf, valuesOf } from "../content/response-values.js";
import { exposeAria } from "./aria.js";
import { booleanAttribute } from "./boolean-attribute.js";
import { FIELD_STATES, FieldInteraction } from "./field-interaction.js";
import { INTERACTION_STYLES } from "./interaction-element.js";
import { onRender } from "./on-render.js";
import { Room } from "./room.js";

/** The keys that move a range, which commit the value it shows. */
const RANGE_KEYS = new Set([
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
  "ArrowUp",
  "End",
  "Home",
  "PageDown",
  "PageUp",
]);

/**
 * The most characters of labels, each with the space after it, that stand
 * under a range on the narrowest screen, 320 CSS pixels wide.
 */
const MAX_SCALE_CHARACTERS = 36;

/**
 * The slider interaction: a range from `lower-bound` to `upper-bound`, of
 * which the candidate chooses a value with the pointer, a touch, or the
 * arrow keys, only at multiples of `step` from the lower bound, of 1 for an
 * integer and of any size for a float where the interaction declares none.
 * The range is laid out horizontally, or vertically from the bottom where
 * `orientation` is `vertical`, from the lower bound in the direction of the
 * text, or from the upper bound where `reverse` is true. A scale names its
 * two ends, and each step where `step-label` asks for it and the labels have
 * room on the narrowest screen, and as they are shown, as QTI 3.0.1, section
 * 5.134.4, takes it for a request. The value chosen is shown over a horizontal
 * range and beside a vertical one, in a place that no value moves; until there
 * is one, the locale's `answer.none` is shown there and announced, while the
 * range shows the lower bound, and a press of a key that moves the range, or of
 * the pointer on it, chooses the value it shows, for which the browser fires no
 * `change` at the lower bound. The range is named by the prompt, or else by the
 * locale's `answer.label`, and carries the ARIA attributes the interaction
 * declares, but its role, each ID reference as the element it names.
 */
class ProvatiaSliderInteraction extends FieldInteraction {
  static override styles = [
    INTERACTION_STYLES,
    FRAME,
    css`
      :host {
        display: block;
      }
      .range {
        display: grid;
        background: var(--provatia-semantic-color-surface-default);
        color: var(--provatia-semantic-color-text-default);
      }
      input {
        display: block;
        inline-size: 100%;
        min-height: var(--provatia-semantic-size-target);
        margin: 0;
        background: transparent;
        accent-color: var(--provatia-semantic-color-action-default);
      }
      output {
        font-weight: var(--provatia-semantic-font-weight-strong);
        font-variant-numeric: tabular-nums;
      }
      /* The ring of the range stays clear of the words over it. */
      [data-orientation="horizontal"] > output {
        margin-block-end: var(--provatia-semantic-space-gap-small);
      }
      output.none {
        color: var(--provatia-semantic-color-text-muted);
        font-weight: var(--provatia-semantic-font-weight-body);
      }
      /* The browser's thumb, some two gaps wide, stops with its middle a gap
         from each end of the range. */
      .scale {
        display: flex;
        padding-inline: var(--provatia-semantic-space-gap-small);
        color: var(--provatia-semantic-color-text-muted);
        font-size: var(--provatia-semantic-font-size-small);
        font-variant-numeric: tabular-nums;
      }
      /* A mark takes no room in the line, so that its middle is its value's
         place. */
      .scale > span {
        display: flex;
        flex-direction: column;
        align-items: center;
        inline-size: var(--provatia-semantic-size-target);
        margin-inline: calc(-0.5 * var(--provatia-semantic-size-target));
        white-space: nowrap;
      }
      .scale > span::before {
        block-size: var(--provatia-semantic-space-gap-small);
        border-inline-start: var(--provatia-semantic-size-border-default) solid;
        content: "";
      }
      /* The labels of the ends start and end where the range does. */
      [data-orientation="horizontal"]
        > .scale
        > :is(:first-child, :last-child) {
        inline-size: calc(2 * var(--provatia-semantic-space-gap-small));
        margin-inline: calc(-1 * var(--provatia-semantic-space-gap-small));
      }
      [data-orientation="horizontal"] > .scale > :first-child {
        align-items: flex-start;
      }
      [data-orientation="horizontal"] > .scale > :last-child {
        align-items: flex-end;
      }
      [data-orientation="horizontal"]
        > .scale
        > :is(:first-child, :last-child)::before {
        margin-inline: var(--provatia-semantic-space-gap-small);
      }
      .range[data-orientation="vertical"] {
        grid-template: 100% / repeat(3, auto);
        justify-content: start;
        align-items: center;
        block-size: calc(6 * var(--provatia-semantic-size-target));
        /* The labels of the ends reach past the range, and its background
           with them. */
        margin-block: calc(-1 * var(--provatia-semantic-space-gap-small));
        padding-block: var(--provatia-semantic-space-gap-small);
      }
      [data-orientation="vertical"] > .provatia-frame {
        block-size: 100%;
      }
      [data-orientation="vertical"] input {
        width: var(--provatia-semantic-size-target);
        height: 100%;
        writing-mode: vertical-lr;
      }
      [data-orientation="vertical"] > .scale {
        flex-direction: column;
        box-sizing: border-box;
        block-size: 100%;
        padding-block: var(--provatia-semantic-space-gap-small);
        padding-inline: 0;
      }
      [data-orientation="vertical"] > .scale > span {
        flex-direction: row;
        gap: var(--provatia-semantic-space-gap-small);
        inline-size: auto;
        block-size: var(--provatia-semantic-size-target);
        margin-block: calc(-0.5 * var(--provatia-semantic-size-target));
        margin-inline: 0;
      }
      [data-orientation="vertical"] > .scale > span::before {
        inline-size: var(--provatia-semantic-space-gap-small);
        block-size: 0;
        border-block-start: var(--provatia-semantic-size-border-default) solid;
        border-inline-start: 0;
      }
      [data-orientation="vertical"] > output {
        order: 1;
        margin-inline-start: var(--provatia-semantic-space-gap-large);
      }
    `,
  ];

  /** The room of the labels of the scale. */
  readonly #room = new Room(this, () => this.#areLabelsApart());
  /** The value the thumb passes, while the candidate moves it. */
  #passed: number | undefined;
  /** The pointer that went down on the range, until it comes up. */
  #pointer: number | undefined;

  /** Whether the response is a float, against an integer. */
  get #isFloat(): boolean {
    return this.declaration?.baseType === "float";
  }

  /**
   * The bound `name`, to which an integer is rounded away from the others, as
   * QTI 3.0.1, sections 5.134.1 and 5.134.2, state.
   */
  #bound(name: "lower-bound" | "upper-bound", fallback: number): number {
    const bound = this.#numberOf(name, fallback);
    return this.#isFloat
      ? bound
      : name === "lower-bound"
        ? Math.floor(bound)
        : Math.ceil(bound);
  }

  /** The number of the attribute `name`, or `fallback` where it has none. */
  #numberOf(name: string, fallback: number): number {
    const value = Number.parseFloat(this.interaction.getAttribute(name) ?? "");
    return Number.isNaN(value) ? fallback : value;
  }

  /** The step, or `undefined` for a float of any value. */
  get #step(): number | undefined {
    const step = this.#numberOf("step", 0);
    return step > 0 ? step : this.#isFloat ? undefined : 1;
  }

  /** Whether the range is laid out vertically. */
  get #isVertical(): boolean {
    return this.interaction.getAttribute("orientation") === "vertical";
  }

  /**
   * The values the scale of the range from `lower` to `upper` names, written
   * with `numbers`, in the order the range runs in, or from the top where it
   * is vertical.
   */
  #marks(lower: number, upper: number, numbers: Intl.NumberFormat): number[] {
    const step = this.#step;
    let marks = [lower, upper];
    if (
      booleanAttribute(this.interaction, "step-label") &&
      step &&
      this.#room.isEnough
    ) {
      const steps = (upper - lower) / step;
      const nearest = Math.round(steps);
      // The quotient of 0.3 and 0.1 falls just short of the 3 steps it is.
      const isWhole = Math.abs(steps - nearest) < 1e-9 * nearest;
      const count = isWhole ? nearest : Math.floor(steps) + 1;
      // Each takes two characters at least, which bounds what is formatted.
      if (2 * (count + 1) <= MAX_SCALE_CHARACTERS) {
        const values = [
          ...Array.from({ length: count }, (_, index) => lower + index * step),
          upper,
        ];
        const characters = values
          .map((value) => numbers.format(value).length + 1)
          .reduce((longest, length) => Math.max(longest, length));
        const haveRoom = (gaps: number) =>
          characters * (gaps + 1) <= MAX_SCALE_CHARACTERS;
        if (haveRoom(count)) {
          marks = values;
          // The last step may stand closer to the upper bound than a step.
          if (!isWhole && !haveRoom(steps / (steps - Math.floor(steps)))) {
            marks.splice(-2, 1);
          }
        }
      }
    }
    return this.#isVertical && !booleanAttribute(this.interaction, "reverse")
      ? marks.toReversed()
      : marks;
  }

  /**
   * Whether each label of the scale stands under the one before it or, on the
   * same line, a space from it at least, some fifth of the line's height.
   */
  #areLabelsApart(): boolean {
    const labels = [...this.renderRoot.querySelectorAll(".scale bdi")].map(
      (label) => label.getBoundingClientRect(),
    );
    return labels.slice(1).every((label, index) => {
      const before = labels[index] ?? label;
      return (
        label.top >= before.bottom ||
        Math.max(label.left - before.right, before.left - label.right) >=
          label.height / 5
      );
    });
  }

  /**
   * The room between two marks of the scale, `share` of the range long: an
   * empty image, whose size its attributes give.
   */
  #gap(share: number) {
    const length = `${String(100 * share)}%`;
    return this.#isVertical
      ? html`<svg width="0" height=${length}></svg>`
      : html`<svg width=${length} height="0"></svg>`;
  }

  /** The value chosen, if any. */
  get #value(): number | undefined {
    const [value] = valuesOf(
      this.response,
      this.#isFloat ? "float" : "integer",
    );
    return typeof value === "number" ? value : undefined;
  }

  /** Records the value of the range as the candidate's and reports it. */
  #choose(input: HTMLInputElement): void {
    this.#passed = undefined;
    const value = Number(input.value);
    this.respond(
      responseOf(
        [this.#isFloat ? value : Math.round(value)],
        this.#isFloat ? "float" : "integer",
        "single",
      ),
    );
  }

  /**
   * Chooses the value `input` shows while there is no response, which no
   * `change` follows when the candidate commits the value shown, as a
   * press of Home or a click of the thumb at the lower bound does.
   */
  #chooseShown(input: HTMLInputElement): void {
    if (!this.readOnly && this.#value === undefined) {
      this.#choose(input);
    }
  }

  /**
   * Gives `input` the value recorded in place of the one it was moved to: by a
   * touch that turned out to scroll the page, and, while the interaction is
   * read-only, as a range has no read-only state of its own, by pointer, key,
   * or assistive technology, also where the move began before.
   */
  #giveWay(input: HTMLInputElement): void {
    this.#passed = undefined;
    input.value = String(this.#value ?? this.#bound("lower-bound", 0));
    this.requestUpdate();
  }

  /**
   * The direction the range runs in: that of the text, or the other where
   * `reverse` is true; a vertical range runs from the bottom unless
   * reversed.
   */
  get #direction(): "ltr" | "rtl" | undefined {
    const isReversed = booleanAttribute(this.interaction, "reverse");
    if (this.#isVertical) {
      return isReversed ? "ltr" : "rtl";
    }
    if (!isReversed) {
      return undefined;
    }
    return getComputedStyle(this).direction === "rtl" ? "ltr" : "rtl";
  }

  protected override describedField(): Element | null {
    return this.renderRoot.querySelector("input");
  }

  protected override render() {
    const lower = this.#bound("lower-bound", 0);
    const upper = this.#bound("upper-bound", lower);
    const step = this.#step;
    const value = this.#value;
    const shown = this.#passed ?? value;
    const { answer } = this.locale.strings;
    // A sum of steps such as 0.1 has digits past those of the step, also
    // where it should be 0.
    const numbers = new Intl.NumberFormat(this.locale.language, {
      maximumFractionDigits: 10,
      signDisplay: "negative",
    });
    return html` ${this.promptTemplate()} ${this.answerLabelTemplate()}
      <div
        class="range"
        data-orientation=${this.#isVertical ? "vertical" : "horizontal"}
      >
        <output
          for="range"
          class=${shown === undefined ? "none" : nothing}
          lang=${this.locale.language}
          ><bdi
            >${shown === undefined ? answer.none : numbers.format(shown)}</bdi
          ></output
        >
        <div class="provatia-frame">
          <input
            id="range"
            part="range"
            type="range"
            min=${lower}
            max=${upper}
            step=${step ?? "any"}
            .value=${String(value ?? lower)}
            dir=${this.#direction ?? nothing}
            aria-orientation=${this.#isVertical ? "vertical" : nothing}
            aria-labelledby=${
              this.isNamed
                ? nothing
                : this.hasPrompt
                  ? "prompt"
                  : "answer-label"
            }
            ${onRender((range) => {
              exposeAria(this.interaction, range, this, FIELD_STATES);
            })}
            aria-readonly=${this.readOnly ? "true" : nothing}
            aria-valuetext=${value === undefined ? answer.none : nothing}
            @input=${(event: Event) => {
              const input = event.currentTarget as HTMLInputElement;
              if (this.readOnly) {
                this.#giveWay(input);
              } else {
                this.#passed = Number(input.value);
                this.requestUpdate();
              }
            }}
            @change=${(event: Event) => {
              const input = event.currentTarget as HTMLInputElement;
              if (this.readOnly) {
                this.#giveWay(input);
              } else if (this.#passed !== undefined) {
                this.#choose(input);
              }
            }}
            @pointercancel=${({ currentTarget, pointerId }: PointerEvent) => {
              // The touch scrolls the page. Chromium has moved the range
              // before, and still sends the change of it.
              if (pointerId === this.#pointer) {
                this.#pointer = undefined;
                this.#giveWay(currentTarget as HTMLInputElement);
              }
            }}
            @pointerdown=${({ pointerId }: PointerEvent) => {
              this.#pointer = pointerId;
            }}
            @pointerup=${({ currentTarget, pointerId }: PointerEvent) => {
              if (pointerId === this.#pointer) {
                this.#chooseShown(currentTarget as HTMLInputElement);
              }
              this.#pointer = undefined;
            }}
            @keyup=${(event: KeyboardEvent) => {
              if (RANGE_KEYS.has(event.key)) {
                this.#chooseShown(event.currentTarget as HTMLInputElement);
              }
            }}
          />
        </div>
        <div
          class="scale"
          dir=${(this.#isVertical ? undefined : this.#direction) ?? nothing}
          aria-hidden="true"
        >
          ${this.#marks(lower, upper, numbers).map(
            (mark, index, marks) =>
              html`${
                  index === 0
                    ? nothing
                    : this.#gap(
                        Math.abs(mark - (marks[index - 1] ?? mark)) /
                          (upper - lower),
                      )
                }<span><bdi>${numbers.format(mark)}</bdi></span>`,
          )}
        </div>
      </div>
      ${this.clearTemplate()} ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-slider-interaction", ProvatiaSliderInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-slider-interaction": ProvatiaSliderInteraction;
  }
}
