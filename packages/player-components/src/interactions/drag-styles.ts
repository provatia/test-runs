import { css } from "lit";

import { PICTURE } from "../content/picture-styles.js";

/**
 * The styles of dragging, which the gap match, the graphic gap match, and
 * the order interaction share: the handle a choice is dragged by, holding
 * the grip, and the preview of the choice dragged, which follows the
 * pointer above the page, marked as selected. A component that takes
 * them takes the part `ICON` too, for the grip.
 */
export const DRAG_STYLES = css`
  ${PICTURE}
  .handle {
    display: inline-flex;
    align-self: stretch;
    align-items: center;
    justify-content: center;
    cursor: grab;
    /* The handle takes a touch as a drag, not as a scroll of the page,
         which the rest of the choice still scrolls. */
    touch-action: none;
  }
  .grip {
    fill: var(--provatia-semantic-color-text-muted);
    stroke: none;
  }
  .drag-preview {
    position: fixed;
    inset: 0;
    z-index: 1;
    inline-size: 100%;
    block-size: 100%;
    overflow: visible;
    pointer-events: none;
  }
  .drag-preview foreignObject {
    overflow: visible;
  }
  .drag-preview foreignObject > * {
    box-sizing: border-box;
    inline-size: 100%;
    block-size: 100%;
    margin: 0;
    border-color: var(--provatia-semantic-color-selected-border);
    background: var(--provatia-semantic-color-selected-surface);
    cursor: grabbing;
  }
`;
