import { PICK } from "@provatia/tokens/parts/pick";
import { css, html, nothing } from "lit";
import { ref } from "lit/directives/ref.js";

import { arrowed } from "./activation.js";
import { CHOICE_STATES, exposeAria, SELECTION_STATES } from "./aria.js";
import { associable, type Associable, Associations } from "./associations.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { slottedContent } from "./slotted.js";

/**
 * The match interaction: the candidate matches choices of its first set,
 * the sources, with choices of its second, the targets. Each source is a
 * group of a row of its own, holding a control for each target. A source that
 * takes one match is answered as a question with one answer is: its controls
 * are radio buttons, and the target pressed takes the place of the one before
 * it. One that takes several has a control for each match, which makes it and
 * undoes it. A match that the interaction does not take, by its
 * `max-associations`, the `match-max` of a choice, or a match group (INT-030),
 * is refused with the reason, and its control marked `aria-disabled`. The rows
 * reflow whatever the width.
 */
class ProvatiaMatchInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    PICK,
    css`
      :host {
        display: block;
      }
      .rows {
        display: grid;
        grid-template-columns: minmax(0, 1fr);
        gap: var(--provatia-semantic-space-gap-medium);
      }
      .source {
        margin-block-end: var(--provatia-semantic-space-gap-small);
        font-weight: var(--provatia-semantic-font-weight-strong);
      }
      .targets {
        display: flex;
        flex-wrap: wrap;
        gap: var(--provatia-semantic-space-gap-small);
      }
    `,
  ];

  #sources: readonly Associable[] = [];
  #targets: readonly Associable[] = [];

  /** Renders the content of each target for the row of each source. */
  protected override renderContent(): void {
    const [sources = [], targets = []] = [...this.interaction.children]
      .filter((child) => child.localName === "qti-simple-match-set")
      .map((set) =>
        [...set.children]
          .filter((child) => child.localName === "qti-simple-associable-choice")
          .map((choice) => associable(choice)),
      );
    this.#sources = sources;
    this.#targets = targets;
    this.replaceChildren(
      ...this.promptContent(),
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
    const row = [...(radio.parentElement?.children ?? [])] as HTMLElement[];
    const next = arrowed(event, row, radio);
    if (!this.#areInCompetition) {
      next?.click();
    }
    next?.focus();
  }

  protected override render() {
    const associations = this.#associations;
    const isReplaced =
      !this.#areInCompetition &&
      this.#sources.some(({ matchMax }) => matchMax === 1);
    const statesOfRow = this.readOnly ? SELECTION_STATES : CHOICE_STATES;
    return html` ${this.promptTemplate()}
      <div class="rows">
        ${this.#sources.map((source, row) => {
          const label = `source-label-${String(row)}`;
          const name = this.nameOf?.(source.element);
          const isOneOf = source.matchMax === 1;
          const matched = this.#targets.findIndex((target) =>
            associations.has(source, target),
          );
          return html`<div
            class="row"
            role=${isOneOf ? "radiogroup" : "group"}
            aria-labelledby=${label}
            aria-readonly=${isOneOf && this.readOnly ? "true" : nothing}
            ${ref((group) => {
              if (group !== undefined) {
                exposeAria(source.element, group, this, statesOfRow);
              }
            })}
          >
            <div id=${name ? nothing : label} class="source">
              <slot name=${`source-${String(row)}`}></slot>
            </div>
            ${name && html`<span id=${label} hidden>${name}</span>`}
            <div class="targets">
              ${this.#targets.map((target, column) => {
                const isMatched = associations.has(source, target);
                const isRefused =
                  !isMatched &&
                  associations.refusalOf(source, target, source) !== undefined;
                return html`<button
                  class="provatia-pick"
                  data-pair=${`${source.identifier} ${target.identifier}`}
                  aria-label=${this.nameOf?.(target.element) ?? nothing}
                  role=${isOneOf ? "radio" : nothing}
                  aria-checked=${isOneOf ? String(isMatched) : nothing}
                  aria-pressed=${isOneOf ? nothing : String(isMatched)}
                  aria-disabled=${
                    isRefused || (this.readOnly && !isOneOf) ? "true" : nothing
                  }
                  tabindex=${
                    isOneOf && column !== Math.max(matched, 0) ? "-1" : nothing
                  }
                  ${ref((button) => {
                    if (button !== undefined) {
                      exposeAria(target.element, button, this, CHOICE_STATES);
                    }
                  })}
                  @click=${() => this.#press(source, target)}
                  @keydown=${(event: KeyboardEvent) => {
                    if (isOneOf) {
                      this.#arrow(event);
                    }
                  }}
                >
                  <slot
                    name=${`target-${String(row)}-${String(column)}`}
                  ></slot>
                </button>`;
              })}
            </div>
          </div>`;
        })}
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
