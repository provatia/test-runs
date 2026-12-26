import { css, html, nothing } from "lit";

import { type Associable, Associations } from "./associations.js";
import { pairIcon } from "./icons.js";
import type { InteractionElement } from "./interaction-element.js";

/**
 * The styles of the list of the pairs made, which the associate and the graphic
 * associate interaction share: under its label, a pair to a row, its two
 * choices each in a box, joined by the icon of a pair, and then the control
 * that undoes it. A component that takes them takes the part `ICON` too, for
 * the icon.
 */
export const PAIRING_STYLES = css`
  .label {
    margin-block: var(--provatia-semantic-space-gap-medium)
      var(--provatia-semantic-space-gap-small);
    font-weight: var(--provatia-semantic-font-weight-strong);
  }
  .pairs {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--provatia-semantic-space-gap-small);
    margin: 0;
    padding: 0;
    list-style-type: none;
  }
  .pairs li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--provatia-semantic-space-gap-small);
  }
  .pair {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--provatia-semantic-space-gap-small);
    background: var(--provatia-semantic-color-surface-default);
  }
  .side {
    padding-block: var(--provatia-semantic-space-gap-small);
    padding-inline: var(--provatia-semantic-space-inset-control);
    border: var(--provatia-semantic-size-border-default) solid
      var(--provatia-semantic-color-border-subtle);
    border-radius: var(--provatia-semantic-radius-control);
    background: var(--provatia-semantic-color-surface-sunken);
    color: var(--provatia-semantic-color-text-default);
    overflow-wrap: anywhere;
  }
  .joint {
    stroke: var(--provatia-semantic-color-text-muted);
    stroke-width: var(--provatia-semantic-size-border-selected);
  }
`;

/**
 * What the associate and the graphic associate interaction share: the
 * candidate pairs their choices, pressing one and then another, up to
 * `max-associations` pairs, each choice in as many as its `match-max` and
 * only with those its match group names (INT-030). A press that the rules do
 * not allow is refused with the reason, the choice pressed first staying
 * picked; where the interaction takes one pair in all, the next replaces it.
 * The pairs made are listed, each with a control that undoes it.
 */
export class Pairing {
  /** The choices, by identifier, in the order of the content. */
  readonly choices: ReadonlyMap<string, Associable>;
  /** The choice pressed first, waiting for the second of a pair. */
  picked: Associable | undefined;

  readonly #host: InteractionElement;

  constructor(host: InteractionElement, choices: readonly Associable[]) {
    this.#host = host;
    this.choices = new Map(
      choices.map((choice) => [choice.identifier, choice]),
    );
  }

  /** The pairs made, in the order they were made. */
  get associations(): Associations {
    return Associations.of(this.#host, "pair", [...this.choices.values()]);
  }

  /**
   * Answers the press of `choice`, unless the interaction is read-only:
   * picks it, puts it down when it is the one picked, or pairs it with the
   * one picked.
   */
  press(choice: Associable): void {
    if (this.#host.readOnly) {
      return;
    }
    const { associations, picked } = this;
    const refusal = associations.refusalOf(choice, picked);
    if (picked === choice) {
      this.picked = undefined;
    } else if (refusal !== undefined) {
      this.#host.refuse(refusal);
    } else if (picked === undefined) {
      this.picked = choice;
    } else {
      this.picked = undefined;
      this.#host.respond(associations.with(picked, choice).response());
    }
    this.#host.requestUpdate();
  }

  /**
   * The list of the pairs made, under its label `pairs-label`, each named
   * `pair-<index>` and showing `side` of each of its two choices, by the
   * choice's identifier, the pair's index, and the choice's place in it,
   * with the control `remove-<index>` that undoes it, marked `aria-disabled`
   * while the interaction is read-only; nothing while no pair is made.
   */
  pairsTemplate(
    side: (identifier: string, index: number, place: 0 | 1) => unknown,
  ) {
    const { pairs } = this.associations;
    const { language, strings } = this.#host.locale;
    const { joint } = strings.association;
    return pairs.length === 0
      ? nothing
      : html`<div id="pairs-label" class="label" lang=${language}>
            ${strings.association.pairs}
          </div>
          <ul class="pairs" aria-labelledby="pairs-label">
            ${pairs.map((pair, index) => {
              const id = `pair-${String(index)}`;
              const [first, second] = pair.map(
                (identifier) => this.choices.get(identifier)?.element,
              );
              const name =
                first && second && this.#host.nameOf?.(first, joint, second);
              return html`<li>
                <span id=${name ? nothing : id} class="pair">
                  <span class="side">${side(pair[0], index, 0)}</span>
                  ${pairIcon(joint, language)}
                  <span class="side">${side(pair[1], index, 1)}</span>
                </span>
                ${name && html`<span id=${id} hidden>${name}</span>`}
                <button
                  class="provatia-button"
                  id=${`remove-${String(index)}`}
                  aria-labelledby=${`remove-${String(index)} ${id}`}
                  aria-disabled=${this.#host.readOnly ? "true" : nothing}
                  lang=${language}
                  @click=${() => this.#remove(index)}
                >
                  ${strings.association.remove}
                </button>
              </li>`;
            })}
          </ul>`;
  }

  /**
   * Undoes the pair at `index`, unless the interaction is read-only, and
   * focuses the control that takes the place of its own: that of the next
   * pair, else that of the one before, else the first choice.
   */
  #remove(index: number): void {
    if (this.#host.readOnly) {
      return;
    }
    this.#host.respond(
      this.associations.without((_, other) => other === index).response(),
    );
    this.#host.focusAfterUpdate(
      `#remove-${String(index)}`,
      `#remove-${String(index - 1)}`,
      "[data-choice-identifier]",
    );
  }
}
