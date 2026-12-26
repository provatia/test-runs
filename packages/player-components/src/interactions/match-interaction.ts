import { MARK } from "@provatia/tokens/parts/mark";
import { PICK } from "@provatia/tokens/parts/pick";
import { css, html, nothing } from "lit";
import { ref } from "lit/directives/ref.js";

import { CHOICE_STATES, exposeAria, SELECTION_STATES } from "./aria.js";
import { arrowed } from "./arrow-keys.js";
import { associable, type Associable, Associations } from "./associations.js";
import { CHOICES_POSITION_STYLES } from "./choices-position-styles.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { Room } from "./room.js";
import { slotted, slottedContent } from "./slotted.js";

/**
 * The match interaction: the candidate matches choices of its first set,
 * the sources, with choices of its second, the targets. Each source is a
 * group of a row of its own, holding a control for each target. A source that
 * takes one match is answered as a question with one answer is: its controls
 * are radio buttons, and the target pressed takes the place of the one before
 * it. One that takes several has a control for each match, which makes it and
 * undoes it. A match that the interaction does not take, by its
 * `max-associations`, the `match-max` of a choice, or a match group (INT-030),
 * is refused with the reason, and its control marked `aria-disabled`.
 *
 * Of the class `qti-match-tabular`, the interaction is a table while it has
 * the {@link Room}: the targets are its headings, but where the class
 * `qti-header-hidden` leaves them to a screen reader and the read-aloud, and
 * `data-first-column-header` heads the sources. The groups and the controls
 * stay what they are, each named as in a row, since a control in a cell of an
 * HTML table is reached and announced differently by each screen reader, as
 * section 1.2.8.2 of the QTI 3 shared vocabulary warns. Elsewhere a source
 * stands above its controls, or on the side that `qti-choices-<side>` names.
 */
class ProvatiaMatchInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    MARK,
    PICK,
    CHOICES_POSITION_STYLES,
    css`
      :host {
        display: block;
      }
      .rows {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .row > .source {
        margin-block-end: var(--provatia-semantic-space-gap-small);
        font-weight: var(--provatia-semantic-font-weight-strong);
      }
      /* A long source leaves its controls their place beside it. */
      :host(:is(.qti-choices-left, .qti-choices-right)) .choices {
        flex: 1 1 calc(var(--provatia-semantic-size-column) / 2);
      }
      .targets {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
      }
      .cell {
        display: contents;
      }
      /* No narrower than its longest words, by which it is seen to have no
         room. */
      .table {
        display: table;
        isolation: isolate;
        inline-size: 100%;
        border-spacing: 0;
        overflow-wrap: normal;
      }
      .table > * {
        display: table-row;
      }
      .table .targets {
        display: contents;
      }
      .table :is(.heading, .source, .cell) {
        display: table-cell;
        padding-block: var(--provatia-semantic-space-gap-small);
        padding-inline: var(--provatia-semantic-space-inset-control);
        border-block-end: var(--provatia-semantic-size-border-default) solid
          var(--provatia-semantic-color-border-subtle);
        vertical-align: middle;
      }
      .heading {
        background: var(--provatia-semantic-color-surface-default);
        font-weight: var(--provatia-semantic-font-weight-strong);
      }
      /* In sight as the rows go by, on a screen of which they leave enough. */
      @media (height >= 30rem) {
        .low > .heading {
          position: sticky;
          z-index: 1;
          inset-block-start: calc(
            var(--provatia-component-item-covered-top) /
              var(--provatia-component-item-zoom)
          );
        }
      }
      .table .source {
        min-inline-size: calc(0.75 * var(--provatia-semantic-size-column));
        font-weight: inherit;
      }
      .table :is(.source, .heading:first-child) {
        padding-inline-start: 0;
      }
      .table :is(.cell, .heading:not(:first-child)) {
        text-align: center;
      }
      /* The whole of a cell presses its control. */
      .table .cell {
        position: relative;
      }
      .table .provatia-pick::before {
        position: absolute;
        inset: 0;
        content: "";
      }
      /* The mark says what is chosen, and an edge where the pointer is. */
      .table .provatia-pick {
        /* Not relative, as the shared style makes a chosen one in forced
           colours: the press area above fills the cell. */
        position: static;
        display: inline-grid;
        place-items: center;
        /* Clear of the headings that stay in sight, of three lines at the most.
           The height of the control is for Firefox, which does not scroll to
           one that is in sight in part (PresShell.cpp, ComputeNeedToScroll). */
        scroll-margin-block-start: calc(
          3lh + 2 * var(--provatia-semantic-space-gap-small) +
            var(--provatia-semantic-size-border-default) +
            var(--provatia-semantic-size-target)
        );
        padding: 0;
        border-color: transparent;
        background: none;
        box-shadow: none;
      }
      .table .provatia-pick::after {
        content: none;
      }
      @media (hover: hover) {
        .table .provatia-pick:hover {
          border-color: var(--provatia-semantic-color-text-default);
        }
      }
    `,
  ];

  #sources: readonly Associable[] = [];
  #targets: readonly Associable[] = [];
  /** The room of the table that the content asks for, if it does. */
  #room: Room | undefined;

  /** Renders the content of each target for the row of each source. */
  protected override renderContent(): void {
    const [sources = [], targets = []] = [...this.interaction.children]
      .filter((child) => child.localName === "qti-simple-match-set")
      .map((set) =>
        [...set.children]
          .filter((child) => child.localName === "qti-simple-associable-choice")
          .map((choice) => associable(this, choice)),
      );
    this.#sources = sources;
    this.#targets = targets;
    const heading = this.interaction.getAttribute("data-first-column-header");
    if (this.interaction.classList.contains("qti-match-tabular")) {
      this.#room = new Room(this, ".room", () => this.#keepHeadings());
    }
    this.replaceChildren(
      ...this.promptContent(),
      ...(heading === null
        ? []
        : [slotted("span", "source-heading", new Text(heading))]),
      ...sources.flatMap((source, row) => [
        this.#content(source, `source-${String(row)}`, true),
        ...targets.map((target, column) =>
          this.#content(
            target,
            `target-${String(row)}-${String(column)}`,
            row === 0,
          ),
        ),
      ]),
    );
    this.groupHost("group");
  }

  /**
   * The rendering of the content of `choice` for the slot `name`, as
   * {@link slottedContent} renders it, with the choice's `id` where
   * `isFirst`: a target, shown in every row, takes it in the first.
   */
  #content(choice: Associable, name: string, isFirst: boolean): HTMLElement {
    return slottedContent(
      "span",
      name,
      this.context.renderChildren(choice.element),
      choice.element,
      isFirst,
    );
  }

  /** The matches made, directed from a source to a target. */
  get #associations(): Associations {
    return Associations.of(this, "directedPair", [
      ...this.#sources,
      ...this.#targets,
    ]);
  }

  /**
   * Whether the sources compete, for a target or for the last matches that
   * the interaction takes: a match can then stand in the way of another.
   */
  get #areInCompetition(): boolean {
    return [
      this.#associations.most,
      ...this.#targets.map(({ matchMax }) => matchMax),
    ].some((most) => most > 0 && most < this.#sources.length);
  }

  /**
   * Answers the press of `target` in the row of `source`, unless the
   * interaction is read-only: matches the two, or undoes their match. A source
   * that takes one match keeps it, as a radio button keeps its choice from who
   * presses twice, unless it could be in the way of another source's.
   */
  #press(source: Associable, target: Associable): void {
    if (this.readOnly) {
      return;
    }
    const associations = this.#associations;
    const isMatched = associations.has(source, target);
    const refusal = isMatched
      ? undefined
      : associations.refusalOf(source, target, source);
    if (refusal !== undefined) {
      this.refuse(refusal);
    } else if (!isMatched) {
      this.respond(associations.with(source, target, source).response());
    } else if (source.matchMax === 1 && !this.#areInCompetition) {
      // The match shown, as the default its author gave, becomes the
      // candidate's own.
      this.respond(associations.response());
    } else {
      this.respond(
        associations
          .without(
            ([from, to]) =>
              from === source.identifier && to === target.identifier,
          )
          .response(),
      );
    }
  }

  /**
   * Answers an arrow key pressed on a radio button of a row: moves the focus to
   * the next or the previous, and presses it, unless the sources compete. On
   * its way to a target it would then be refused those that other sources hold,
   * and the space bar that a candidate presses there would undo the match.
   */
  #arrow(event: KeyboardEvent): void {
    const radio = event.currentTarget as HTMLElement;
    const row = [
      ...(radio
        .closest(".row")
        ?.querySelectorAll<HTMLElement>(".provatia-pick") ?? []),
    ];
    const next = arrowed(event, row, radio);
    if (!this.#areInCompetition) {
      next?.click();
    }
    next?.focus();
  }

  /**
   * Keeps the headings in sight as the rows go by where the margin by which a
   * control is scrolled into view holds both them and the control: higher ones
   * would hide one that takes the focus (WCAG 2.2, success criterion 2.4.11).
   */
  #keepHeadings(): void {
    const headings = this.renderRoot.querySelector(".table > :first-child");
    const control = this.renderRoot.querySelector(".table .provatia-pick");
    if (headings !== null && control !== null) {
      headings.classList.toggle(
        "low",
        headings.clientHeight + control.clientHeight <=
          parseFloat(getComputedStyle(control).scrollMarginTop),
      );
    }
  }

  /**
   * The headings of the table: what the first row holds of each target
   * elsewhere, with its `id` and its cards.
   */
  #headings() {
    const isHidden = this.interaction.classList.contains("qti-header-hidden");
    return html`<div class=${isHidden ? "told" : ""}>
      <div class="heading"><slot name="source-heading"></slot></div>
      ${this.#targets.map(
        (_, column) =>
          html`<div id=${`heading-${String(column)}`} class="heading">
            <slot name=${`target-0-${String(column)}`}></slot>
          </div>`,
      )}
    </div>`;
  }

  protected override render() {
    const associations = this.#associations;
    const isReplaced =
      !this.#areInCompetition &&
      this.#sources.some(({ matchMax }) => matchMax === 1);
    const statesOfRow = this.readOnly ? SELECTION_STATES : CHOICE_STATES;
    const isTable = this.#room?.isEnough ?? false;
    return html` ${this.promptTemplate()}
      <div class="room">
        <div
          class=${isTable ? "table" : "rows"}
          role=${isTable ? "none" : nothing}
        >
          ${isTable ? this.#headings() : nothing}
          ${this.#sources.map((source, row) => {
            const label = `source-label-${String(row)}`;
            const name = this.nameOf?.(source.element);
            const isOneOf = source.matchMax === 1;
            const role = isOneOf ? "radio" : isTable ? "checkbox" : undefined;
            const matched = this.#targets.findIndex((target) =>
              associations.has(source, target),
            );
            return html`<div
              class=${isTable ? "row" : "row layout"}
              role=${isOneOf ? "radiogroup" : "group"}
              aria-labelledby=${
                source.element.hasAttribute("aria-label") ? nothing : label
              }
              aria-readonly=${isOneOf && this.readOnly ? "true" : nothing}
              ${ref((group) => {
                if (group !== undefined) {
                  exposeAria(source.element, group, this, statesOfRow);
                }
              })}
            >
              <div
                id=${name ? nothing : label}
                class=${isTable ? "source" : "source choices"}
              >
                <slot name=${`source-${String(row)}`}></slot>
              </div>
              ${name && html`<span id=${label} hidden>${name}</span>`}
              <div class=${isTable ? "targets" : "targets target"}>
                ${this.#targets.map((target, column) => {
                  const isMatched = associations.has(source, target);
                  const isRefused =
                    !isMatched &&
                    associations.refusalOf(source, target, source) !==
                      undefined;
                  const targetName = this.nameOf?.(target.element);
                  return html`<div class="cell">
                    <button
                      class="provatia-pick"
                      data-pair=${`${source.identifier} ${target.identifier}`}
                      aria-label=${targetName ?? nothing}
                      aria-labelledby=${
                        isTable &&
                        targetName === undefined &&
                        !target.element.hasAttribute("aria-label")
                          ? `heading-${String(column)}`
                          : nothing
                      }
                      role=${role ?? nothing}
                      aria-checked=${role ? String(isMatched) : nothing}
                      aria-pressed=${role ? nothing : String(isMatched)}
                      aria-disabled=${
                        isRefused || (this.readOnly && !isOneOf)
                          ? "true"
                          : nothing
                      }
                      tabindex=${
                        isOneOf && column !== Math.max(matched, 0)
                          ? "-1"
                          : nothing
                      }
                      ${ref((button) => {
                        if (button !== undefined) {
                          exposeAria(
                            target.element,
                            button,
                            this,
                            CHOICE_STATES,
                          );
                        }
                      })}
                      @click=${() => this.#press(source, target)}
                      @keydown=${(event: KeyboardEvent) => {
                        if (isOneOf) {
                          this.#arrow(event);
                        }
                      }}
                    >
                      ${
                        isTable
                          ? html`<span class="provatia-mark"></span>`
                          : html`<slot
                              name=${`target-${String(row)}-${String(column)}`}
                            ></slot>`
                      }
                    </button>
                  </div>`;
                })}
              </div>
            </div>`;
          })}
        </div>
      </div>
      ${isReplaced ? this.clearTemplate(() => this.response) : nothing}
      ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-match-interaction", ProvatiaMatchInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-match-interaction": ProvatiaMatchInteraction;
  }
}
