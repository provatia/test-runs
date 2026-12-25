import { css, html, nothing } from "lit";

import { type Associable, Associations } from "./associations.js";
import { pairIcon } from "./icons.js";
import type { InteractionElement } from "./interaction-element.js";

/**
 * The styles of the list of the pairs made, which the associate and the
 * graphic associate interaction share: under its label, a pair to a row,
 * its two choices each in a box, joined by the icon of a pair, and then
 * the control that undoes it. A component that takes them takes
 * the part `ICON` too, for the icon.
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
  }
  .side {
    padding-block: var(--provatia-semantic-space-gap-small);
    padding-inline: var(--provatia-semantic-space-inset-control);
    border: var(--provatia-semantic-size-border-default) solid
      var(--provatia-semantic-color-border-subtle);
    border-radius: var(--provatia-semantic-radius-control);
    background: var(--provatia-semantic-color-surface-sunken);
    color: var(--provatia-semantic-color-text-default);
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
 * only with those its match group names (INT-030). A pair the rules do not
 * allow is refused with the message of an unpairable choice, the choice
 * pressed first staying picked, and a press once `max-associations` pairs
 * are made with the message of the maximum. The pairs made are listed,
 * each with a control that undoes it.
 */
export class Pairing<Choice extends Associable> {
  /** The choice pressed first, waiting for the second of a pair. */
  picked: Choice | undefined;

  readonly #host: InteractionElement;

  constructor(host: InteractionElement) {
    this.#host = host;
  }

  /** The pairs made, in the order they were made. */
  get associations(): Associations {
    return Associations.of(
      this.#host.response,
      this.#host.interaction,
      this.#host.declaration?.cardinality,
      false,
    );
  }

  /**
   * Answers the press of `choice`, unless the interaction is read-only:
   * picks it, puts it down when it is the one picked, or pairs it with the
   * one picked.
   */
  press(choice: Choice): void {
    const associations = this.associations;
    if (this.#host.readOnly) {
      return;
    }
    if (associations.isFull) {
      this.#host.refuse("max_associations");
      return;
    }
    if (!associations.mayTakePart(choice)) {
      this.#host.refuse("used_up");
      return;
    }
    const picked = this.picked;
    if (picked === undefined) {
      this.picked = choice;
    } else if (picked === choice) {
      this.picked = undefined;
    } else {
      const paired = associations.with(picked, choice);
      if (paired === undefined) {
        this.#host.refuse("unpairable");
      } else {
        this.picked = undefined;
        this.#host.respond(paired.response());
      }
    }
    this.#host.requestUpdate();
  }

  /**
   * Undoes the pair at `index`, unless the interaction is read-only;
   * whether it did.
   */
  remove(index: number): boolean {
    if (this.#host.readOnly) {
      return false;
    }
    this.#host.respond(this.associations.withoutPair(index).response());
    return true;
  }

  /**
   * The list of the pairs made, under its label `pairs-label`, each named
   * `pair-<index>` and showing `side` of each of its two choices, by the
   * choice's identifier, the pair's index, and the choice's place in it,
   * with the control `remove-<index>` that `removed` answers, marked
   * `aria-disabled` while the interaction is read-only; nothing while no
   * pair is made.
   */
  pairsTemplate(
    side: (identifier: string, index: number, place: 0 | 1) => unknown,
    removed: (index: number) => void,
  ) {
    const { pairs } = this.associations;
    const { language, strings } = this.#host.locale;
    return pairs.length === 0
      ? nothing
      : html`<div id="pairs-label" class="label" lang=${language}>
            ${strings.association.pairs}
          </div>
          <ul class="pairs" aria-labelledby="pairs-label">
            ${pairs.map(
              (pair, index) =>
                html`<li>
                  <span id=${`pair-${String(index)}`} class="pair">
                    <span class="side">${side(pair[0], index, 0)}</span>
                    ${pairIcon(strings.association.joint, language)}
                    <span class="side">${side(pair[1], index, 1)}</span>
                  </span>
                  <button
                    class="provatia-button"
                    id=${`remove-${String(index)}`}
                    aria-labelledby=${`remove-${String(index)} pair-${String(index)}`}
                    aria-disabled=${this.#host.readOnly ? "true" : nothing}
                    lang=${language}
                    @click=${() => {
                      removed(index);
                    }}
                  >
                    ${strings.association.remove}
                  </button>
                </li>`,
            )}
          </ul>`;
  }
}
