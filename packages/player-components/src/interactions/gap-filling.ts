import { ICON } from "@provatia/tokens/parts/icon";
import { css, html, nothing } from "lit";
import { ref } from "lit/directives/ref.js";

import { applyChoicesContainerWidth } from "../item/shared-css.js";
import { CHOICE_STATES, exposeAria } from "./aria.js";
import { type Associable, Associations } from "./associations.js";
import { DRAG_STYLES } from "./drag-styles.js";
import { followDrag, startsDrag } from "./dragging.js";
import { GRIP_ICON } from "./icons.js";
import type { InteractionElement } from "./interaction-element.js";

/**
 * The styles of the choices that fill gaps: a toggle button holding a
 * handle, by which a touch drags the choice, and the choice's content.
 */
export const GAP_FILLING_STYLES = [
  ICON,
  DRAG_STYLES,
  css`
    .choices {
      display: flex;
      flex-wrap: wrap;
      gap: var(--provatia-semantic-space-gap-small);
    }
    .provatia-pick {
      display: inline-flex;
      align-items: center;
      gap: var(--provatia-semantic-space-gap-small);
    }
  `,
];

/** A choice that fills gaps, as a component shows it. */
export interface GapChoice extends Associable {
  /** The choice's QTI element. */
  readonly element: Element;
}

/**
 * What the gap match and the graphic gap match interaction share: the
 * candidate fills their gaps, the gaps of a passage or the hotspots of an
 * image, with their choices. A choice is dragged onto a gap with a mouse
 * or a pen, or by its handle with a touch; without dragging, the candidate
 * presses a choice and then a gap. A gap that takes one choice has the
 * choice it holds replaced, and pressing a gap with no choice picked
 * empties it. A choice that can fill no further gap, or any while the
 * interaction is read-only, is marked `aria-disabled` and refuses its
 * activation, with the message of the maximum once `max-associations`
 * choices are placed; a choice placed in a gap the rules do not allow it
 * in is refused with the message of an unpairable choice. While a choice
 * is dragged, the gap under the pointer is its drop target.
 */
export class GapFilling<Choice extends GapChoice> {
  /** The choice picked, waiting for a gap. */
  picked: Choice | undefined;
  /** Whether a choice is being dragged. */
  isDragging = false;
  /** The gap under the pointer of the choice being dragged, if any. */
  dropTarget: Associable | undefined;

  readonly #host: InteractionElement;
  /**
   * Whether the drag that the last press of a pointer started placed its
   * choice, so that the click ending it is not a press of the choice.
   */
  #wasDropped = false;

  constructor(host: InteractionElement) {
    this.#host = host;
  }

  /** The choices placed, each a pair of a choice and the gap it fills. */
  get filling(): Associations {
    return Associations.of(
      this.#host.response,
      this.#host.interaction,
      this.#host.declaration?.cardinality,
      true,
    );
  }

  /**
   * Places the choice picked in `gap`, or, with no choice picked, empties
   * the gap, unless the interaction is read-only.
   */
  pressGap(gap: Associable): void {
    if (this.#host.readOnly) {
      return;
    }
    const picked = this.picked;
    const filling = this.filling;
    if (picked !== undefined) {
      this.picked = undefined;
      this.#place(picked, gap);
      this.#host.requestUpdate();
    } else if (filling.of(gap.identifier).length > 0) {
      this.#host.respond(filling.without(gap.identifier).response());
    }
  }

