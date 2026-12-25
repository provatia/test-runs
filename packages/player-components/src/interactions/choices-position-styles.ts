import { css } from "lit";

/**
 * The positions of the QTI 3 shared vocabulary's sections 1.2.4.1 and
 * 1.2.10.1, for an element of the class `layout` that holds the choices,
 * `.choices`, and then what they are placed on, `.target`: the choices
 * stand above it, in the flow of the component, or on the side the
 * interaction's class `qti-choices-bottom`, `qti-choices-left`, or
 * `qti-choices-right` names, and stay first in the reading order. Side by
 * side, the target takes at least the width of a column, and goes below
 * the choices where the two do not fit.
 */
export const CHOICES_POSITION_STYLES = css`
  .layout > .choices {
    margin-block-end: var(--provatia-semantic-space-gap-medium);
  }
  :host(:is(.qti-choices-bottom, .qti-choices-left, .qti-choices-right))
    .layout {
    display: flex;
    gap: var(--provatia-semantic-space-gap-medium);
  }
  :host(:is(.qti-choices-bottom, .qti-choices-left, .qti-choices-right))
    .layout
    > .choices {
    margin-block-end: 0;
  }
  :host(.qti-choices-bottom) .layout {
    flex-direction: column-reverse;
  }
  :host(:is(.qti-choices-left, .qti-choices-right)) .layout {
    flex-wrap: wrap;
    align-items: start;
  }
  :host(.qti-choices-right) .layout {
    flex-direction: row-reverse;
  }
  :host(:is(.qti-choices-left, .qti-choices-right)) .target {
    flex: 1 1 var(--provatia-semantic-size-column);
    min-width: 0;
  }
`;
