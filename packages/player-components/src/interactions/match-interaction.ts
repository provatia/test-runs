import { PICK } from "@provatia/tokens/parts/pick";
import { css, html, nothing, type PropertyValues } from "lit";
import { ref } from "lit/directives/ref.js";

import { CHOICE_STATES, exposeAria } from "./aria.js";
import { associable, type Associable, Associations } from "./associations.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";
import { slottedContent } from "./slotted.js";

/** A choice of a set of the match interaction, as the component shows it. */
interface MatchChoice extends Associable {
  /** The choice's QTI element, whose content the component renders. */
  readonly element: Element;
}

/**
 * The match interaction: the candidate matches choices of its first set,
 * the sources, with choices of its second, the targets. Each source is a
 * group of a row of its own, holding a control for each target, which the
 * candidate presses to match the two, or to undo their match. A control
 * that would make an association beyond `max-associations`, beyond the
 * `match-max` of either choice, or outside their match groups (INT-030) is
 * marked `aria-disabled` and refuses its activation. The rows reflow
 * whatever the width.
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

  #sources: readonly MatchChoice[] = [];
  #targets: readonly MatchChoice[] = [];

  /**
   * Renders the prompt, the content of each source, and the content of
   * each target in each source's row as children of the component, which
   * its slots show.
   */
  protected override willUpdate(changed: PropertyValues<this>): void {
    if (changed.has("interaction") || changed.has("context")) {
      const [sources = [], targets = []] = [...this.interaction.children]
        .filter((child) => child.localName === "qti-simple-match-set")
        .map((set) =>
          [...set.children]
            .filter(
              (child) => child.localName === "qti-simple-associable-choice",
            )
            .map((choice) => ({ ...associable(choice), element: choice })),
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
  }

  /**
   * The rendering of the content of `choice` for the slot `name`, as
   * {@link slottedContent} renders it, with the choice's `id` where
   * `isFirst`: a target, shown in every row, takes it in the first.
   */
  #content(choice: MatchChoice, name: string, isFirst: boolean): HTMLElement {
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
    return Associations.of(
      this.response,
      this.interaction,
      this.declaration?.cardinality,
      true,
    );
  }

  /**
   * Matches `source` with `target`, or undoes their match, unless the
   * interaction is read-only; a match past `max-associations` is refused
   * with the message of the maximum, and one the rules do not allow with
   * that of an unpairable choice.
   */
  #toggle(source: MatchChoice, target: MatchChoice): void {
    if (this.readOnly) {
      return;
    }
    const associations = this.#associations;
    const isMatched = associations.has(source.identifier, target.identifier);
    if (!isMatched && associations.isFull) {
      this.refuse("max_associations");
      return;
    }
    const changed = isMatched
      ? associations.withoutPairOf(source.identifier, target.identifier)
      : associations.with(source, target);
    if (changed === undefined) {
      this.refuse("unpairable");
    } else {
      this.respond(changed.response());
    }
  }

  protected override render() {
    const associations = this.#associations;
    return html` ${this.promptTemplate()}
      <div class="rows">
        ${this.#sources.map(
          (source, row) =>
            html`<div
              class="row"
              role="group"
              aria-labelledby=${`source-label-${String(row)}`}
              ${ref((group) => {
                if (group !== undefined) {
                  exposeAria(source.element, group, this, CHOICE_STATES);
                }
              })}
            >
              <div id=${`source-label-${String(row)}`} class="source">
                <slot name=${`source-${String(row)}`}></slot>
              </div>
              <div class="targets">
                ${this.#targets.map((target, column) => {
                  const isMatched = associations.has(
                    source.identifier,
                    target.identifier,
                  );
                  return html`<button
                    class="provatia-pick"
                    data-pair=${`${source.identifier} ${target.identifier}`}
                    aria-pressed=${String(isMatched)}
                    aria-disabled=${
                      !this.readOnly &&
                      (isMatched || associations.mayAssociate(source, target))
                        ? nothing
                        : "true"
                    }
                    ${ref((button) => {
                      if (button !== undefined) {
                        exposeAria(target.element, button, this, CHOICE_STATES);
                      }
                    })}
                    @click=${() => {
                      this.#toggle(source, target);
                    }}
                  >
                    <slot
                      name=${`target-${String(row)}-${String(column)}`}
                    ></slot>
                  </button>`;
                })}
              </div>
            </div>`,
        )}
      </div>
      ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-match-interaction", ProvatiaMatchInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-match-interaction": ProvatiaMatchInteraction;
  }
}
