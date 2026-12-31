import { ICON } from "@provatia/tokens/parts/icon";
import { css, html, nothing } from "lit";

import { applyChoicesContainerWidth } from "../content/shared-css.js";
import { CHOICE_STATES, exposeAria } from "./aria.js";
import { type Associable, Associations, type Pair } from "./associations.js";
import { DRAG_STYLES } from "./drag-styles.js";
import { followDrag, startsDrag } from "./dragging.js";
import { GRIP_ICON } from "./icons.js";
import type { InteractionElement } from "./interaction-element.js";
import { onRender } from "./on-render.js";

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
    /* No wider than the button, whatever it holds. */
    .provatia-pick > ::slotted(*) {
      min-width: 0;
    }
  `,
];

/**
 * What the gap match and the graphic gap match interaction share: the
 * candidate fills their gaps, the gaps of a passage or the hotspots of an
 * image, with their choices. A choice is dragged onto a gap with a mouse
 * or a pen, or by its handle with a touch; without dragging, the candidate
 * presses a choice and then a gap. A choice placed takes out the one that a
 * gap for one choice holds, or, where the interaction takes one alone, that
 * of any gap, and pressing a gap with no choice picked takes out the choice
 * placed there last; a live region tells what was taken out. A choice that
 * fills as many gaps as it may, or any while the interaction is read-only, is
 * marked `aria-disabled` and refuses its activation; a choice that a gap does
 * not take is refused with the reason, and stays picked. While a choice is
 * dragged, the gap under the pointer is its drop target.
 */
export class GapFilling {
  /** The choice picked, waiting for a gap. */
  picked: Associable | undefined;
  /** Whether a choice is being dragged. */
  isDragging = false;
  /** The gap under the pointer of the choice being dragged, if any. */
  dropTarget: Associable | undefined;

  readonly #host: InteractionElement;
  readonly #choices: readonly Associable[];
  readonly #gaps: readonly Associable[];
  /**
   * Whether the drag that the last press of a pointer started placed its
   * choice, so that the click ending it is not a press of the choice.
   */
  #wasDropped = false;

  constructor(
    host: InteractionElement,
    choices: readonly Associable[],
    gaps: readonly Associable[],
  ) {
    this.#host = host;
    this.#choices = choices;
    this.#gaps = gaps;
  }

  /** The choices placed, each a pair of a choice and the gap it fills. */
  get filling(): Associations {
    return Associations.of(this.#host, "directedPair", [
      ...this.#choices,
      ...this.#gaps,
    ]);
  }

  /**
   * Places the choice picked in `gap`, or, with no choice picked, takes out
   * the choice placed there last, unless the interaction is read-only.
   */
  pressGap(gap: Associable): void {
    if (this.#host.readOnly) {
      return;
    }
    if (this.picked !== undefined) {
      this.#place(this.picked, gap);
      return;
    }
    const { filling } = this;
    const last = filling.pairs.findLast(
      ([, filled]) => filled === gap.identifier,
    );
    if (last === undefined) {
      return;
    }
    this.#host.respond(filling.without((pair) => pair === last).response());
    this.#tellTakenOut(last);
  }

  /**
   * The group of the buttons of the choices, each showing the content its
   * slot `choice-<index>` holds, under the hidden label `choices-label`.
   * `gapAt` finds the gap among the elements of `root` under a dragged
   * choice's pointer, topmost first.
   */
  choicesTemplate(
    root: DocumentOrShadowRoot,
    gapAt: (stack: readonly Element[]) => Associable | undefined,
  ) {
    const { interaction, locale, readOnly } = this.#host;
    const { filling } = this;
    return html`<span id="choices-label" lang=${locale.language} hidden>
        ${locale.strings.gapMatch.choices}
      </span>
      <div
        class="choices"
        role="group"
        aria-labelledby="choices-label"
        ${onRender((container) => {
          applyChoicesContainerWidth(interaction, container);
        })}
      >
        ${this.#choices.map(
          (choice, index) =>
            html`<button
              id=${`choice-${String(index)}`}
              class="provatia-pick"
              data-choice-identifier=${choice.identifier}
              aria-label=${
                choice.element.getAttribute("object-label") ??
                this.#host.nameOf?.(choice.element) ??
                nothing
              }
              aria-pressed=${String(this.picked === choice)}
              aria-disabled=${
                readOnly || filling.isUsedUp(choice) ? "true" : nothing
              }
              ${onRender((button) => {
                exposeAria(choice.element, button, this.#host, CHOICE_STATES);
              })}
              @pointerdown=${(event: PointerEvent) => {
                this.#drag(event, choice, root, gapAt);
              }}
              @dragstart=${(event: DragEvent) => {
                // An image is dragged by the pointer, not by the browser.
                event.preventDefault();
              }}
              @click=${(event: MouseEvent) => this.#press(event, choice)}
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
   * Places `choice` in `gap`, where it changes nothing if it is there already,
   * or refuses it with the reason, and leaves it picked if it was.
   */
  #place(choice: Associable, gap: Associable): void {
    const { filling } = this;
    const isThere = filling.has(choice, gap);
    const refusal = isThere ? undefined : filling.refusalOf(choice, gap, gap);
    if (refusal !== undefined) {
      this.#host.refuse(refusal);
      return;
    }
    this.picked = undefined;
    this.#host.requestUpdate();
    if (isThere) {
      return;
    }
    const filled = filling.with(choice, gap, gap);
    this.#host.respond(filled.response());
    const replaced = filling.pairs.find((pair) => !filled.pairs.includes(pair));
    if (replaced !== undefined) {
      this.#tellTakenOut(replaced);
    }
  }

  /** Has a screen reader hear that the choice of `pair` was taken out. */
  #tellTakenOut([taken]: Pair): void {
    const choice = this.#choices.find(({ identifier }) => identifier === taken);
    if (choice !== undefined) {
      this.#host.tell(({ strings }) =>
        strings.gapMatch.takenOut(choice.name()),
      );
    }
  }

  /** Picks `choice`, or puts it down when it is the one picked. */
  #press(event: MouseEvent, choice: Associable): void {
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
   * Whether the candidate may pick or drag `choice`, also where every gap is
   * filled, since it may replace another: the interaction is not read-only,
   * and the choice may fill a further gap, or the component says that it is
   * used up.
   */
  #mayMove(choice: Associable): boolean {
    if (this.#host.readOnly) {
      return false;
    }
    const isUsedUp = this.filling.isUsedUp(choice);
    if (isUsedUp) {
      this.#host.refuse(({ strings }) => strings.gapMatch.usedUp);
    }
    return !isUsedUp;
  }

  /**
   * Starts dragging `choice`, to be dropped on the gap `gapAt` finds: with
   * a mouse or a pen from anywhere on the choice, and with a touch from its
   * handle, so that a touch elsewhere on it scrolls the page.
   */
  #drag(
    event: PointerEvent,
    choice: Associable,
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