  /**
   * The group of the buttons of `choices`, each showing the content its
   * slot `choice-<index>` holds, under the hidden label `choices-label`.
   * `gapAt` finds the gap among the elements of `root` under a dragged
   * choice's pointer, topmost first.
   */
  choicesTemplate(
    choices: readonly Choice[],
    root: DocumentOrShadowRoot,
    gapAt: (stack: readonly Element[]) => Associable | undefined,
  ) {
    const { interaction, locale, readOnly } = this.#host;
    const filling = this.filling;
    return html`<span id="choices-label" lang=${locale.language} hidden>
        ${locale.strings.gapMatch.choices}
      </span>
      <div
        class="choices"
        role="group"
        aria-labelledby="choices-label"
        ${ref((container) => {
          if (container instanceof HTMLElement) {
            applyChoicesContainerWidth(interaction, container);
          }
        })}
      >
        ${choices.map(
          (choice, index) =>
            html`<button
              id=${`choice-${String(index)}`}
              class="provatia-pick"
              data-choice-identifier=${choice.identifier}
              aria-label=${choice.element.getAttribute("object-label") ?? nothing}
              aria-pressed=${String(this.picked === choice)}
              aria-disabled=${
                readOnly || !filling.mayTakePart(choice) ? "true" : nothing
              }
              ${ref((button) => {
                if (button !== undefined) {
                  exposeAria(choice.element, button, this.#host, CHOICE_STATES);
                }
              })}
              @pointerdown=${(event: PointerEvent) => {
                this.#drag(event, choice, root, gapAt);
              }}
              @dragstart=${(event: DragEvent) => {
                // An image is dragged by the pointer, not by the browser.
                event.preventDefault();
              }}
              @click=${(event: MouseEvent) => {
                this.#press(event, choice);
              }}
            >
              <span
                class="handle"
                aria-hidden="true"
                data-drag-equivalent=${`choice-${String(index)}`}
              >
                ${GRIP_ICON}
              </span>
              <slot name=${`choice-${String(index)}`}></slot>
            </button>`,
        )}
      </div>`;
  }

  /**
   * Places `choice` in `gap` where the rules allow the two together, and
   * otherwise refuses it with the message of an unpairable choice.
   */
  #place(choice: Choice, gap: Associable): void {
    const filled = this.filling.with(choice, gap, true);
    if (filled === undefined) {
      this.#host.refuse("unpairable");
    } else {
      this.#host.respond(filled.response());
    }
  }

  /** Picks `choice`, or puts it down when it is the one picked. */
  #press(event: MouseEvent, choice: Choice): void {
    // A click of the keyboard or of assistive technology ends no drag.
    if (this.#wasDropped && event.detail > 0) {
      this.#wasDropped = false;
      return;
    }
    if (!this.#mayMove(choice)) {
      return;
    }
    this.picked = this.picked === choice ? undefined : choice;
    this.#host.requestUpdate();
  }

  /**
   * Whether the candidate may pick or drag `choice`: the interaction is not
   * read-only, and the choice may fill a further gap; otherwise the component
   * says that no more choices may be placed, or that this one is used up.
   */
  #mayMove(choice: Choice): boolean {
    if (this.#host.readOnly) {
      return false;
    }
    const filling = this.filling;
    const mayMove = filling.mayTakePart(choice);
    if (!mayMove) {
      this.#host.refuse(filling.isFull ? "max_associations" : "used_up");
    }
    return mayMove;
  }

  /**
   * Starts dragging `choice`, to be dropped on the gap `gapAt` finds: with
   * a mouse or a pen from anywhere on the choice, and with a touch from its
   * handle, so that a touch elsewhere on it scrolls the page.
   */
  #drag(
    event: PointerEvent,
    choice: Choice,
    root: DocumentOrShadowRoot,
    gapAt: (stack: readonly Element[]) => Associable | undefined,
  ): void {
    this.#wasDropped = false;
    const isHandle =
      event.target instanceof Element &&
      event.target.closest(".handle") !== null;
    if (
      !startsDrag(event) ||
      (event.pointerType === "touch" && !isHandle) ||
      !this.#mayMove(choice)
    ) {
      return;
    }
    this.isDragging = true;
    this.#host.requestUpdate();
    const ended = () => {
      this.isDragging = false;
      this.dropTarget = undefined;
      this.#host.requestUpdate();
    };
    const dragged = event.currentTarget as HTMLElement;
    followDrag(
      event,
      root,
      {
        moved: ({ stack }) => {
          const target = gapAt(stack);
          if (target?.identifier !== this.dropTarget?.identifier) {
            this.dropTarget = target;
            this.#host.requestUpdate();
          }
        },
        dropped: ({ stack }) => {
          ended();
          const gap = gapAt(stack);
          if (gap !== undefined) {
            this.#wasDropped = true;
            this.picked = undefined;
            this.#place(choice, gap);
          }
        },
        canceled: ended,
      },
      dragged,
    );
  }
}
